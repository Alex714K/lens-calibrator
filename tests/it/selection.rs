use super::{Error, G, Model, OPT, Options, Order, Pair, evaluate, fit, near, pair, random, split};

const BASE: Model = Model {
    cubic: 0.0,
    quintic: 0.0,
    ..OPT
};

fn distance(p: &Pair) -> f64 {
    (p.output[0] - 1199.5).hypot(p.output[1] - 799.5)
}

#[test]
fn repeated_edge_gains_can_outweigh_a_flat_global_median() -> Result<(), Error> {
    // The independent pixel-space oracle in main.rs also supplies a strip
    // and corner which will never enter training or order selection.
    let truth = Model {
        cubic: -0.006,
        quintic: 0.001,
        ..BASE
    };
    let (mut train, test) = split(G, truth);
    for x in 1180..1220 {
        for y in 780..820 {
            train.push(pair(G, truth, f64::from(x), f64::from(y)));
        }
    }
    let options = Options::default();
    let f = fit(G, &train, options)?;
    let [_, c, q] = f.candidates.as_slice() else {
        return Err(Error::Insufficient);
    };
    let lower = fit(
        G,
        &train,
        Options {
            max_order: Order::Cubic,
            ..options
        },
    )?;
    let held_c = evaluate(G, &test, lower.model, 1.0)?;
    let held_q = evaluate(G, &test, f.model, 1.0)?;
    assert_eq!(lower.order, Order::Cubic);
    let global_gain = c.validation.median_px - q.validation.median_px;
    assert!(global_gain > 0.0 && global_gain < options.min_gain_px);
    assert!(c.periphery.p95_px - q.periphery.p95_px > 0.1);
    for (old, new) in c.sectors.iter().zip(q.sectors) {
        assert!(old.median_px - new.median_px > options.min_gain_px);
    }
    assert_eq!(f.order, Order::Quintic);
    near(f.model, truth, 1e-9);
    assert!(held_c.errors.p95_px > 0.05 && held_q.errors.p95_px < 1e-7);
    assert!(held_c.periphery.ok_or(Error::Coverage)?.p95_px > 0.2);
    assert!(held_q.periphery.ok_or(Error::Coverage)?.p95_px < 1e-7);
    Ok(())
}

#[test]
fn noisy_controls_keep_the_true_order() -> Result<(), Error> {
    for (b, expected) in [(0.0, Order::Registration), (0.004, Order::Cubic)] {
        let truth = Model { cubic: b, ..BASE };
        for mut state in [71, 938, 12081] {
            let (mut train, _) = split(G, truth);
            for p in &mut train {
                for x in &mut p.source {
                    *x += 0.4 * (random(&mut state) - 0.5);
                }
            }
            let f = fit(G, &train, Options::default())?;
            assert_eq!(f.order, expected);
            near(f.model, truth, 0.0002);
        }
    }
    Ok(())
}

#[test]
fn a_better_median_cannot_override_a_worse_peripheral_tail() -> Result<(), Error> {
    let (mut train, _) = split(
        G,
        Model {
            cubic: 0.001,
            ..BASE
        },
    );
    // The extreme corners depart from a cubic trend in the opposite
    // direction. A single polynomial would improve most points at their expense.
    for p in &mut train {
        if distance(p) > 1280.0 {
            *p = pair(
                G,
                Model {
                    cubic: -0.0004,
                    ..BASE
                },
                p.output[0],
                p.output[1],
            );
        }
    }
    let options = Options {
        max_order: Order::Cubic,
        tolerance_px: 3.0,
        ..Options::default()
    };
    // At full amplitude even the preferred registration has a large spatial bias.
    assert!(matches!(
        fit(G, &train, options),
        Err(Error::ModelMismatch(_))
    ));
    // Retain the order-selection check at one quarter of the same displacement.
    for p in &mut train {
        let reference = pair(G, BASE, p.output[0], p.output[1]);
        for (v, r) in p.source.iter_mut().zip(reference.source) {
            *v = r + (*v - r) / 4.0;
        }
    }
    let f = fit(G, &train, options)?;
    let [r, c] = f.candidates.as_slice() else {
        return Err(Error::Insufficient);
    };
    assert!(c.validation.median_px < r.validation.median_px * 0.5);
    assert!(c.periphery.p95_px > r.periphery.p95_px * 1.1);
    assert_eq!(f.order, Order::Registration);
    Ok(())
}

#[test]
fn a_dense_biased_patch_does_not_create_radial_distortion() -> Result<(), Error> {
    let (mut train, _) = split(G, BASE);
    for x in 40..80 {
        for y in 40..80 {
            let mut p = pair(G, BASE, f64::from(x), f64::from(y));
            p.source[0] += 0.5;
            p.source[1] += 0.35;
            train.push(p);
        }
    }
    let f = fit(G, &train, Options::default())?;
    assert_eq!(f.order, Order::Registration);
    near(f.model, BASE, 1e-8);
    Ok(())
}

#[test]
fn one_peripheral_tile_cannot_represent_a_whole_sector() {
    let (mut train, _) = split(G, BASE);
    train.retain(|p| p.output[0] > 1199.5 || p.output[1] > 799.5 || distance(p) < 1081.0);
    train.extend(std::iter::repeat_n(pair(G, BASE, 90.0, 70.0), 100));
    assert!(matches!(
        fit(G, &train, Options::default()),
        Err(Error::Coverage)
    ));
}

