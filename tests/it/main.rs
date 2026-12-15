mod cli;
mod selection;
use lens_calibrator::{Error, Geometry, Model, Options, Order, Pair, Size, evaluate, fit};

#[test]
fn a_consistent_centre_cannot_mask_peripheral_failure() -> Result<(), Error> {
    let (mut data, _) = split(G, OPT);
    for (index, p) in data.iter_mut().enumerate() {
        if (p.output[0] - 1199.5).hypot(p.output[1] - 799.5) > 1082.0 && index % 2 == 0 {
            p.source[0] += 12.0;
        }
    }
    let a = evaluate(G, &data, OPT, 1.0)?;
    assert!(a.coverage.sufficient() && a.errors.inliers * 10 > a.errors.count * 8);
    assert_eq!(a.validate(0.7), Err(Error::NoConsensus));
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::NoConsensus)
    ));
    Ok(())
}

const WIDE: Size = Size {
    width: 2400,
    height: 1600,
};
const G: Geometry = Geometry {
    output: WIDE,
    source: WIDE,
};
const OPT: Model = Model {
    shift: [0.001, -0.002],
    scale: 0.973,
    cubic: -0.064,
    quintic: 0.051,
};

// Independent pixel-space oracle. Do not call the calibration map, normalization,
// radius helper or spatial split. Synthetic coefficients are arbitrary.
fn diagonal(s: Size) -> f64 {
    (f64::from(s.width).powi(2) + f64::from(s.height).powi(2)).sqrt()
}

fn pair(g: Geometry, m: Model, x: f64, y: f64) -> Pair {
    let w = f64::from(g.output.width);
    let h = f64::from(g.output.height);
    let (dx, dy) = (x + 0.5 - w / 2.0, y + 0.5 - h / 2.0);
    let r = 2.0 * (dx * dx + dy * dy).sqrt() / diagonal(g.output);
    let a = (m.scale + m.cubic * r.powi(2) + m.quintic * r.powi(4)) * diagonal(g.source)
        / diagonal(g.output);
    let target = |d: f64, shift: f64, n: u32| {
        d * a + 0.5 * (f64::from(n) - 1.0 + shift * diagonal(g.source))
    };
    Pair {
        output: [x, y],
        source: [
            target(dx, m.shift[0], g.source.width),
            target(dy, m.shift[1], g.source.height),
        ],
    }
}

fn split(g: Geometry, m: Model) -> (Vec<Pair>, Vec<Pair>) {
    let mut train = Vec::new();
    let mut test = Vec::new();
    for i in 0..32 {
        for j in 0..24 {
            let x = (i as f64 + 0.5) / 32.0;
            let y = (j as f64 + 0.5) / 24.0;
            let p = pair(
                g,
                m,
                x * f64::from(g.output.width) - 0.5,
                y * f64::from(g.output.height) - 0.5,
            );
            // Withhold a complete strip plus one corner block.
            if (0.32..0.44).contains(&x) || (x > 0.89 && y < 0.10) {
                test.push(p)
            } else {
                train.push(p)
            }
        }
    }
    (train, test)
}

fn near(a: Model, b: Model, t: f64) {
    assert!((a.scale - b.scale).abs() < t);
    assert!((a.cubic - b.cubic).abs() < t);
    assert!((a.quintic - b.quintic).abs() < t);
    for i in 0..2 {
        assert!((a.shift[i] - b.shift[i]).abs() < t)
    }
}

#[test]
fn recovers_sign_order_scale_and_offset_on_independent_blocks() -> Result<(), Error> {
    let portrait = Size {
        width: 801,
        height: 1203,
    };
    let square = Size {
        width: 1024,
        height: 1024,
    };
    for g in [
        G,
        Geometry {
            output: portrait,
            source: Size {
                width: 1602,
                height: 2406,
            },
        },
        Geometry {
            output: square,
            source: square,
        },
        Geometry {
            output: WIDE,
            source: Size {
                width: 1512,
                height: 1080,
            },
        },
    ] {
        for (b, c, order) in [
            (0.0, 0.0, Order::Registration),
            (-0.04, 0.0, Order::Cubic),
            (0.04, 0.0, Order::Cubic),
            (OPT.cubic, OPT.quintic, Order::Quintic),
        ] {
            let m = Model {
                scale: 0.86,
                cubic: b,
                quintic: c,
                ..OPT
            };
            let (train, test) = split(g, m);
            let f = fit(g, &train, Options::default())?;
            assert_eq!(f.order, order);
            near(f.model, m, 1e-9);
            assert!(evaluate(g, &test, f.model, 0.1)?.errors.p95_px < 1e-7);
            let mapped = f.model.map(g, test[0].output)?;
            assert!((mapped[0] - test[0].source[0]).abs() < 1e-7);
            assert!((mapped[1] - test[0].source[1]).abs() < 1e-7);
        }
    }
    Ok(())
}

