mod svg;

use lens_calibrator::{
    Assessment, Error, Geometry, Model, Options, Order, Pair, Size, evaluate, fit,
};
use std::error::Error as StdError;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

const FRAME: Size = Size {
    width: 960,
    height: 640,
};
const GEOMETRY: Geometry = Geometry {
    output: FRAME,
    source: FRAME,
};
const WIDTH: f64 = 959.0;
const HEIGHT: f64 = 639.0;
const CENTER: [f64; 2] = [WIDTH / 2.0, HEIGHT / 2.0];

type DemoResult<T> = Result<T, Box<dyn StdError>>;

#[derive(Clone, Copy)]
struct Truth {
    scale: f64,
    cubic: f64,
    quintic: f64,
    shift_px: [f64; 2],
}

impl Truth {
    fn distort(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let dx = x - CENTER[0];
        let dy = y - CENTER[1];
        let diagonal_squared = f64::from(FRAME.width).powi(2) + f64::from(FRAME.height).powi(2);
        let radius_squared = 4.0 * (dx * dx + dy * dy) / diagonal_squared;
        let gain = self.scale + self.cubic * radius_squared + self.quintic * radius_squared.powi(2);
        [
            CENTER[0] + self.shift_px[0] + dx * gain,
            CENTER[1] + self.shift_px[1] + dy * gain,
        ]
    }
}

struct Case {
    label: &'static str,
    order: Order,
    truth: Truth,
    noisy: bool,
}

const BASE: Truth = Truth {
    scale: 0.96,
    cubic: 0.0,
    quintic: 0.0,
    shift_px: [2.5, -1.75],
};
const TWO_COEFFICIENTS: Truth = Truth {
    cubic: -0.32,
    quintic: 0.22,
    ..BASE
};
const CASES: [Case; 5] = [
    Case {
        label: "No radial distortion",
        order: Order::Registration,
        truth: BASE,
        noisy: false,
    },
    Case {
        label: "Barrel",
        order: Order::Cubic,
        truth: Truth {
            cubic: -0.19,
            ..BASE
        },
        noisy: false,
    },
    Case {
        label: "Pincushion",
        order: Order::Cubic,
        truth: Truth {
            cubic: 0.10,
            ..BASE
        },
        noisy: false,
    },
    Case {
        label: "Two coefficients",
        order: Order::Quintic,
        truth: TWO_COEFFICIENTS,
        noisy: false,
    },
    Case {
        label: "Noise + outliers",
        order: Order::Quintic,
        truth: TWO_COEFFICIENTS,
        noisy: true,
    },
];

struct Outcome<'a> {
    case: &'a Case,
    model: Model,
    order: Order,
    training: Assessment,
    control: Assessment,
}

fn grid(columns: u32, rows: u32, inset_x: f64, inset_y: f64) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let x = inset_x + (1.0 - 2.0 * inset_x) * f64::from(column) / f64::from(columns - 1);
            let y = inset_y + (1.0 - 2.0 * inset_y) * f64::from(row) / f64::from(rows - 1);
            points.push([WIDTH * x, HEIGHT * y]);
        }
    }
    points
}

fn noise(state: &mut u32) -> f64 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    2.0 * f64::from(*state >> 8) / f64::from(1_u32 << 24) - 1.0
}

fn pairs(points: &[[f64; 2]], truth: Truth, noisy: bool) -> Vec<Pair> {
    let mut state = 0x39ae_247d;
    points
        .iter()
        .copied()
        .enumerate()
        .map(|(index, output)| {
            let mut source = truth.distort(output);
            if noisy {
                source[0] += 0.24 * noise(&mut state);
                source[1] += 0.24 * noise(&mut state);
                if index % 23 == 0 {
                    let direction = if index % 2 == 0 { 1.0 } else { -1.0 };
                    source[0] += 6.0 * direction;
                    source[1] -= 4.0 * direction;
                }
            }
            Pair { output, source }
        })
        .collect()
}

fn csv(path: &Path, pairs: &[Pair]) -> DemoResult<()> {
    let mut content = String::from("x_out,y_out,x_src,y_src\n");
    for Pair { output, source } in pairs {
        let [x, y] = output;
        let [sx, sy] = source;
        writeln!(content, "{x:.9},{y:.9},{sx:.9},{sy:.9}")?;
    }
    fs::write(path, content)?;
    Ok(())
}

