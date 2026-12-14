//! Lensfun 0.3.99.0, lens record and LF_DIST_MODEL_POLY5.
//! https://lensfun.github.io/manual/latest/el_lens.html
//! https://lensfun.github.io/manual/latest/group__Lens.html
use super::{Geometry, Model, Order, Result, same_aspect};
use lens_calibrator::Fit;

pub(super) fn profile(g: Geometry, f: &Fit, focal: f64, crop: f64) -> Result<String> {
    if f.order == Order::Registration {
        return Err("no measurable radial model to export".into());
    }
    if !same_aspect(g.source, g.output) {
        return Err("XML needs matching input and output aspects".into());
    }
    let w = g.source.width.max(g.source.height);
    let h = g.source.width.min(g.source.height);
    let supported = (0.05..=20.0).contains(&crop)
        && focal > 0.0
        && focal < 1e6
        && f64::from(w) / f64::from(h) <= 10.0;
    if !supported {
        return Err("unsupported crop, focal length or aspect".into());
    }

    // Ideal displacement = scale * output displacement. Lensfun uses half
    // the short side as its unit. Remove registration before changing units.
    let m = f.model;
    let b = m.cubic / m.scale.powi(3);
    let c = m.quintic / m.scale.powi(5);
    // The ideal full frame may extend beyond the fitted range when scale < 1.
    Model {
        scale: 1.0,
        shift: [0.0; 2],
        cubic: b,
        quintic: c,
    }
    .min_derivative()?;
    let ratio = 2.0 * g.source.radius() / f64::from(h);
    let k1 = b / ratio.powi(2);
    let k2 = c / ratio.powi(4);
    Ok(format!(
        r#"<lensdatabase version="1">
  <mount><name>Local Test Mount</name></mount>
  <camera><maker>Local</maker><model>Test Body</model><mount>Local Test Mount</mount><cropfactor>{crop}</cropfactor></camera>
  <lens>
    <maker>Local</maker><model>Experimental {focal}mm</model><mount>Local Test Mount</mount>
    <cropfactor>{crop}</cropfactor><aspect-ratio>{w}:{h}</aspect-ratio>
    <calibration><distortion model="poly5" focal="{focal}" k1="{k1}" k2="{k2}"/></calibration>
  </lens>
</lensdatabase>
"#
    ))
}
