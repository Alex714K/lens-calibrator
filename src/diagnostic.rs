//! Estimate only the smooth part of the vector error of a fixed map.
use super::{
    Error, Geometry, Model, ResidualField, Sample, TILES,
    estimate::{Qr, median},
};

// The fourth-degree terms span first-order centre drift of a quintic.
fn basis([x, y]: [f64; 2], axis: usize) -> [f64; 10] {
    let u = x * x + y * y;
    let v = [x, y][axis];
    [
        1.0,
        x,
        y,
        x * x,
        x * y,
        y * y,
        u * (u + 4.0 * v * v) / 5.0,
        4.0 * u * x * y / 5.0,
        v * u,
        v * u * u,
    ]
}

fn predict(coeff: &[[f64; 10]; 2], p: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|axis| {
        coeff[axis]
            .iter()
            .zip(basis(p, axis))
            .map(|(c, v)| c * v)
            .sum()
    })
}

pub(super) fn measure(
    g: Geometry,
    data: &[Sample],
    model: Model,
) -> Result<Option<ResidualField>, Error> {
    if data.len() < 32 {
        return Ok(None);
    }
    let mut counts = [0usize; TILES];
    let residuals: Vec<_> = data
        .iter()
        .map(|s| {
            counts[s.tile] += 1;
            let [x, y] = model.predict(s.p);
            [s.q[0] - x, s.q[1] - y]
        })
        .collect();
    // Start at zero to suppress isolated mismatches before the first solve.
    let mut coeff = [[0.0; 10]; 2];
    let mut tiles = counts.map(Vec::with_capacity);
    let mut distances = vec![0.0; data.len()];
    for _ in 0..4 {
        for ((s, &[dx, dy]), d) in data.iter().zip(&residuals).zip(&mut distances) {
            let [x, y] = predict(&coeff, s.p);
            *d = (dx - x).hypot(dy - y);
            tiles[s.tile].push(*d);
        }
        let mut scales: Vec<_> = tiles
            .iter_mut()
            .filter(|t| !t.is_empty())
            .map(|t| {
                let v = median(t);
                t.clear();
                v
            })
            .collect();
        let width = (2.0 * median(&mut scales)).max(1e-12);
        let mut systems = [Qr([[0.0; 11]; 10]), Qr([[0.0; 11]; 10])];
        for ((s, e), d) in data.iter().zip(&residuals).zip(&distances) {
            let w = width / width.hypot(*d) / (counts[s.tile] as f64).sqrt();
            for (axis, (qr, &v)) in systems.iter_mut().zip(e).enumerate() {
                let mut row = [0.0; 11];
                row[..10].copy_from_slice(&basis(s.p, axis).map(|v| v * w));
                row[10] = w * v;
                qr.add(row, 10);
            }
        }
        for (c, qr) in coeff.iter_mut().zip(systems) {
            match qr.solve(10) {
                Ok(v) => *c = v,
                Err(Error::Degenerate) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
    // Include pixel-centre corners. Rectangular aspect matters for anisotropy.
    let [a, b] = g.output.center().map(|v| v / g.output.radius());
    let mut magnitudes = Vec::with_capacity(33 * 33);
    for j in -16..=16 {
        for i in -16..=16 {
            let [x, y] = predict(&coeff, [a * f64::from(i) / 16.0, b * f64::from(j) / 16.0]);
            let norm = x.hypot(y) * g.source.radius();
            if !norm.is_finite() {
                return Err(Error::NonFinite);
            }
            magnitudes.push(norm);
        }
    }
    magnitudes.sort_unstable_by(f64::total_cmp);
    Ok(Some(ResidualField {
        p95_px: magnitudes[(95 * magnitudes.len()).div_ceil(100) - 1],
        peak_px: magnitudes[magnitudes.len() - 1],
    }))
}
