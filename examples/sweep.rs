//! Replicate the synthetic order-selection experiment with a Rust noise stream.
use lens_calibrator::{Geometry, Options, Order, Pair, Size, evaluate, fit};
use std::error::Error;

// Same deterministic generator as the integration tests. Each draw lies in [-0.18, 0.18).
fn noise(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    0.36 * ((*state >> 11) as f64 / (1_u64 << 53) as f64 - 0.5)
}

fn grid(size: Size, columns: u32, rows: u32, b: f64, g: f64) -> Vec<Pair> {
    let (w, h) = (f64::from(size.width), f64::from(size.height));
    let (cx, cy) = ((w - 1.0) / 2.0, (h - 1.0) / 2.0);
    let mut points = Vec::new();
    for row in 0..rows {
        for col in 0..columns {
            let x = w * ((f64::from(col) + 0.5) / f64::from(columns) - 0.5);
            let y = h * ((f64::from(row) + 0.5) / f64::from(rows) - 0.5);
            let u = 4.0 * (x * x + y * y) / (w * w + h * h);
            let gain = 0.933 + b * u + g * u * u;
            points.push(Pair {
                output: [cx + x, cy + y],
                source: [cx + x * gain + 0.8, cy + y * gain - 1.25],
            });
        }
    }
    points
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = Options::default();
    let mut correct = 0;
    let mut total = 0;
    for (order, b, g) in [
        (Order::Registration, 0.0, 0.0),
        (Order::Cubic, 0.016, 0.0),
        (Order::Quintic, -0.045, 0.028),
    ] {
        let mut hits = 0;
        let mut worst = [0.0_f64; 3];
        for (width, height) in [(800, 600), (1080, 1920), (3840, 2160)] {
            let size = Size { width, height };
            let geometry = Geometry {
                output: size,
                source: size,
            };
            // Even vs odd counts place the two grids at disjoint cell centres.
            let base = grid(size, 24, 18, b, g);
            let control = grid(size, 23, 17, b, g);
            for seed in 0..12 {
                let mut state = seed as u64;
                let mut train = base.clone();
                for (index, pair) in train.iter_mut().enumerate() {
                    let bias = if (index + seed) % 29 == 0 { 4.0 } else { 0.0 };
                    pair.source[0] += noise(&mut state) + bias;
                    pair.source[1] += noise(&mut state) - bias;
                }
                let fitted = fit(geometry, &train, options)?;
                let check = evaluate(geometry, &control, fitted.model, options.tolerance_px)?;
                check.validate(options.min_consensus)?;
                let edge = check.periphery.ok_or("missing outer controls")?;
                for (max, value) in
                    worst
                        .iter_mut()
                        .zip([check.errors.median_px, check.errors.p95_px, edge.p95_px])
                {
                    *max = max.max(value);
                }
                total += 1;
                if fitted.order == order {
                    hits += 1;
                } else {
                    eprintln!(
                        "{width}x{height} seed={seed} expected={order:?} got={:?}",
                        fitted.order
                    );
                }
            }
        }
        correct += hits;
        println!("{order:?} {hits}/36 worst median, P95 and outer P95 in px {worst:.7?}");
    }
    println!("Correct orders {correct}/{total}");
    if total != 108 || correct != total {
        return Err("unexpected model selection results".into());
    }
    Ok(())
}
