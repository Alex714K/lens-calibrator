# Attribution and provenance

The Lens Calibrator project authored the demonstration and integration test fixtures for version 0.1.1. The project owner has yet to select a license for the code and generated assets. Publication and redistribution are pending that decision.

## Synthetic demonstration

The original demonstration source and visual layouts are in `examples/demo/`. `cargo run --example demo` generates the following assets locally under `target/demo/`.

| Output | Inputs and generation |
| --- | --- |
| `grid.svg` | A straight grid, the grid mapped by the example's known two-coefficient polynomial, and that distorted grid mapped back by numerically inverting the fitted model. |
| `residuals.svg` | Vectors and statistics computed from the frozen fit and a separate, noise-free grid of control points. |
| `coefficients.svg` | Known settings declared in the example and fitted values from the synthetic correspondences. |
| `training.csv` | Coordinates sampled from the known two-coefficient polynomial, with seeded coordinate noise and periodic artificial outliers. |
| `control.csv` | Noise-free coordinates from a staggered grid evaluated by the independently implemented forward generator. |
| `center-only.csv` | Noise-free coordinates restricted to the centre, constructed to exercise the coverage rejection. |

The demo uses original source-generated inputs and draws its SVGs with SVG primitives and system font fallbacks. It includes no photos, measured camera data, vendor profiles, imported illustrations or bundled fonts. The generated outputs are reproducible from the example and are excluded from version control.

## Integration test fixtures

`cargo test` generates the integration fixtures from test source. Their inputs are synthetic coordinates and programmatically chosen model parameters.

| Source | Inputs and generation |
| --- | --- |
| [`tests/it/main.rs`](tests/it/main.rs) | `pair` evaluates the radial mapping in pixel space with known parameters. `split` partitions a 32 by 24 grid, withholding a strip and corner block. Additional cases construct invalid or degenerate inputs and perturb coordinates with a seeded generator. |
| [`tests/it/selection.rs`](tests/it/selection.rs) | Reuses the test forward generator and adds seeded coordinate noise, a dense biased patch, and deliberate changes to outer sectors to exercise order selection and coverage. |
| [`tests/it/cli.rs`](tests/it/cli.rs) | Serializes generated correspondences as CSV and constructs malformed inputs in code. Synthetic calibration, snapshot, and XML cases use explicit synthetic dimensions and coefficients. |