fn random(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*state >> 11) as f64 / ((1u64 << 53) as f64)
}

#[test]
fn mixed_noise_and_mismatches_preserve_true_parameters() -> Result<(), Error> {
    let (mut train, test) = split(G, OPT);
    let mut seed = 0xdecaf;
    for p in &mut train {
        for x in p.source.iter_mut().chain(&mut p.output) {
            *x += 0.12 * (random(&mut seed) - 0.5)
        }
        if random(&mut seed) < 0.18 {
            p.source = [random(&mut seed) * 2399.0, random(&mut seed) * 1599.0];
        }
    }
    let f = fit(G, &train, Options::default())?;
    near(f.model, OPT, 0.001);
    let e = f.assessment.errors;
    assert!(e.inliers < e.count && e.p95_px > 100.0 && e.median_px < 0.15);
    assert!(evaluate(G, &test, f.model, 0.1)?.errors.p95_px < 0.05);
    Ok(())
}

#[test]
fn no_measurable_signal_stays_registration_only() -> Result<(), Error> {
    let mut seed = 41;
    for b in [0.0, 0.000001] {
        let m = Model {
            shift: [0.0; 2],
            scale: 1.0,
            cubic: b,
            quintic: 0.0,
        };
        let (mut data, _) = split(G, m);
        if b != 0.0 {
            for p in &mut data {
                p.source[1] += 0.2 * (random(&mut seed) - 0.5);
            }
        }
        let f = fit(G, &data, Options::default())?;
        assert_eq!(f.order, Order::Registration);
        near(f.model, m, 0.0001);
    }
    Ok(())
}

#[test]
fn a_restricted_order_cannot_explain_a_strong_two_term_map() {
    let (data, _) = split(G, OPT);
    let options = Options {
        max_order: Order::Cubic,
        tolerance_px: 0.15,
        ..Options::default()
    };
    assert!(matches!(fit(G, &data, options), Err(Error::NoConsensus)));
}

#[test]
fn rejects_missing_periphery_even_if_false_matches_fill_the_corners() {
    let (mut data, _) = split(G, OPT);
    let few = &data[..7];
    assert!(matches!(
        fit(G, few, Options::default()),
        Err(Error::Insufficient)
    ));
    let mut line = vec![data[0]; 100];
    for (i, p) in line.iter_mut().enumerate() {
        *p = pair(G, OPT, i as f64 * 20.0, 400.0);
    }
    assert!(matches!(
        fit(G, &line, Options::default()),
        Err(Error::Coverage)
    ));
    let mut centre = data.clone();
    centre.retain(|p| (p.output[0] - 1200.0).abs() < 400.0);
    assert!(matches!(
        fit(G, &centre, Options::default()),
        Err(Error::Coverage)
    ));
    for p in &mut data {
        if p.output[0] < 600.0 && p.output[1] < 400.0 {
            p.source = [800.0, 600.0];
        }
    }
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::Coverage)
    ));
}

#[test]
fn two_rings_leave_three_radial_terms_ambiguous() {
    let mut data = Vec::new();
    for radius in [0.27, 0.81] {
        for i in 0..512 {
            let t = std::f64::consts::TAU * i as f64 / 512.0;
            let r = radius * diagonal(WIDE) / 2.0;
            let (x, y) = (1199.5 + r * t.cos(), 799.5 + r * t.sin());
            if (0.0..=2399.0).contains(&x) && (0.0..=1599.0).contains(&y) {
                data.push(pair(G, OPT, x, y));
            }
        }
    }
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::Degenerate)
    ));
}

#[test]
fn rejects_competing_translations() {
    let (mut data, _) = split(G, OPT);
    for (i, p) in data.iter_mut().enumerate() {
        p.source[0] += if i % 2 == 0 { 12.0 } else { -12.0 };
    }
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::NoConsensus)
    ));
}

#[test]
fn rejects_a_fold_between_centre_and_edge_and_negative_scale() {
    let m = Model {
        scale: 0.85,
        cubic: -1.6,
        quintic: 1.15,
        ..OPT
    };
    assert!(m.scale + 3.0 * m.cubic + 5.0 * m.quintic > 0.0);
    assert_eq!(m.min_derivative(), Err(Error::Fold));
    let (data, _) = split(G, m);
    assert!(matches!(
        fit(G, &data, Options::default()),
        Err(Error::Fold)
    ));
    assert_eq!(
        Model { scale: -0.1, ..OPT }.min_derivative(),
        Err(Error::Fold)
    );
}