#[test]
fn pooled_agreement_cannot_hide_a_bad_sector() -> Result<(), Error> {
    let (mut train, _) = split(G, BASE);
    for (i, p) in train.iter_mut().enumerate() {
        if distance(p) > 1082.0 && p.output[0] < 1199.5 && p.output[1] < 799.5 && i % 2 == 0 {
            p.source[0] += 3.0;
        }
    }
    let a = evaluate(G, &train, BASE, 1.0)?;
    let edge = a.periphery.ok_or(Error::Coverage)?;
    assert!(a.coverage.sufficient() && edge.inliers * 10 > edge.count * 7);
    assert_eq!(a.validate(0.7), Err(Error::NoConsensus));
    assert!(matches!(
        fit(G, &train, Options::default()),
        Err(Error::NoConsensus)
    ));
    Ok(())
}

#[test]
fn tightly_spaced_rings_can_fit_points_but_predict_unstable_corners() -> Result<(), Error> {
    let truth = Model {
        scale: 0.85,
        cubic: -0.12,
        quintic: 0.1,
        ..BASE
    };
    let mut data = Vec::new();
    let mut seed = 1701;
    for radius in [0.27, 0.31, 0.81] {
        for i in 0..256 {
            let theta = f64::from(i) * std::f64::consts::TAU / 256.0;
            let (dy, dx) = theta.sin_cos();
            let r = radius * 1200.0_f64.hypot(800.0);
            let (x, y) = (1199.5 + r * dx, 799.5 + r * dy);
            if (0.0..=2399.0).contains(&x) && (0.0..=1599.0).contains(&y) {
                let mut p = pair(G, truth, x, y);
                let offset = 0.16 * (random(&mut seed) - 0.5);
                p.source[0] += offset * dx;
                p.source[1] += offset * dy;
                data.push(p);
            }
        }
    }
    // The fits and their predictions are independent of the tolerance.
    // At 0.2 px the residuals still pass but the drift bound fails.
    let f = fit(G, &data, Options::default())?;
    assert_eq!(f.order, Order::Quintic);
    assert!(f.candidates[2].validation.p95_px < 0.1);
    evaluate(G, &data, f.model, 0.2)?.validate(0.7)?;
    let strict = Options {
        tolerance_px: 0.2,
        ..Options::default()
    };
    assert!(matches!(fit(G, &data, strict), Err(Error::Degenerate)));
    Ok(())
}

#[test]
fn coherent_error_is_separate_from_point_consensus() -> Result<(), Error> {
    for amplitude in [0.1, 0.65] {
        let (mut train, _) = split(G, OPT);
        for p in &mut train {
            p.source[0] += amplitude * (p.output[1] - 799.5) / 800.0;
        }
        let a = evaluate(G, &train, OPT, 1.0)?;
        assert_eq!(a.errors.inliers, train.len());
        let result = fit(G, &train, Options::default());
        if amplitude < 0.2 {
            a.validate(0.7)?;
            assert_eq!(result?.order, Order::Quintic);
        } else {
            assert!(matches!(a.validate(0.7), Err(Error::ModelMismatch(_))));
            assert!(matches!(result, Err(Error::ModelMismatch(_))));
        }
    }
    Ok(())
}

#[test]
fn a_radially_directed_error_can_still_depend_on_angle() -> Result<(), Error> {
    let (mut train, _) = split(G, BASE);
    for p in &mut train {
        let x = (p.output[0] - 1199.5) / 1200.0;
        let y = (p.output[1] - 799.5) / 1200.0;
        p.source[0] += 0.7 * x * x;
        p.source[1] += 0.7 * x * y;
    }
    let a = evaluate(G, &train, BASE, 1.0)?;
    assert_eq!(a.errors.inliers, train.len());
    assert!(matches!(a.validate(0.7), Err(Error::ModelMismatch(_))));
    Ok(())
}

#[test]
fn two_diagonals_leave_the_quadratic_field_undetermined() -> Result<(), Error> {
    let mut data = Vec::new();
    for i in -50..=50 {
        for sign in [-1.0, 1.0] {
            data.push(pair(
                G,
                BASE,
                1199.5 + 22.0 * f64::from(i),
                799.5 + sign * 15.0 * f64::from(i),
            ));
        }
    }
    let a = evaluate(G, &data, BASE, 1.0)?;
    assert!(a.coverage.sufficient());
    assert_eq!(a.validate(0.7), Err(Error::Inconclusive));
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::Inconclusive)
    ));
    Ok(())
}

#[test]
fn a_wrong_frozen_quintic_can_hide_under_point_tolerance() -> Result<(), Error> {
    let size = super::Size {
        width: 1000,
        height: 1000,
    };
    let g = super::Geometry {
        output: size,
        source: size,
    };
    let m = Model {
        scale: 0.95,
        shift: [0.0; 2],
        ..BASE
    };
    let truth = Model {
        quintic: 0.9 / size.radius(),
        ..m
    };
    let mut points = Vec::new();
    for j in 0..16 {
        for i in 0..24 {
            points.push(pair(
                g,
                truth,
                (f64::from(i) + 0.5) * 1000.0 / 24.0 - 0.5,
                (f64::from(j) + 0.5) * 1000.0 / 16.0 - 0.5,
            ));
        }
    }
    let a = evaluate(g, &points, m, 1.0)?;
    assert_eq!(a.errors.inliers, points.len());
    assert!(matches!(a.validate(0.7), Err(Error::ModelMismatch(_))));
    Ok(())
}
