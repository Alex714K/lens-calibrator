use super::{CENTER, DemoResult, GEOMETRY, HEIGHT, Outcome, Truth, WIDTH};
use lens_calibrator::{Assessment, Model, Pair};
use std::fmt::Write as _;

const INK: &str = "#172942";
const MUTED: &str = "#4d627d";
const BLUE: &str = "#2459c4";
const ORANGE: &str = "#aa460f";
const TEAL: &str = "#087d71";

fn document(width: u32, height: u32, title: &str, subtitle: &str) -> DemoResult<String> {
    let mut svg = String::new();
    write!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-labelledby="title description">
<title id="title">{title}</title><desc id="description">{subtitle}</desc>
<rect width="100%" height="100%" fill="#f1f5fa"/>
<g font-family="system-ui, Segoe UI, sans-serif" fill="{INK}">
<text x="36" y="50" font-size="29" font-weight="700">{title}</text>
<text x="37" y="77" font-size="14" fill="{MUTED}">{subtitle}</text>
"##
    )?;
    Ok(svg)
}

fn close(mut svg: String) -> String {
    svg.push_str("</g>\n</svg>\n");
    svg
}

fn inverse(model: Model, centre: [f64; 2], source: [f64; 2]) -> DemoResult<[f64; 2]> {
    let dx = source[0] - centre[0];
    let dy = source[1] - centre[1];
    let distance = dx.hypot(dy);
    if distance == 0.0 {
        return Ok(CENTER);
    }
    let frame_radius = GEOMETRY.source.radius();
    let target = distance / frame_radius;
    let forward_radius =
        |r: f64| r * (model.scale + model.cubic * r * r + model.quintic * r.powi(4));
    if target > forward_radius(1.0) {
        return Err("distorted point lies outside the fitted unit disk".into());
    }
    // A monotone radial mapping has exactly one solution on this bracket.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..48 {
        let mid = (low + high) / 2.0;
        if forward_radius(mid) < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    let gain = ((low + high) / 2.0) / target;
    Ok([CENTER[0] + gain * dx, CENTER[1] + gain * dy])
}

fn grid_paths(
    svg: &mut String,
    colour: &str,
    mut project: impl FnMut([f64; 2]) -> DemoResult<[f64; 2]>,
) -> DemoResult<()> {
    for horizontal in [true, false] {
        for line in 0..=8 {
            let fraction = 0.09 + 0.82 * f64::from(line) / 8.0;
            write!(svg, "<path d=\"")?;
            for step in 0..=64 {
                let progress = 0.09 + 0.82 * f64::from(step) / 64.0;
                let point = if horizontal {
                    [WIDTH * progress, HEIGHT * fraction]
                } else {
                    [WIDTH * fraction, HEIGHT * progress]
                };
                let [x, y] = project(point)?;
                let command = if step == 0 { 'M' } else { 'L' };
                write!(svg, "{command}{:.3},{:.3}", x * 0.29, y * 0.29)?;
            }
            writeln!(
                svg,
                "\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.35\"/>"
            )?;
        }
    }
    Ok(())
}

pub(super) fn grids(truth: Truth, model: Model) -> DemoResult<String> {
    let fitted_centre = model.map(GEOMETRY, CENTER)?;
    let mut svg = document(
        1000,
        380,
        "Recovering a straight grid",
        "A synthetic two-coefficient lens. The fit uses correspondences with noise and outliers.",
    )?;
    for (i, (label, detail, colour)) in [
        ("Undistorted", "Reference output coordinates", BLUE),
        ("Distorted", "Forward projection by the known lens", ORANGE),
        ("Corrected", "Inverse projection by the fitted lens", TEAL),
    ]
    .into_iter()
    .enumerate()
    {
        let left = 36 + i * 314;
        writeln!(
            svg,
            r##"<g transform="translate({left},105)">
<rect width="300" height="227" rx="12" fill="#fff" stroke="#d6e0ee"/>
<text x="13" y="24" font-size="16" fill="{colour}" font-weight="700">{label}</text>
<text x="13" y="43" font-size="12" fill="{MUTED}">{detail}</text>
<g transform="translate(11,34)">"##
        )?;
        match i {
            0 => grid_paths(&mut svg, colour, Ok)?,
            1 => grid_paths(&mut svg, colour, |point| Ok(truth.distort(point)))?,
            _ => grid_paths(&mut svg, colour, |point| {
                inverse(model, fitted_centre, truth.distort(point))
            })?,
        }
        svg.push_str("</g></g>\n");
    }
    writeln!(
        svg,
        r#"<text x="36" y="356" font-size="13" fill="{MUTED}">All three panels share pixel scale and origin. Correction solves for the output position of each distorted vertex.</text>"#
    )?;
    Ok(close(svg))
}

