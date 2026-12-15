use super::{
    Assessment, Candidate, Error, FOLDS, Fit, Geometry, Model, Options, Order, Pair, Residuals,
    Sample, TILES, assess, coverage, quantile, samples, summarize,
};

// Accumulate QR one row at a time using Givens rotations. The right-hand
// side travels in column n. No normal equations or large design matrix.
pub(super) struct Qr<const N: usize, const W: usize>(pub(super) [[f64; W]; N]);

impl<const N: usize, const W: usize> Qr<N, W> {
    pub(super) fn add(&mut self, mut row: [f64; W], n: usize) {
        for (i, upper) in self.0.iter_mut().enumerate().take(n) {
            let r = upper[i].hypot(row[i]);
            if r == 0.0 {
                continue;
            }
            let (c, s) = (upper[i] / r, row[i] / r);
            upper[i] = r;
            for j in i + 1..=n {
                (upper[j], row[j]) = (c * upper[j] + s * row[j], c * row[j] - s * upper[j]);
            }
        }
    }

    pub(super) fn solve(&self, n: usize) -> Result<[f64; N], Error> {
        let mut x = [0.0; N];
        for i in (0..n).rev() {
            let row = &self.0[i];
            // Columns on the normalized disk are bounded by the intercept.
            if row[i] <= self.0[0][0] * 1e-7 {
                return Err(Error::Degenerate);
            }
            let dot: f64 = (i + 1..n).map(|j| x[j] * row[j]).sum();
            x[i] = (row[n] - dot) / row[i];
            if !x[i].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        Ok(x)
    }
}

pub(super) fn median(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    quantile(values, 0.5)
}

fn robust_fit(points: &[&Sample], order: Order) -> Result<Model, Error> {
    let n = match order {
        Order::Registration => 3,
        Order::Cubic => 4,
        Order::Quintic => 5,
    };
    // Equal total base weight per occupied tile. QR takes square roots of
    // weights because it minimizes a sum of squared row residuals.
    let mut counts = [0usize; TILES];
    for s in points {
        counts[s.tile] += 1;
    }
    let base = counts.map(|n| 1.0 / (n.max(1) as f64).sqrt());
    let mut weights: Vec<_> = points.iter().map(|s| base[s.tile]).collect();
    let mut errors = counts.map(Vec::with_capacity);
    let mut typical = Vec::with_capacity(TILES);
    const ITERATIONS: usize = 16;
    for iteration in 0..ITERATIONS {
        let mut qr = Qr([[0.0; 6]; 5]);
        for (s, &w) in points.iter().zip(&weights) {
            let [x, y] = s.p;
            let u = x * x + y * y;
            for (col, v) in [x * w, y * w].into_iter().enumerate() {
                let mut row = [0.0, 0.0, v, v * u, v * u * u, 0.0];
                row[col] = w;
                row[n] = s.q[col] * w;
                qr.add(row, n);
            }
        }
        let [tx, ty, scale, cubic, quintic] = qr.solve(n)?;
        let m = Model {
            shift: [tx, ty],
            scale,
            cubic,
            quintic,
        };
        if iteration + 1 == ITERATIONS {
            return Ok(m);
        }
        for s in points {
            errors[s.tile].push(s.error(m));
        }
        typical.clear();
        for tile in errors.iter_mut().filter(|t| !t.is_empty()) {
            typical.push(median(tile));
            tile.clear();
        }
        let width = (2.0 * median(&mut typical)).max(1e-12);
        // A single Cauchy weight for both components of a correspondence.
        for (w, s) in weights.iter_mut().zip(points) {
            *w = base[s.tile] * width / width.hypot(s.error(m));
        }
    }
    Err(Error::Degenerate)
}

// Bound the change in the entire map on the unit disk. In Bernstein
// form the quadratic in u=r² is a convex combination of three controls.
fn stable(m: Model, other: Model, order: Order, tolerance: f64) -> bool {
    let shift = (m.shift[0] - other.shift[0]).hypot(m.shift[1] - other.shift[1]);
    let s = m.scale - other.scale;
    let b = m.cubic - other.cubic;
    let g = m.quintic - other.quintic;
    let bound = s.abs().max((s + b / 2.0).abs()).max((s + b + g).abs());
    let identified = match order {
        Order::Registration => true,
        Order::Cubic => b.abs() < m.cubic.abs(),
        Order::Quintic => g.abs() < m.quintic.abs(),
    };
    identified && shift + bound <= tolerance
}

struct Trial {
    summary: Candidate,
    folds: Vec<f64>,
    outer_folds: Vec<f64>,
    checked: Result<(Model, Assessment), Error>,
}

fn trial(
    data: &[Sample],
    order: Order,
    folds: &[usize],
    radius: f64,
    o: Options,
) -> Result<Trial, Error> {
    let full = robust_fit(&data.iter().collect::<Vec<_>>(), order)?;
    let mut held = vec![0.0; data.len()];
    let mut medians = Vec::new();
    let mut outer_medians = Vec::new();
    let mut invertible = full.min_derivative().map(|_| ());
    let mut consistent = true;
    for &fold in folds {
        let train: Vec<_> = data.iter().filter(|s| s.fold != fold).collect();
        let m = robust_fit(&train, order)?;
        invertible = invertible.and(m.min_derivative().map(|_| ()));
        consistent &= stable(full, m, order, o.tolerance_px / radius);
        let mut all = Vec::new();
        let mut outer = Vec::new();
        for (point, error) in data.iter().zip(&mut held).filter(|(s, _)| s.fold == fold) {
            *error = point.error(m) * radius;
            all.push(*error);
            if point.outer() {
                outer.push(*error);
            }
        }
        medians.push(median(&mut all));
        if !outer.is_empty() {
            outer_medians.push(median(&mut outer));
        }
    }
    let cv = summarize(data, held, o.tolerance_px)?;
    let [Some(tl), Some(tr), Some(bl), Some(br)] = cv.sectors else {
        return Err(Error::Coverage);
    };
    let checked = invertible.and_then(|()| {
        let a = assess(full, data, radius, o.tolerance_px)?;
        a.validate_support(o.min_consensus)?;
        cv.validate_support(o.min_consensus)?;
        if !consistent {
            return Err(Error::Degenerate);
        }
        Ok((full, a))
    });
    Ok(Trial {
        summary: Candidate {
            order,
            validation: cv.errors,
            periphery: cv.periphery.ok_or(Error::Coverage)?,
            sectors: [tl, tr, bl, br],
        },
        folds: medians,
        outer_folds: outer_medians,
        checked,
    })
}

fn improves(new: &Trial, old: &Trial, o: Options) -> bool {
    let margin = |v: f64| o.min_gain_px.max(o.min_relative_gain * v);
    let gain = |a: f64, b: f64| b - a > margin(b);
    let safe = |a: Residuals, b: Residuals| {
        a.median_px - b.median_px <= margin(b.median_px) && a.p95_px - b.p95_px <= margin(b.p95_px)
    };
    let (a, b) = (new.summary, old.summary);
    if !safe(a.validation, b.validation) || !safe(a.periphery, b.periphery) {
        return false;
    }
    let wins = |x: &[f64], y: &[f64]| x.iter().zip(y).filter(|&(&u, &v)| gain(u, v)).count();
    let mut sectors = 0;
    for (u, v) in a.sectors.into_iter().zip(b.sectors) {
        if u.median_px - v.median_px > margin(v.median_px) {
            return false;
        }
        sectors += usize::from(gain(u.median_px, v.median_px));
    }
    let global = gain(a.validation.median_px, b.validation.median_px)
        && wins(&new.folds, &old.folds) * 2 > new.folds.len();
    let peripheral = gain(a.periphery.median_px, b.periphery.median_px)
        && sectors >= 3
        && wins(&new.outer_folds, &old.outer_folds) >= 3;
    global || peripheral
}

/// Select the simplest supported order using spatially held-out errors.
/// Each promotion must improve on all simpler orders. Report the full fit.
pub fn fit(g: Geometry, pairs: &[Pair], o: Options) -> Result<Fit, Error> {
    if !o.tolerance_px.is_finite()
        || o.tolerance_px <= 0.0
        || !o.min_gain_px.is_finite()
        || o.min_gain_px < 0.0
        || !(0.0..1.0).contains(&o.min_relative_gain)
        || !(0.5..=1.0).contains(&o.min_consensus)
        || o.min_consensus <= 0.5
    {
        return Err(Error::BadOptions);
    }
    let data = samples(g, pairs)?;
    if data.len() < 32 {
        return Err(Error::Insufficient);
    }
    if !coverage(data.iter()).sufficient() {
        return Err(Error::Coverage);
    }
    let mut counts = [0usize; FOLDS];
    for s in &data {
        counts[s.fold] += 1;
    }
    let folds: Vec<_> = (0..FOLDS).filter(|&i| counts[i] > 0).collect();
    if folds.len() < 4 || folds.iter().any(|&i| counts[i] < 3) {
        return Err(Error::Insufficient);
    }
    let radius = g.source.radius();
    let mut trials = Vec::new();
    let mut selected = Err(Error::NoConsensus);
    for order in [Order::Registration, Order::Cubic, Order::Quintic] {
        if order > o.max_order {
            break;
        }
        let next = trial(&data, order, &folds, radius, o)?;
        if (selected.is_err() || next.checked.is_ok())
            && trials.iter().all(|old| improves(&next, old, o))
        {
            selected = next.checked.map(|(m, a)| (order, m, a));
        }
        trials.push(next);
    }
    let (order, model, mut assessment) = selected?;
    assessment.field = super::diagnostic::measure(g, &data, model)?;
    assessment.validate(o.min_consensus)?;
    Ok(Fit {
        model,
        order,
        candidates: trials.into_iter().map(|t| t.summary).collect(),
        assessment,
    })
}
