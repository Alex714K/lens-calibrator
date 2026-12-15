# Lens Calibrator

Lens Calibrator estimates radial lens distortion from corresponding points in a reference image and a distorted source image. It is a standalone, unofficial Rust experiment with a library and command-line tool. The project explores the calibration problem discussed in [LightCraft issue #329](https://github.com/storytold/lightcraft/issues/329).

## Run the synthetic demo

Use stable Rust with edition 2024 support. Version 0.1.2 needs no extra crates, images or host application. Run from the package root.

```sh
cargo test
cargo run --example demo
```

![Reference grid, known barrel distortion and correction using the noisy fit](docs/demo/grid.svg)

Open the generated SVGs in `target/demo/`. Run `cargo run --example demo -- --check` to regenerate them and compare their bytes with the three illustrations in `docs/demo/`. To refresh the illustrations after an intentional change, copy the three SVGs from `target/demo/` and run the check again.

| File | What it shows |
| --- | --- |
| `grid.svg` | The reference grid, the forward-distorted grid, and the grid corrected by inverting the fitted model. All panels use the same pixel scale. |
| `residuals.svg` | The same frozen fit on clean controls and on controls with added horizontal shear, with separate vector scales and systematic error estimates. |
| `coefficients.svg` | Known and fitted coefficients for registration-only, barrel, pincushion, two-coefficient, and noisy examples. |

An independent forward generator makes the correspondences with known coefficients. The demo fits one point grid and evaluates on a staggered, noise-free grid. In the noisy scenario, the training CSV has 14 artificial outliers among 320 pairs. The console reports the selected order, true and fitted parameters, and held-out error in source pixels. The centre-only scenario exercises rejection for insufficient coverage. These synthetic results characterize the example inputs.

### Interpreting the noisy example

At 960 × 640 the generator uses a cubic coefficient of −0.32 and a quintic coefficient of 0.22. The following are rounded results from one run of version 0.1.1. Each row predicts the **same 320 noisy matches** with their spatial blocks held out.

| Candidate | Median (px) | P95 (px) | Outer P95 (px) |
| --- | ---: | ---: | ---: |
| Registration | 8.185 | 11.859 | 13.258 |
| Cubic | 1.886 | 6.578 | 14.124 |
| Quintic | 0.198 | 0.336 | 0.654 |

The cubic improves the median but has a larger outer P95 than registration. The quintic improves both. Its final fit estimates −0.320114 and 0.220058. On 285 **separate clean points**, the median is 0.0251 px and P95 is 0.0303 px. Only 16 of those points are in the outer region. This last check measures recovery of the known mapping without measurement noise in the control points.

Both panels below have 285/285 matches within 1 px. With the same frozen map, the estimated systematic P95 rises from 0.0343 px to 0.6908 px under shear. The second check fails.

![Residual vectors on 285 independent controls before and after adding shear](docs/demo/residuals.svg)

![Known and recovered scale, radial coefficients and translations for five scenarios](docs/demo/coefficients.svg)

### Extended synthetic check

Run `cargo run --release --locked --example sweep`. The example checks 108 fits across three orders, three frame sizes (800×600, 1080×1920 and 3840×2160) and seeds 0 through 11. Each fit uses 432 noisy matches and 391 disjoint clean controls. The command fails on a wrong order, failed fit or rejected control. It reports the worst per-run median, P95 and outer P95 in source pixels for each order.

The Rust run recovered all 108 orders. It repeats the design of an earlier Python CLI check using a different deterministic noise stream and the library API. The two runs have different residuals. This exercise covers three fixed signals, uniform noise and periodic mismatches. It measures recovery within the assumed model family. Weak signals, correlated errors and missing coverage have separate tests in `cargo test`.

The 0.1.1 [parameter study](docs/validation.md) compares 16 settings and reports a reserved synthetic control. Of 900 nominal trials, 898 passed with the correct order and two were refused. Under horizontal shear, all 44 accepted maps out of 60 trials exceeded the accuracy budget. Verify the aligned-axis assumption independently.

## What changed in 0.1.2

The additional [applicability screen](MATH.md#applicability-of-the-selected-or-frozen-map-012) estimates a smooth vector field from residuals of the selected or frozen map. It checks the field against a synthetic budget of 0.25 px at P95 and 0.50 px at the peak. The finite polynomial basis can miss even substantial departures outside its span. Detection of arbitrary nonradial deformations is unverified. A passing result also leaves accuracy between observations unverified.

On [888 new paired synthetic trials](docs/applicability.md), 0.1.2 retained all 421 in-budget acceptances and refused all 180 over-budget acceptances from 0.1.1. All 192 weak departures passed. **Both versions missed the original nominal refusal target of at most 5% with clustered outliers.** Including those rows, 0.1.2 refused 35/264 nominal trials (13.26%). The earlier 900 nominal cases still had two refusals. The elevated-noise regression refused five previously accepted maps that were within budget.

## Command line

Use the two CSVs generated by the demo to fit and check a frozen model.

```sh
cargo run -- fit target/demo/training.csv 960x640 --save target/demo/fitted.model --output target/demo/profile.xml --focal 40 --crop 1.5
cargo run -- check target/demo/control.csv 960x640 --model target/demo/fitted.model
```

The `fit` command compares model orders by holding out complete spatial tiles. It returns the selected order's full training fit and reports residuals and outer-sector coverage. `check` applies a saved model to independent point pairs without refitting. The CLI requires new paths for model and XML outputs. They are written separately, so a snapshot can remain if a subsequent XML write fails.

To see the deliberate failure, run `cargo run -- check target/demo/shear.csv 960x640 --model target/demo/fitted.model`. Both commands exit unsuccessfully on a failed screen. A failed fit writes neither snapshot nor XML. The diagnostic limits are independent of `--tolerance`. No override bypasses the screen.

The CSV header starts with `x_out,y_out,x_src,y_src`. Coordinates are zero-based pixel centres, with `(0,0)` at top left and fractional coordinates allowed. The positional `WxH` describes the reference image. Add `--source-size WxH` if the source has other dimensions. A frozen model can be evaluated at different image sizes when each aspect ratio is preserved. `--tolerance PX` sets the inlier threshold in source pixels. Use `--max-order 0|1|2` to limit candidate models and `--min-gain PX` to set the minimum improvement in source pixels for choosing a higher order.

With `fit`, `--output XML --focal MM --crop FACTOR` requests an experimental Lensfun `poly5` XML export of the radial shape. The saved model also carries the registration transform. Run `cargo run -- --help` for the command summary.

## Models and API

| Order | Parameters |
| --- | --- |
| `0` / `Registration` | Translation and uniform scale |
| `1` / `Cubic` | Registration plus the term proportional to radius cubed |
| `2` / `Quintic` | Cubic plus the term proportional to radius to the fifth power |

Pass `Geometry`, a slice of `Pair` values, and `Options` to `lens_calibrator::fit`. The result includes the selected `Order`, the `Model`, cross-validation results, and diagnostics on the training data. `Model::map` projects an output pixel into the source. `evaluate` measures a frozen model using independently supplied pairs. `Assessment::validate` checks coverage, consensus and the residual field. See the [example source](examples/demo/main.rs) for a complete call sequence.

```rust
use lens_calibrator::{Error, Geometry, Model, Options, Pair, evaluate, fit};

fn calibrate(g: Geometry, train: &[Pair], control: &[Pair]) -> Result<Model, Error> {
    let options = Options::default();
    let model = fit(g, train, options)?.model;
    let check = evaluate(g, control, model, options.tolerance_px)?;
    check.validate(options.min_consensus)?;
    Ok(model)
}
```

### API compatibility

The signatures of `fit`, `evaluate` and `validate`, the radial model, options and snapshot format are unchanged. The acceptance policy is stricter.

- A successful fit or validation passes the screen on these data. Inspect `Assessment::field` for the estimated P95 and peak. Calling `evaluate` alone returns measurements even on small holdouts. Call `validate` to make a decision.
- `Error::ModelMismatch(ResidualField)` reports the estimated systematic error that exceeded at least one limit. The CLI prints both estimates and limits.
- `Error::Inconclusive` means insufficient pairs or a singular diagnostic design after the support checks. The existing errors for missing coverage, insufficient matches, rank loss and failed consensus retain their own reasons. None establishes the cause of the failure.
- Downstream exhaustive matches and `Assessment` literals need updating. The floating-point payload retains `PartialEq` on `Error` and removes `Eq`. The CLI adds field statistics and an applicability line on success.

The [library](src/lib.rs) defines the pixel geometry, radial mapping, and assessment. The [estimator](src/estimate.rs) handles robust fitting and spatial model selection. The [CLI](src/main.rs) handles input, model snapshots, reports, and [XML export](src/xml.rs). [MATH.md](MATH.md) describes the normalization, fit, and validation rules.

## Scope and status

The experiment starts from matched coordinates and assumes a centred radial model with a global translation and uniform scale. Establish correspondences before fitting, and use independent matches with spatial coverage up to the image edges when assessing a result. The current model excludes tangential distortion, perspective, and fisheye projection. Accuracy across real lenses, focal lengths and crop modes remains unverified. XML export is experimental and should be checked independently before use in a host application.

The applicability of Craft clean-room §2.3 to camera-derived JPEG measurements remains open. This version uses synthetic inputs only.

## License

Copyright © 2026 Alex714K. Original Lens Calibrator materials that Alex714K has the necessary rights to distribute are available under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

Third-party materials remain subject to their own terms. See [ATTRIBUTION.md](ATTRIBUTION.md) for the scope and provenance of the original assets.
