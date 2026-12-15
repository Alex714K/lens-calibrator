mod cases;

use cases::{Case, FAMILIES, Family, Level};
use lens_calibrator::{Fit, Options, fit};
use std::{env, process::ExitCode, time::Instant};

const DEVELOPMENT_SEED: u64 = 0x7138cbfeedf05b19;
const CONTROL_SEED: u64 = 0x90aef431672cc384;
const P95_BUDGET_PX: f64 = 0.25;
const MAX_BUDGET_PX: f64 = 0.50;

#[derive(Default)]
struct Counts {
    within: usize,
    over: usize,
    model_mismatch: usize,
    inconclusive: usize,
    other_error: usize,
    fit_us: u128,
}

fn measure(fitted: &Fit, case: &Case) -> (f64, f64) {
    let mut errors: Vec<_> = case
        .control
        .iter()
        .map(|pair| {
            fitted
                .model
                .map(case.geometry, pair.output)
                .ok()
                .map(|[x, y]| (x - pair.source[0]).hypot(y - pair.source[1]))
                .filter(|error| error.is_finite())
                .unwrap_or(f64::INFINITY)
        })
        .collect();
    errors.sort_unstable_by(f64::total_cmp);
    let rank = (errors.len() * 95).div_ceil(100);
    let max = errors.last().copied().unwrap_or(f64::INFINITY);
    let p95 = errors.get(rank.saturating_sub(1)).copied().unwrap_or(max);
    (p95, max)
}

fn run_case(
    family: Family,
    level: Level,
    replica: usize,
    seed: u64,
    counts: &mut Counts,
) -> Result<(), String> {
    let case = cases::generate(seed, family, level, replica);
    let amplitude = case.amplitude_px;
    if (amplitude - level.amplitude()).abs() > 1e-5 {
        return Err(format!(
            "unexpected truth amplitude {amplitude:.9} px for {family:?}/{level:?}/{replica}"
        ));
    }
    let start = Instant::now();
    let result = fit(case.geometry, &case.training, Options::default());
    let fit_us = start.elapsed().as_micros();
    counts.fit_us += fit_us;
    let n = case.training.len();
    match result {
        Ok(fitted) => {
            let (p95, max) = measure(&fitted, &case);
            let status = if p95 <= P95_BUDGET_PX && max <= MAX_BUDGET_PX {
                counts.within += 1;
                "within"
            } else {
                counts.over += 1;
                "over"
            };
            println!(
                "{family:?},{level:?},{replica},{n},{status},{:?},{p95:.9},{max:.9},{fit_us},{amplitude:.9}",
                fitted.order
            );
        }
        Err(error) => {
            let debug = format!("{error:?}");
            let variant = debug
                .split(['(', '{', ' '])
                .next()
                .unwrap_or("UnknownError");
            let status = if debug.starts_with("ModelMismatch") {
                counts.model_mismatch += 1;
                "model_mismatch"
            } else if debug.starts_with("Inconclusive") {
                counts.inconclusive += 1;
                "inconclusive"
            } else {
                counts.other_error += 1;
                "other_error"
            };
            println!(
                "{family:?},{level:?},{replica},{n},{status},{variant},,,{fit_us},{amplitude:.9}"
            );
        }
    }
    Ok(())
}

fn meets_target(family: Family, level: Level, n: usize, counts: &Counts) -> bool {
    match level {
        Level::Nominal if matches!(family, Family::CenterOnly | Family::MissingSector) => {
            counts.within + counts.over == 0
        }
        Level::Nominal => counts.over == 0 && counts.within * 100 >= n * 95,
        Level::Weak => counts.over == 0 && counts.within * 100 >= n * 90,
        Level::Moderate | Level::Strong => counts.over * 100 <= n * 5,
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let (seed, replicas) = match (args.next().as_deref(), args.next()) {
        (Some("development"), None) => (DEVELOPMENT_SEED, 8),
        (Some("control"), None) => (CONTROL_SEED, 24),
        _ => {
            eprintln!("usage: applicability <development|control>");
            return ExitCode::FAILURE;
        }
    };
    println!("family,level,replica,training_count,status,result,p95_px,max_px,fit_us,amplitude_px");
    eprintln!("family,level,n,within,over,model_mismatch,inconclusive,other_error,fit_us,target");
    let mut total_fit_us = 0;
    for family in FAMILIES {
        let levels: &[Level] = if family.out_of_family() {
            &[Level::Weak, Level::Moderate, Level::Strong]
        } else {
            &[Level::Nominal]
        };
        for &level in levels {
            let mut counts = Counts::default();
            for replica in 0..replicas {
                if let Err(error) = run_case(family, level, replica, seed, &mut counts) {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            }
            let target = if meets_target(family, level, replicas, &counts) {
                "met"
            } else {
                "missed"
            };
            eprintln!(
                "{family:?},{level:?},{replicas},{},{},{},{},{},{},{target}",
                counts.within,
                counts.over,
                counts.model_mismatch,
                counts.inconclusive,
                counts.other_error,
                counts.fit_us
            );
            total_fit_us += counts.fit_us;
        }
    }
    eprintln!("total_fit_us={total_fit_us}");
    ExitCode::SUCCESS
}

#[test]
fn a_shifted_quintic_can_miss_the_corner_budget_despite_small_p95() {
    let case = cases::generate(
        DEVELOPMENT_SEED,
        Family::DisplacedCenter,
        Level::Moderate,
        3,
    );
    assert!(matches!(
        fit(case.geometry, &case.training, Options::default()),
        Err(lens_calibrator::Error::ModelMismatch(_))
    ));
}
