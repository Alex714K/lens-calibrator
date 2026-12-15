//! Estimate an output-to-source sampling map from matched pixel centres.
//! All lengths in a model are normalized by the corresponding half diagonal.
mod diagnostic;
mod estimate;
pub use estimate::fit;

use std::fmt;

const COLUMNS: usize = 12;
const ROWS: usize = 8;
const TILES: usize = COLUMNS * ROWS;
const FOLDS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub fn radius(self) -> f64 {
        f64::from(self.width).hypot(f64::from(self.height)) / 2.0
    }

    fn center(self) -> [f64; 2] {
        [
            (f64::from(self.width) - 1.0) / 2.0,
            (f64::from(self.height) - 1.0) / 2.0,
        ]
    }

    fn contains(self, [x, y]: [f64; 2]) -> bool {
        (0.0..=f64::from(self.width) - 1.0).contains(&x)
            && (0.0..=f64::from(self.height) - 1.0).contains(&y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub output: Size,
    pub source: Size,
}

#[derive(Debug, Clone, Copy)]
pub struct Pair {
    pub output: [f64; 2],
    pub source: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    Registration,
    Cubic,
    Quintic,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub max_order: Order,
    /// Minimum predictive improvement in source pixels.
    pub min_gain_px: f64,
    /// Relative improvement floor applied alongside the absolute floor.
    pub min_relative_gain: f64,
    /// Consensus radius and maximum allowed fold drift in source pixels.
    pub tolerance_px: f64,
    /// Required inlier fraction overall, on the periphery and per sector.
    pub min_consensus: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_order: Order::Quintic,
            min_gain_px: 0.01,
            min_relative_gain: 0.08,
            tolerance_px: 1.0,
            min_consensus: 0.7,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub shift: [f64; 2],
    pub scale: f64,
    pub cubic: f64,
    pub quintic: f64,
}

impl Model {
    /// Exact minimum of d[r (s + b r² + g r⁴)]/dr on the unit disk.
    pub fn min_derivative(self) -> Result<f64, Error> {
        let Self {
            shift: [x, y],
            scale: s,
            cubic: b,
            quintic: g,
        } = self;
        if ![x, y, s, b, g, 3.0 * b, 10.0 * g]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(Error::NonFinite);
        }
        let d = |u: f64| s + u * (3.0 * b + 5.0 * g * u);
        let mut min = s.min(d(1.0));
        if !d(1.0).is_finite() {
            return Err(Error::NonFinite);
        }
        if g > 0.0 {
            min = min.min(d((-3.0 * b / (10.0 * g)).clamp(0.0, 1.0)));
        }
        if min <= 1e-8 {
            return Err(Error::Fold);
        }
        Ok(min)
    }

    fn predict(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let u = x * x + y * y;
        let factor = self.scale + u * (self.cubic + u * self.quintic);
        [self.shift[0] + factor * x, self.shift[1] + factor * y]
    }

    /// Output and source coordinates refer to the top-left pixel centre (0,0).
    /// A valid radial map can sample outside the source crop.
    pub fn map(self, geometry: Geometry, output: [f64; 2]) -> Result<[f64; 2], Error> {
        geometry.validate()?;
        self.min_derivative()?;
        if !geometry.output.contains(output) {
            return Err(Error::BadPoint);
        }
        let [x, y] = self.predict(normalize(geometry.output, output));
        let [cx, cy] = geometry.source.center();
        let r = geometry.source.radius();
        let result = [cx + x * r, cy + y * r];
        if !result.iter().all(|x| x.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Residuals {
    pub median_px: f64,
    pub p95_px: f64,
    pub count: usize,
    pub inliers: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Coverage {
    pub tiles: usize,
    pub corners: [usize; 4],
    /// Distinct outer tiles in each quadrant (TL, TR, BL, BR).
    pub sector_tiles: [usize; 4],
    pub max_radius: f64,
    pub central: usize,
}

impl Coverage {
    pub fn sufficient(self) -> bool {
        self.tiles >= 20
            && self.corners.iter().all(|&n| n >= 2)
            && self.sector_tiles.iter().all(|&n| n >= 2)
            && self.central >= 3
            && self.max_radius >= 0.78
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResidualField {
    /// Estimated systematic displacement on a uniform output grid, in source pixels.
    pub p95_px: f64,
    pub peak_px: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Assessment {
    /// None for insufficient spatial support or a singular diagnostic design.
    /// This statistic alone does not establish applicability. Use validate.
    pub field: Option<ResidualField>,
    pub errors: Residuals,
    /// All matches at normalized output radius >= 0.75, including outliers.
    pub periphery: Option<Residuals>,
    /// Peripheral residuals in output quadrants TL, TR, BL, BR.
    pub sectors: [Option<Residuals>; 4],
    pub coverage: Coverage,
}

impl Residuals {
    fn agrees(self, minimum: f64) -> bool {
        // Compare fractions directly. For example, 0.55 * 100 rounds above 55.
        self.count != 0 && self.inliers as f64 / self.count as f64 >= minimum
    }
}

impl Assessment {
    /// Require coverage, consensus and a small coherent residual field.
    pub fn validate(self, min_consensus: f64) -> Result<(), Error> {
        self.validate_support(min_consensus)?;
        let field = self.field.ok_or(Error::Inconclusive)?;
        if !field.p95_px.is_finite() || !field.peak_px.is_finite() {
            return Err(Error::NonFinite);
        }
        if field.p95_px < 0.0 || field.peak_px < field.p95_px {
            return Err(Error::BadOptions);
        }
        if field.p95_px > 0.25 || field.peak_px > 0.50 {
            return Err(Error::ModelMismatch(field));
        }
        Ok(())
    }

    fn validate_support(self, min_consensus: f64) -> Result<(), Error> {
        if !(min_consensus > 0.5 && min_consensus <= 1.0) {
            return Err(Error::BadOptions);
        }
        if !self.errors.agrees(min_consensus) {
            return Err(Error::NoConsensus);
        }
        if !self.coverage.sufficient() {
            return Err(Error::Coverage);
        }
        if !self.periphery.is_some_and(|p| p.agrees(min_consensus))
            || !self
                .sectors
                .iter()
                .all(|s| s.is_some_and(|p| p.agrees(min_consensus)))
        {
            return Err(Error::NoConsensus);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Candidate {
    pub order: Order,
    /// Each residual comes from a fit excluding that point's complete tile.
    pub validation: Residuals,
    pub periphery: Residuals,
    /// Out-of-fold peripheral residuals in output quadrants TL, TR, BL, BR.
    pub sectors: [Residuals; 4],
}

#[derive(Debug)]
pub struct Fit {
    pub model: Model,
    pub order: Order,
    pub candidates: Vec<Candidate>,
    pub assessment: Assessment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Error {
    Inconclusive,
    ModelMismatch(ResidualField),
    BadGeometry,
    BadOptions,
    BadPoint,
    Insufficient,
    Coverage,
    Degenerate,
    NonFinite,
    Fold,
    NoConsensus,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Inconclusive => "inconclusive: insufficient independent support for the residual field",
            Self::ModelMismatch(field) => return write!(f, "not applicable: systematic residual P95 {:.6} px (limit 0.25), peak {:.6} px (limit 0.50)", field.p95_px, field.peak_px),
            Self::BadGeometry => "both axes must be at least two pixels",
            Self::BadOptions => "invalid error threshold, gain, consensus fraction or residual field",
            Self::BadPoint => "point is non-finite or outside the declared pixel-centre grid",
            Self::Insufficient => "insufficient matches or independent spatial folds",
            Self::Coverage => "insufficient central, corner, peripheral sector or tile support",
            Self::Degenerate => "rank loss or unstable parameters across spatial folds",
            Self::NonFinite => "non-finite parameters or numerical overflow",
            Self::Fold => "radial map folds or approaches a singularity",
            Self::NoConsensus => "insufficient agreement within the source-pixel tolerance",
        })
    }
}
impl std::error::Error for Error {}

impl Geometry {
    fn validate(self) -> Result<(), Error> {
        if [self.output, self.source]
            .iter()
            .any(|s| s.width < 2 || s.height < 2)
        {
            return Err(Error::BadGeometry);
        }
        Ok(())
    }
}

fn normalize(s: Size, [x, y]: [f64; 2]) -> [f64; 2] {
    let [cx, cy] = s.center();
    let r = s.radius();
    [(x - cx) / r, (y - cy) / r]
}

struct Sample {
    p: [f64; 2],
    q: [f64; 2],
    tile: usize,
    fold: usize,
    corner: Option<usize>,
}
impl Sample {
    fn outer(&self) -> bool {
        self.p[0].hypot(self.p[1]) >= 0.75
    }
    fn quadrant(&self) -> usize {
        usize::from(self.p[0] >= 0.0) + 2 * usize::from(self.p[1] >= 0.0)
    }
    fn error(&self, m: Model) -> f64 {
        let [x, y] = m.predict(self.p);
        (x - self.q[0]).hypot(y - self.q[1])
    }
}

fn samples(g: Geometry, pairs: &[Pair]) -> Result<Vec<Sample>, Error> {
    g.validate()?;
    if pairs.is_empty() {
        return Err(Error::Insufficient);
    }
    pairs
        .iter()
        .map(|&Pair { output, source }| {
            if !g.output.contains(output) || !g.source.contains(source) {
                return Err(Error::BadPoint);
            }
            let x = (output[0] + 0.5) / f64::from(g.output.width);
            let y = (output[1] + 0.5) / f64::from(g.output.height);
            let col = (COLUMNS as f64 * x) as usize;
            let row = (ROWS as f64 * y) as usize;
            let corner = ((x - 0.5).abs() >= 0.275 && (y - 0.5).abs() >= 0.275)
                .then_some(usize::from(x >= 0.5) + 2 * usize::from(y >= 0.5));
            Ok(Sample {
                p: normalize(g.output, output),
                q: normalize(g.source, source),
                tile: col + row * COLUMNS,
                fold: (col + 2 * row) % FOLDS,
                corner,
            })
        })
        .collect()
}

fn coverage<'a>(points: impl Iterator<Item = &'a Sample>) -> Coverage {
    let mut tiles = [false; TILES];
    let mut outer = [false; TILES];
    let mut result = Coverage {
        tiles: 0,
        corners: [0; 4],
        sector_tiles: [0; 4],
        max_radius: 0.0,
        central: 0,
    };
    for s in points {
        tiles[s.tile] = true;
        if s.outer() && !outer[s.tile] {
            outer[s.tile] = true;
            result.sector_tiles[s.quadrant()] += 1;
        }
        let r = s.p[0].hypot(s.p[1]);
        result.max_radius = result.max_radius.max(r);
        if r < 0.3 {
            result.central += 1;
        }
        if let Some(index) = s.corner {
            result.corners[index] += 1;
        }
    }
    result.tiles = tiles.iter().filter(|&&hit| hit).count();
    result
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    // All callers validate non-empty support before sorting.
    let i = q * (sorted.len() - 1) as f64;
    let lo = sorted[i.floor() as usize];
    lo + (sorted[i.ceil() as usize] - lo) * i.fract()
}

fn stats(mut errors: Vec<f64>, tol: f64) -> Result<Residuals, Error> {
    if errors.is_empty() {
        return Err(Error::Insufficient);
    }
    if errors.iter().any(|x| !x.is_finite()) {
        return Err(Error::NonFinite);
    }
    errors.sort_unstable_by(f64::total_cmp);
    Ok(Residuals {
        median_px: quantile(&errors, 0.5),
        p95_px: quantile(&errors, 0.95),
        count: errors.len(),
        inliers: errors.partition_point(|&x| x <= tol),
    })
}

fn summarize(data: &[Sample], e: Vec<f64>, tolerance: f64) -> Result<Assessment, Error> {
    let coverage = coverage(
        data.iter()
            .zip(&e)
            .filter_map(|(s, &x)| (x <= tolerance).then_some(s)),
    );
    let mut outer = Vec::new();
    let mut groups: [Vec<f64>; 4] = Default::default();
    for (s, &v) in data.iter().zip(&e).filter(|(s, _)| s.outer()) {
        outer.push(v);
        groups[s.quadrant()].push(v);
    }
    let mut sectors = [None; 4];
    for (slot, values) in sectors.iter_mut().zip(groups) {
        if !values.is_empty() {
            *slot = Some(stats(values, tolerance)?);
        }
    }
    Ok(Assessment {
        field: None,
        sectors,
        periphery: (!outer.is_empty())
            .then(|| stats(outer, tolerance))
            .transpose()?,
        errors: stats(e, tolerance)?,
        coverage,
    })
}

fn assess(m: Model, data: &[Sample], radius: f64, tolerance: f64) -> Result<Assessment, Error> {
    m.min_derivative()?;
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(Error::BadOptions);
    }
    let e = data.iter().map(|s| s.error(m) * radius).collect();
    summarize(data, e, tolerance)
}

/// Measure a frozen model without fitting any parameters. Small hold-outs are
/// allowed: check coverage and consensus separately before accepting a profile.
pub fn evaluate(
    g: Geometry,
    pairs: &[Pair],
    m: Model,
    tolerance_px: f64,
) -> Result<Assessment, Error> {
    let data = samples(g, pairs)?;
    let mut assessment = assess(m, &data, g.source.radius(), tolerance_px)?;
    if assessment.coverage.sufficient() {
        assessment.field = diagnostic::measure(g, &data, m)?;
    }
    Ok(assessment)
}
