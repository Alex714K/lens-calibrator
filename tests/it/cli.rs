use super::{G, Geometry, Model, OPT, Size, split};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn sandbox() -> Result<PathBuf> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "synthetic-{}-{:?}-{}",
        std::process::id(),
        std::thread::current().id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    fs::create_dir(&path)?;
    Ok(path)
}

fn csv(dir: &Path, m: Model) -> Result<()> {
    write_pairs(&dir.join("points.csv"), &split(G, m).0)
}

fn write_pairs(path: &Path, points: &[super::Pair]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    writeln!(file, "x_out,y_out,x_src,y_src")?;
    for p in points {
        writeln!(
            file,
            "{},{},{},{}",
            p.output[0], p.output[1], p.source[0], p.source[1]
        )?;
    }
    Ok(())
}

fn cli(dir: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_lens-calibrator"))
        .args(args)
        .current_dir(dir)
        .output()
}

const EXPORT: &[&str] = &[
    "fit",
    "points.csv",
    "2400x1600",
    "--save",
    "fixed",
    "--output",
    "trial.xml",
    "--focal",
    "40",
    "--crop",
    "1.5",
];

fn coefficient(xml: &str, name: &str) -> Result<f64> {
    let (_, rest) = xml
        .split_once(&format!("{name}=\""))
        .ok_or("missing coefficient")?;
    Ok(rest.split_once('"').ok_or("missing value")?.0.parse()?)
}

#[test]
fn saved_registration_is_frozen_and_xml_uses_ideal_short_side_units() -> Result<()> {
    let dir = sandbox()?;
    csv(&dir, OPT)?;
    let result = cli(&dir, EXPORT)?;
    assert!(result.status.success(), "{:?}", result.stderr);
    let xml = fs::read_to_string(dir.join("trial.xml"))?;
    let (k1, k2) = (coefficient(&xml, "k1")?, coefficient(&xml, "k2")?);
    for p in split(G, OPT).1 {
        let dx = p.output[0] - 1199.5;
        let dy = p.output[1] - 799.5;
        let r = OPT.scale * dx.hypot(dy) / 800.0;
        let mapped = 1199.5
            + OPT.shift[0] * 1200.0f64.hypot(800.0)
            + OPT.scale * dx * (1.0 + k1 * r * r + k2 * r.powi(4));
        assert!((mapped - p.source[0]).abs() < 1e-7);
    }
    let check = ["check", "points.csv", "2400x1600", "--model", "fixed"];
    assert!(cli(&dir, &check)?.status.success());
    assert!(
        !cli(
            &dir,
            &["check", "points.csv", "2400x1599", "--model", "fixed"]
        )?
        .status
        .success()
    );
    let before = fs::read(dir.join("fixed"))?;
    assert!(!cli(&dir, EXPORT)?.status.success());
    assert_eq!(before, fs::read(dir.join("fixed"))?);
    let mut other = fs::File::create_new(dir.join("moved.csv"))?;
    writeln!(other, "x_out,y_out,x_src,y_src")?;
    for p in split(G, OPT).0 {
        writeln!(
            other,
            "{},{},{},{}",
            p.output[0],
            p.output[1],
            p.source[0] + 15.0,
            p.source[1]
        )?;
    }
    drop(other);
    assert!(
        !cli(
            &dir,
            &["check", "moved.csv", "2400x1600", "--model", "fixed"]
        )?
        .status
        .success()
    );
    Ok(())
}

#[test]
fn zero_signal_and_malformed_input_do_not_create_profiles() -> Result<()> {
    let dir = sandbox()?;
    csv(
        &dir,
        Model {
            cubic: 0.0,
            quintic: 0.0,
            ..OPT
        },
    )?;
    let out = cli(&dir, EXPORT)?;
    assert!(!out.status.success());
    assert!(String::from_utf8(out.stderr)?.contains("no measurable"));
    assert!(!dir.join("trial.xml").exists());
    let mut file = fs::File::create_new(dir.join("bad.csv"))?;
    writeln!(file, "x_out,y_out,x_src,y_src\n1,2,NaN,4")?;
    drop(file);
    let result = cli(&dir, &["fit", "bad.csv", "2400x1600"])?;
    assert!(!result.status.success());
    assert!(String::from_utf8(result.stderr)?.contains("row 2"));
    Ok(())
}