#[test]
fn rejects_invalid_numbers_and_geometry() {
    let (mut data, _) = split(G, OPT);
    let invalid = Geometry {
        output: Size {
            width: 0,
            height: 10,
        },
        ..G
    };
    assert!(matches!(
        fit(invalid, &data, Options::default()),
        Err(Error::BadGeometry)
    ));
    for v in [f64::NAN, f64::INFINITY, -1.0] {
        data[0].output[1] = v;
        assert!(matches!(
            fit(G, &data, Options::default()),
            Err(Error::BadPoint)
        ));
        assert!(matches!(
            fit(
                G,
                &data,
                Options {
                    tolerance_px: v,
                    ..Options::default()
                }
            ),
            Err(Error::BadOptions)
        ));
    }
    assert_eq!(
        Model {
            quintic: f64::MAX,
            ..OPT
        }
        .min_derivative(),
        Err(Error::NonFinite)
    );
}

#[test]
fn frozen_validation_preserves_registration_across_resolutions() -> Result<(), Error> {
    let (data, _) = split(G, OPT);
    let m = fit(G, &data, Options::default())?.model;
    let size = Size {
        width: 1200,
        height: 800,
    };
    let small = Geometry {
        output: size,
        source: size,
    };
    let (_, test) = split(small, OPT);
    assert!(evaluate(small, &test, m, 0.1)?.errors.p95_px < 1e-7);
    let (_, changed) = split(
        small,
        Model {
            shift: [0.015, 0.0],
            ..OPT
        },
    );
    assert!(evaluate(small, &changed, m, 1.0)?.errors.median_px > 5.0);
    Ok(())
}

#[test]
fn consensus_includes_the_exact_requested_fraction() -> Result<(), Error> {
    // Keep a clean border and two centre rows. Changing one interior match
    // tests only the global threshold, with the same peripheral support.
    let mut data = Vec::new();
    let mut interior = Vec::new();
    for j in 0..10 {
        for i in 0..10 {
            if (2..8).contains(&i) && !(4..6).contains(&j) {
                interior.push(data.len());
            }
            data.push(pair(
                G,
                OPT,
                119.5 + 240.0 * f64::from(i),
                79.5 + 160.0 * f64::from(j),
            ));
        }
    }
    for &i in &interior[..45] {
        data[i].source[0] += 4.0;
    }
    let exact = evaluate(G, &data, OPT, 1.0)?;
    assert_eq!(exact.errors.inliers, 55);
    exact.validate(0.55)?;
    data[interior[45]].source[0] += 4.0;
    let below = evaluate(G, &data, OPT, 1.0)?;
    assert_eq!(below.errors.inliers, 54);
    assert_eq!(below.validate(0.55), Err(Error::NoConsensus));
    Ok(())
}

#[test]
fn peripheral_diagnostics_reveal_local_mismatches() -> Result<(), Error> {
    let (mut data, _) = split(G, OPT);
    for p in &mut data {
        if (p.output[0] - 1199.5).hypot(p.output[1] - 799.5) > 1100.0 {
            p.source[0] += 2.0;
        }
    }
    let a = evaluate(G, &data, OPT, 1.0)?;
    let outer = a.periphery.ok_or(Error::Coverage)?;
    assert!(outer.count < a.errors.count && outer.p95_px > 1.5 && a.errors.median_px < 0.1);
    Ok(())
}

#[test]
fn manually_constructed_assessment_rejects_invalid_field_metrics() {
    use lens_calibrator::{Assessment, Coverage, ResidualField, Residuals};

    let errors = Residuals {
        median_px: 0.0,
        p95_px: 0.0,
        count: 32,
        inliers: 32,
    };
    let assessment = Assessment {
        field: None,
        errors,
        periphery: Some(errors),
        sectors: [Some(errors); 4],
        coverage: Coverage {
            tiles: 24,
            corners: [2; 4],
            sector_tiles: [2; 4],
            max_radius: 0.9,
            central: 4,
        },
    };

    assert_eq!(assessment.validate(0.7), Err(Error::Inconclusive));
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for (p95_px, peak_px) in [(value, 0.1), (0.1, value)] {
            let a = Assessment {
                field: Some(ResidualField { p95_px, peak_px }),
                ..assessment
            };
            assert_eq!(a.validate(0.7), Err(Error::NonFinite));
        }
    }
    for (p95_px, peak_px) in [(-0.1, 0.1), (0.0, -0.1), (0.2, 0.1)] {
        let a = Assessment {
            field: Some(ResidualField { p95_px, peak_px }),
            ..assessment
        };
        assert_eq!(a.validate(0.7), Err(Error::BadOptions));
    }
    for (p95_px, peak_px) in [(0.0, 0.0), (0.25, 0.25), (0.25, 0.50)] {
        let a = Assessment {
            field: Some(ResidualField { p95_px, peak_px }),
            ..assessment
        };
        assert_eq!(a.validate(0.7), Ok(()));
    }
}