pub(super) fn residuals(
    pairs: &[Pair],
    model: Model,
    assessment: Assessment,
) -> DemoResult<String> {
    const UNITS_PER_PIXEL: f64 = 780.0;
    const MAX_LENGTH: f64 = 22.0;
    let legend_length = UNITS_PER_PIXEL * 0.01;
    let mut svg = document(
        920,
        505,
        "Residuals on held-out points",
        "The frozen model came from noisy matches. These clean control coordinates were excluded from fitting.",
    )?;
    let mut content = String::new();
    for pair in pairs {
        let [x, y] = pair.output;
        let prediction = model.map(GEOMETRY, pair.output)?;
        let dx = prediction[0] - pair.source[0];
        let dy = prediction[1] - pair.source[1];
        let magnitude = dx.hypot(dy);
        let scale = UNITS_PER_PIXEL.min(MAX_LENGTH / magnitude);
        let cx = 37.0 + x * 0.51;
        let cy = 107.0 + y * 0.51;
        let vx = cx + dx * scale;
        let vy = cy + dy * scale;
        let r = (x - CENTER[0]).hypot(y - CENTER[1]) / GEOMETRY.output.radius();
        let colour = if r >= 0.75 { ORANGE } else { BLUE };
        writeln!(
            content,
            r#"<path d="M{cx:.3},{cy:.3}L{vx:.3},{vy:.3}" stroke="{colour}" stroke-opacity=".68" stroke-width="1.3"/><circle cx="{cx:.3}" cy="{cy:.3}" r="1.5" fill="{colour}"/>"#
        )?;
    }
    let edge = assessment.periphery.ok_or("no outer control points")?;
    let all = assessment.errors;
    writeln!(
        svg,
        r##"<rect x="36" y="106" width="491" height="328" rx="6" fill="#fff" stroke="#d6e0ee"/>
{content}
<rect x="554" y="106" width="330" height="328" rx="12" fill="#fff" stroke="#d6e0ee"/>
<g transform="translate(576,137)">
<text font-size="16" font-weight="700">Source-pixel error</text>
<text y="36" font-size="13" fill="{MUTED}">All control points · n = {}</text>
<text y="59" font-size="15" font-weight="600">Median {:.4} px · P95 {:.4} px</text>
<path d="M0 79H285" stroke="#d6e0ee"/>
<text y="106" font-size="13" fill="{ORANGE}">Outer points · n = {} · radius ≥ 0.75</text>
<text y="129" font-size="15" font-weight="600">Median {:.4} px · P95 {:.4} px</text>
<path d="M0 149H285" stroke="#d6e0ee"/>
<circle cx="4" cy="177" r="3" fill="{BLUE}"/><text x="15" y="181" font-size="13">Inner control point</text>
<circle cx="4" cy="203" r="3" fill="{ORANGE}"/><text x="15" y="207" font-size="13">Outer control point</text>
<path d="M1 232h{legend_length}" stroke="{INK}" stroke-width="1.5"/><text x="15" y="236" font-size="13">0.01 px residual at display scale</text>
<text y="263" font-size="12" fill="{MUTED}">Vector lengths capped at {MAX_LENGTH} SVG units.</text>
</g>
<text x="36" y="463" font-size="13" fill="{MUTED}">Vectors show prediction minus truth in the source image. Dots are anchored at the output coordinates.</text>"##,
        all.count, all.median_px, all.p95_px, edge.count, edge.median_px, edge.p95_px,
    )?;
    Ok(close(svg))
}

pub(super) fn coefficients(outcomes: &[Outcome<'_>]) -> DemoResult<String> {
    let mut svg = document(
        1100,
        647,
        "Known and fitted coefficients",
        "Each pair of values reads truth above and fit below. Translation is in source pixels.",
    )?;
    writeln!(
        svg,
        r##"<rect x="36" y="108" width="1028" height="465" rx="12" fill="#fff" stroke="#d6e0ee"/>
<text x="54" y="142" font-size="13" font-weight="700">Scenario / selected order</text>
<text x="989" y="142" font-size="13" text-anchor="middle" font-weight="700">Inliers</text>
<path d="M36 158H1064" stroke="#d6e0ee"/>"##
    )?;
    for (column, label) in ["Scale", "Cubic", "Quintic", "Shift X (px)", "Shift Y (px)"]
        .into_iter()
        .enumerate()
    {
        let x = 298 + column * 134;
        writeln!(
            svg,
            r#"<text x="{x}" y="142" font-size="13" font-weight="700" text-anchor="middle">{label}</text>"#
        )?;
    }
    for (i, outcome) in outcomes.iter().enumerate() {
        let top = 158 + i * 81;
        let label = outcome.case.label;
        let order = outcome.order;
        let errors = outcome.training.errors;
        if i % 2 == 0 {
            writeln!(
                svg,
                r##"<rect x="37" y="{top}" width="1026" height="81" fill="#f8faff"/>"##
            )?;
        }
        writeln!(
            svg,
            r#"<g transform="translate(0,{top})">
<text x="54" y="33" font-size="15" font-weight="650">{label}</text>
<text x="54" y="55" font-size="13" fill="{MUTED}">{order:?}</text>
<text x="989" y="45" font-size="14" text-anchor="middle">{}/{}</text>"#,
            errors.inliers, errors.count,
        )?;
        let known = outcome.case.truth;
        let fitted = outcome.model;
        let radius = GEOMETRY.source.radius();
        let expected = [
            known.scale,
            known.cubic,
            known.quintic,
            known.shift_px[0],
            known.shift_px[1],
        ];
        let actual = [
            fitted.scale,
            fitted.cubic,
            fitted.quintic,
            fitted.shift[0] * radius,
            fitted.shift[1] * radius,
        ];
        for (column, (truth, fit)) in expected.into_iter().zip(actual).enumerate() {
            let x = 298 + column * 134;
            writeln!(
                svg,
                r#"<g text-anchor="middle" font-family="Consolas, Menlo, monospace" font-size="14"><text x="{x}" y="31" fill="{MUTED}">{truth:.6}</text><text x="{x}" y="56" fill="{TEAL}" font-weight="700">{fit:.6}</text></g>"#
            )?;
        }
        svg.push_str("</g>\n");
    }
    writeln!(
        svg,
        r#"<text x="36" y="609" font-size="15" font-weight="650" fill="{ORANGE}">Centre-only matches rejected</text>
<text x="36" y="630" font-size="13" fill="{MUTED}">The extra sample lacks outer coverage, so the demo emits no fitted model for it.</text>"#
    )?;
    Ok(close(svg))
}