fn report(outcome: &Outcome<'_>) -> DemoResult<()> {
    let Outcome {
        case,
        model,
        order,
        training,
        control,
    } = outcome;
    let radius = FRAME.radius();
    let edge = control.periphery.ok_or("no outer control points")?;
    println!("{} | selected {order:?}", case.label);
    println!(
        "  truth  scale={:.6} cubic={:+.6} quintic={:+.6} shift_px=({:+.3}, {:+.3})",
        case.truth.scale,
        case.truth.cubic,
        case.truth.quintic,
        case.truth.shift_px[0],
        case.truth.shift_px[1]
    );
    println!(
        "  fitted scale={:.6} cubic={:+.6} quintic={:+.6} shift_px=({:+.3}, {:+.3})",
        model.scale,
        model.cubic,
        model.quintic,
        model.shift[0] * radius,
        model.shift[1] * radius
    );
    println!(
        "  training inliers {}/{} | clean control n={} median {:.4} px, P95 {:.4} px | outer n={} median {:.4} px, P95 {:.4} px",
        training.errors.inliers,
        training.errors.count,
        control.errors.count,
        control.errors.median_px,
        control.errors.p95_px,
        edge.count,
        edge.median_px,
        edge.p95_px
    );
    Ok(())
}

fn run() -> DemoResult<()> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/demo");
    fs::create_dir_all(&directory)?;
    let training_points = grid(20, 16, 0.055, 0.055);
    let control_points = grid(19, 15, 0.055 + 0.445 / 19.0, 0.055 + 0.445 / 15.0);
    let options = Options::default();
    let mut outcomes = Vec::new();
    for case in &CASES {
        let training = pairs(&training_points, case.truth, case.noisy);
        let control = pairs(&control_points, case.truth, false);
        let result = fit(GEOMETRY, &training, options)?;
        if result.order != case.order {
            return Err(format!(
                "{} selected {:?}, expected {:?}",
                case.label, result.order, case.order
            )
            .into());
        }
        let outcome = Outcome {
            case,
            model: result.model,
            order: result.order,
            training: result.assessment,
            control: evaluate(GEOMETRY, &control, result.model, options.tolerance_px)?,
        };
        report(&outcome)?;
        if case.noisy {
            csv(&directory.join("training.csv"), &training)?;
            csv(&directory.join("control.csv"), &control)?;
            fs::write(
                directory.join("grid.svg"),
                svg::grids(case.truth, result.model)?,
            )?;
            let mut shear = control.clone();
            for pair in &mut shear {
                pair.source[0] += 0.7 * (pair.output[1] - CENTER[1]) / CENTER[1];
            }
            let changed = evaluate(GEOMETRY, &shear, result.model, options.tolerance_px)?;
            outcome.control.validate(options.min_consensus)?;
            let Err(reason @ Error::ModelMismatch(_)) = changed.validate(options.min_consensus)
            else {
                return Err("expected systematic residual rejection".into());
            };
            println!(
                "  radial control applicable {:?} | shear {reason}",
                outcome.control.field
            );
            csv(&directory.join("shear.csv"), &shear)?;
            fs::write(
                directory.join("residuals.svg"),
                svg::residuals(&control, &shear, result.model, outcome.control, changed)?,
            )?;
        }
        outcomes.push(outcome);
    }
    let center_only = pairs(&grid(12, 12, 0.38, 0.38), TWO_COEFFICIENTS, false);
    match fit(GEOMETRY, &center_only, options) {
        Err(error @ Error::Coverage) => println!("Centre-only matches | rejected ({error})"),
        Err(error) => return Err(format!("expected coverage rejection, received {error}").into()),
        Ok(_) => return Err("centre-only matches unexpectedly produced a fit".into()),
    }
    csv(&directory.join("center-only.csv"), &center_only)?;
    fs::write(
        directory.join("coefficients.svg"),
        svg::coefficients(&outcomes)?,
    )?;
    println!("Generated {}", directory.display());
    Ok(())
}

fn main() -> DemoResult<()> {
    let mut args = std::env::args_os().skip(1);
    let check = match args.next() {
        None => false,
        Some(flag) if flag == "--check" && args.next().is_none() => true,
        _ => return Err("usage: demo [--check]".into()),
    };
    run()?;
    if check {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in ["grid.svg", "residuals.svg", "coefficients.svg"] {
            let expected = root.join("docs/demo").join(name);
            if fs::read(&expected)? != fs::read(root.join("target/demo").join(name))? {
                return Err(format!("Refresh {} from target/demo", expected.display()).into());
            }
        }
        println!("All three documentation SVGs match the generated files.");
    }
    Ok(())
}
