//! File formats live in the CLI. Only point pairs reach the estimator.
mod xml;
use lens_calibrator::{Assessment, Geometry, Model, Options, Order, Pair, Size, evaluate, fit};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufRead, BufReader, Write},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "lens-calibrator fit PAIRS.csv WxH [--max-order 0|1|2] [--min-gain PX]
    [--save MODEL] [--output XML --focal MM --crop FACTOR]
lens-calibrator check PAIRS.csv WxH --model MODEL
Both commands accept [--source-size WxH] [--tolerance PX]. Outputs must be new files.
CSV starts with x_out,y_out,x_src,y_src. The first pixel centre is (0,0).
Errors and tolerance use source pixels. The check command never refits.";

fn size(s: &str) -> Result<Size> {
    let (w, h) = s.split_once('x').ok_or("expected widthxheight")?;
    let size = Size {
        width: w.parse()?,
        height: h.parse()?,
    };
    if size.width < 2 || size.height < 2 {
        return Err("invalid dimensions".into());
    }
    Ok(size)
}

fn read_pairs(path: &str) -> Result<Vec<Pair>> {
    let mut lines = BufReader::new(fs::File::open(path)?).lines();
    let header = lines.next().ok_or("empty CSV")??;
    let columns: Vec<_> = header.trim_start_matches('\u{feff}').split(',').collect();
    if columns.get(..4) != Some(&["x_out", "y_out", "x_src", "y_src"][..]) {
        return Err("expected x_out,y_out,x_src,y_src as the first four CSV columns".into());
    }
    let mut pairs = Vec::new();
    for (index, line) in lines.enumerate() {
        let line = line?;
        let mut fields = line.split(',');
        let mut number = || {
            fields
                .next()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("invalid coordinate at row {}", index + 2))
        };
        let pair = Pair {
            output: [number()?, number()?],
            source: [number()?, number()?],
        };
        if fields.count() + 4 != columns.len() {
            return Err(format!("wrong field count at row {}", index + 2).into());
        }
        pairs.push(pair);
    }
    Ok(pairs)
}

fn save(path: &str, text: &str) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(text.as_bytes())?;
    file.flush()?;
    Ok(())
}

fn snapshot(g: Geometry, m: Model) -> String {
    let size = |s: Size| format!("{}x{}", s.width, s.height);
    format!(
        "lc-fit-v1 {} {} {} {} {} {} {}\n",
        size(g.output),
        size(g.source),
        m.shift[0],
        m.shift[1],
        m.scale,
        m.cubic,
        m.quintic
    )
}

fn same_aspect(a: Size, b: Size) -> bool {
    u64::from(a.width) * u64::from(b.height) == u64::from(a.height) * u64::from(b.width)
}

fn frozen(g: Geometry, path: &str) -> Result<Model> {
    let text = fs::read_to_string(path)?;
    let tokens: Vec<_> = text.split_whitespace().collect();
    let ["lc-fit-v1", out, src, x, y, s, b, c] = tokens.as_slice() else {
        return Err("invalid model file".into());
    };
    if !same_aspect(size(out)?, g.output) || !same_aspect(size(src)?, g.source) {
        return Err("aspect ratio changed since fitting".into());
    }
    let model = Model {
        shift: [x.parse()?, y.parse()?],
        scale: s.parse()?,
        cubic: b.parse()?,
        quintic: c.parse()?,
    };
    model.min_derivative()?;
    Ok(model)
}