#[test]
fn rejects_fold_in_the_extrapolated_ideal_frame() -> Result<()> {
    // Positive derivative throughout observed domain (0.6-3*0.12 > 0).
    // At the ideal edge the scale-free map has derivative 1-0.36/0.6^3.
    let dir = sandbox()?;
    csv(
        &dir,
        Model {
            scale: 0.6,
            cubic: -0.12,
            quintic: 0.0,
            ..OPT
        },
    )?;
    let result = cli(&dir, EXPORT)?;
    assert!(!result.status.success());
    assert!(String::from_utf8(result.stderr)?.contains("folds"));
    assert!(!dir.join("trial.xml").exists());
    Ok(())
}

#[test]
fn portrait_export_predicts_both_axes_at_a_different_source_size() -> Result<()> {
    let dir = sandbox()?;
    let g = Geometry {
        output: Size {
            width: 800,
            height: 1200,
        },
        source: Size {
            width: 1600,
            height: 2400,
        },
    };
    let truth = Model {
        scale: 0.91,
        cubic: 0.045,
        quintic: 0.0,
        ..OPT
    };
    let (train, holdout) = split(g, truth);
    write_pairs(&dir.join("train.csv"), &train)?;
    let out = cli(
        &dir,
        &[
            "fit",
            "train.csv",
            "800x1200",
            "--source-size",
            "1600x2400",
            "--output",
            "shape.xml",
            "--focal",
            "35",
            "--crop",
            "1.25",
        ],
    )?;
    assert!(out.status.success(), "{:?}", out.stderr);
    let xml = fs::read_to_string(dir.join("shape.xml"))?;
    assert!(xml.contains("model=\"poly5\""));
    assert!(xml.contains("<aspect-ratio>2400:1600</aspect-ratio>"));
    let k1 = coefficient(&xml, "k1")?;
    let k2 = coefficient(&xml, "k2")?;
    // Transform independent ideal displacements into source pixels. The
    // rectangle has its short side along x. Framing is external to the XML.
    for p in holdout {
        let x = (p.output[0] - 399.5) * 2.0 * truth.scale;
        let y = (p.output[1] - 599.5) * 2.0 * truth.scale;
        let r = x.hypot(y) / 800.0;
        let gain = 1.0 + k1 * r.powi(2) + k2 * r.powi(4);
        let shift = 800.0_f64.hypot(1200.0);
        let dx = 799.5 + truth.shift[0] * shift + x * gain - p.source[0];
        let dy = 1199.5 + truth.shift[1] * shift + y * gain - p.source[1];
        assert!(dx.hypot(dy) < 1e-7);
    }
    Ok(())
}

#[test]
fn frozen_checks_reject_invalid_or_ambiguous_model_files() -> Result<()> {
    let dir = sandbox()?;
    csv(&dir, OPT)?;
    for (i, fields) in ["0 0 1 NaN 0", "0 0 1 0 0 1", "0 0 -1 0 0", "0 0 1 0"]
        .iter()
        .enumerate()
    {
        let name = format!("broken-{i}.fit");
        fs::write(
            dir.join(&name),
            format!("lc-fit-v1 2400x1600 2400x1600 {fields}"),
        )?;
        let out = cli(
            &dir,
            &["check", "points.csv", "2400x1600", "--model", &name],
        )?;
        assert!(!out.status.success() && out.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn systematic_mismatch_blocks_both_outputs_even_with_loose_consensus() -> Result<()> {
    let dir = sandbox()?;
    let mut points = split(G, OPT).0;
    for p in &mut points {
        p.source[1] += 0.6 * (p.output[0] - 1199.5) / 1200.0;
    }
    write_pairs(&dir.join("points.csv"), &points)?;
    let mut args = EXPORT.to_vec();
    args.extend(["--tolerance", "3"]);
    let out = cli(&dir, &args)?;
    assert!(!out.status.success());
    assert!(String::from_utf8(out.stderr)?.contains("systematic residual"));
    assert!(!dir.join("fixed").exists() && !dir.join("trial.xml").exists());
    Ok(())
}
