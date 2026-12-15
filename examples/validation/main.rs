//! Compile private partition variants under target without changing the library.
mod cases;
use std::{env, error::Error, fs, process::Command};

fn replace(s: &mut String, from: &str, to: String) -> Result<(), Box<dyn Error>> {
    if s.matches(from).count() != 1 {
        return Err(format!("unexpected source for {from}").into());
    }
    *s = s.replace(from, &to);
    Ok(())
}

fn variant(
    name: &str,
    [x, y, k, step, min]: [usize; 5],
    phase: &str,
) -> Result<(), Box<dyn Error>> {
    let mut lib = include_str!("../../src/lib.rs").to_owned();
    let mut solver = include_str!("../../src/estimate.rs").to_owned();
    replace(
        &mut lib,
        "COLUMNS: usize = 12;",
        format!("COLUMNS: usize = {x};"),
    )?;
    replace(&mut lib, "ROWS: usize = 8;", format!("ROWS: usize = {y};"))?;
    replace(
        &mut lib,
        "FOLDS: usize = 5;",
        format!("FOLDS: usize = {k};"),
    )?;
    replace(&mut lib, "col + 2 * row", format!("col + {step} * row"))?;
    replace(
        &mut solver,
        "folds.len() < 4",
        format!("folds.len() < {min}"),
    )?;
    replace(
        &mut solver,
        "old.outer_folds) >= 3",
        format!("old.outer_folds) >= {}", k / 2 + 1),
    )?;
    lib.push_str(&format!("\nextern crate self as lens_calibrator;\nmod cases;\nfn main()->Result<(),Box<dyn std::error::Error>>{{cases::run(\"{phase}\",\"{name}\",[{x},{y},{k},{step}])}}\n"));
    let dir = env::current_dir()?.join("target/validation").join(name);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("main.rs"), lib)?;
    fs::write(dir.join("estimate.rs"), solver)?;
    fs::write(
        dir.join("diagnostic.rs"),
        include_str!("../../src/diagnostic.rs"),
    )?;
    fs::write(dir.join("cases.rs"), include_str!("cases.rs"))?;
    let exe = dir.join(format!("probe{}", env::consts::EXE_SUFFIX));
    if !Command::new("rustc")
        .current_dir(&dir)
        .args(["--edition=2024", "-Funsafe-code", "-O", "main.rs", "-o"])
        .arg(&exe)
        .status()?
        .success()
        || !Command::new(exe).status()?.success()
    {
        return Err("partition probe failed".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let phase = env::args().nth(1).ok_or("specify select or final")?;
    if !matches!(phase.as_str(), "select" | "final") {
        return Err("unknown phase".into());
    }
    fs::create_dir_all("target/validation")?;
    cases::run(&phase, "base", [12, 8, 5, 2])?;
    if phase == "select" {
        for (name, v) in [
            ("prior", [8, 8, 5, 2, 5]),
            ("small", [8, 8, 5, 2, 4]),
            ("large", [12, 12, 5, 2, 4]),
            ("four", [12, 8, 4, 2, 3]),
            ("seven", [12, 8, 7, 2, 6]),
            ("diagonal", [12, 8, 5, 1, 4]),
            ("min3", [12, 8, 5, 2, 3]),
            ("min5", [12, 8, 5, 2, 5]),
        ] {
            variant(name, v, &phase)?;
        }
    }
    Ok(())
}