fn report(g: Geometry, m: Model, a: Assessment) -> Result<()> {
    if let Some(field) = a.field {
        println!(
            "systematic_p95_px={:.6} limit=0.25 systematic_peak_px={:.6} limit=0.50",
            field.p95_px, field.peak_px
        );
    }
    let e = a.errors;
    let c = a.coverage;
    println!(
        "scale={} cubic={} quintic={} shift_px=({}, {}) min_derivative={:.8}",
        m.scale,
        m.cubic,
        m.quintic,
        m.shift[0] * g.source.radius(),
        m.shift[1] * g.source.radius(),
        m.min_derivative()?
    );
    println!(
        "median_px={:.6} p95_px={:.6} inliers={}/{} tiles={}/96 corners={:?} central={} max_radius={:.4}",
        e.median_px, e.p95_px, e.inliers, e.count, c.tiles, c.corners, c.central, c.max_radius
    );
    if let Some(p) = a.periphery {
        println!(
            "outer_n={} outer_median_px={:.6} outer_p95_px={:.6}",
            p.count, p.median_px, p.p95_px
        );
    }
    for ((name, stats), tiles) in ["TL", "TR", "BL", "BR"]
        .into_iter()
        .zip(a.sectors)
        .zip(c.sector_tiles)
    {
        if let Some(s) = stats {
            println!(
                "outer_sector={name} median_px={:.6} p95_px={:.6} inliers={}/{} inlier_tiles={tiles}",
                s.median_px, s.p95_px, s.inliers, s.count
            );
        } else {
            println!("outer_sector={name} no_points");
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().map_err(|_| "expected UTF-8 arguments"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut args = args.into_iter();
    let action = args.next().ok_or(HELP)?;
    if action == "--help" || action == "-h" {
        println!("{HELP}");
        return Ok(());
    }
    let path = args.next().ok_or(HELP)?;
    let output = size(&args.next().ok_or(HELP)?)?;
    let mut flags = BTreeMap::new();
    while let Some(k) = args.next() {
        let value = args.next().ok_or(HELP)?;
        if !k.starts_with("--") || value.starts_with("--") || flags.insert(k, value).is_some() {
            return Err("invalid or duplicate option".into());
        }
    }
    let source = flags
        .remove("--source-size")
        .as_deref()
        .map(size)
        .transpose()?
        .unwrap_or(output);
    let g = Geometry { output, source };
    let mut o = Options::default();
    if let Some(v) = flags.remove("--tolerance") {
        o.tolerance_px = v.parse()?
    }
    match action.as_str() {
        "fit" => {
            if let Some(v) = flags.remove("--min-gain") {
                o.min_gain_px = v.parse()?
            }
            if let Some(v) = flags.remove("--max-order") {
                o.max_order = match v.as_str() {
                    "0" => Order::Registration,
                    "1" => Order::Cubic,
                    "2" => Order::Quintic,
                    _ => return Err(HELP.into()),
                }
            }
            let model_path = flags.remove("--save");
            let export = if let Some(name) = flags.remove("--output") {
                let f = flags
                    .remove("--focal")
                    .ok_or("missing --focal")?
                    .parse::<f64>()?;
                let crop = flags
                    .remove("--crop")
                    .ok_or("missing --crop")?
                    .parse::<f64>()?;
                Some((name, f, crop))
            } else {
                None
            };
            if !flags.is_empty() {
                return Err(HELP.into());
            }
            let f = fit(g, &read_pairs(&path)?, o)?;
            for item in &f.candidates {
                let e = item.validation;
                println!(
                    "blocked_cv {:?} median_px={:.6} p95_px={:.6} inliers={}/{} outer_n={} outer_median_px={:.6} outer_p95_px={:.6} outer_medians_tl_tr_bl_br_px={:.6?}",
                    item.order,
                    e.median_px,
                    e.p95_px,
                    e.inliers,
                    e.count,
                    item.periphery.count,
                    item.periphery.median_px,
                    item.periphery.p95_px,
                    item.sectors.map(|s| s.median_px)
                );
            }
            println!("selected={:?} full_refit", f.order);
            report(g, f.model, f.assessment)?;
            println!("applicability=applicable");
            if f.order == Order::Registration {
                println!("No radial correction selected within the tested orders and thresholds.");
            }
            let xml = export
                .map(|(path, focal, crop)| -> Result<_> {
                    Ok((path, xml::profile(g, &f, focal, crop)?))
                })
                .transpose()?;
            if let Some(name) = model_path {
                save(&name, &snapshot(g, f.model))?;
            }
            if let Some((name, text)) = xml {
                save(&name, &text)?;
                println!(
                    "Experimental XML stores radial shape only. Registration and framing remain separate."
                );
            }
        }
        "check" => {
            let name = flags.remove("--model").ok_or("missing --model")?;
            if !flags.is_empty() {
                return Err(HELP.into());
            }
            let m = frozen(g, &name)?;
            let a = evaluate(g, &read_pairs(&path)?, m, o.tolerance_px)?;
            println!("frozen (no refit)");
            report(g, m, a)?;
            a.validate(o.min_consensus)?;
            println!("applicability=applicable");
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
