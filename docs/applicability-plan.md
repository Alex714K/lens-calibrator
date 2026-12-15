# Synthetic applicability validation

Protocol frozen before method selection. Compare each candidate to commit
`6955120` using identical generated inputs and the default fit configuration.
The generator is original analytic geometry and deterministic pseudorandom
sampling. It uses no captured images, previous fixtures, or fitted coefficients.

## Samples and scoring

- Development uses seed `0x7138cbfeedf05b19` and 8 replicas per row. The sealed
  control uses seed `0x90aef431672cc384` and 24 replicas per row. Run control only
  after choosing and freezing the candidate on development. Do not use control
  failures to choose a different candidate.
- Use 28 × 20 full-field training strata with independent uniform jitter
  within each stratum. Cycle output sizes 1230 × 820, 1020 × 1470,
  and 1730 × 1030. The unequal-size row uses a 1490 × 1170 source and
  otherwise the source size equals the output size. Uniform per-axis
  observation noise is ±0.06 px, except for the higher-noise row at ±0.24 px.
  Uneven density adds 500 points within ±15% of the half-dimensions around
  center. Clustered outliers add 36 points in one peripheral region covering
  15% of each half-dimension per axis, with a common (±3.8, ∓2.6) px bias.
  The peripheral cluster spans 0.68–0.83 of each half-dimension and may
  overwhelm the existing consensus check in that sector. A separate inner
  cluster spans 0.48–0.63 and uses the same bias and count.
  Center-only support keeps the central 28% of each half-dimension. The
  missing-sector row omits the top-right output quadrant. Exclude generated
  observations outside the source pixel-center rectangle from training.
  The full truth grid includes analytic mappings outside that rectangle.
- Cubic uses a signed dimensionless coefficient with magnitude in
  [0.013, 0.034], quintic adds an opposite-signed coefficient with magnitude
  in [0.009, 0.015]. Weak cubic replaces the cubic coefficient with a signed
  corner displacement of 0.09 to 0.20 px. Registration-only rows use a zero
  radial signal. Registration, cubic, quintic and weak radial use zero
  translation and a gain of 0.95. Translation adds independently signed
  3–12 px offsets to quintic with gain 0.95. Isotropic scale varies the gain
  in [0.91, 0.97] with quintic and zero translation. Other rows use both the
  variable translation and gain.
- Each departure family alternates plain registration, cubic and quintic by
  replica. Displaced center requires nonzero radial distortion and alternates
  cubic and quintic. The mixed family combines both shears, anisotropic
  scale, and perspective with quintic on all replicas. Alternate direction
  with replica parity. Use a separate clean, closed 49 × 37 grid including
  all four edges and corners to score the analytic truth and returned mapping.
- Score the Euclidean error in source pixels. A fit is within budget when the
  nearest-rank P95 is at most 0.25 px and the maximum is at most 0.50 px.
  Treat a non-finite prediction as over budget. Keep outcome, P95, maximum,
  and fit time for each case. Count model mismatch, inconclusive, and other
  errors separately. Report total fit time and aggregate by row.
- The out-of-family amplitudes are defined by the maximum noise-free difference
  from the same underlying radial mapping on the truth grid. Use 0.12 px
  (weak), 0.85 px (moderate), and 2.4 px (strong). Recalculate the peak
  from both sets of source pixel coordinates and require agreement with the
  requested amplitude to within 0.00001 px. This amplitude measures the
  injected deformation before refitting. A radial fit can absorb part of
  it. Classify each accepted fit using its measured truth error.

## Predetermined targets

| Rows | Target for each row |
| --- | --- |
| Registration, cubic, quintic, weak radial, translation, isotropic scale, unequal sizes, uneven density, higher noise, peripheral clustered outliers, inner clustered outliers | At most 5% rejected and zero accepted over budget |
| Center-only support, missing edge sector | 100% rejected, including existing coverage errors |
| Horizontal shear, vertical shear, rotation, anisotropic scale, perspective, tangential distortion, displaced center, mixed affine and radial | Weak level at least 90% accepted within budget and zero accepted over budget |
| Same out-of-family rows, moderate and strong levels | At most 5% accepted over budget per level and zero regressions from a baseline within-budget acceptance to a candidate over-budget acceptance |

For moderate and strong departures, the percentage denominator includes all
cases. A within-budget acceptance, model mismatch, and inconclusive each
satisfy the safety criterion for an out-of-family input. Report each separately.
Pair on the full case identifier. Count baseline over-budget accepts prevented,
new over-budget accepts, and within-budget baseline accepts lost to rejection.
A gate missed on development or sealed control stays visible in the report.
Report timings for comparison without imposing a machine-dependent limit.

## Running the comparison

From the package directory in CMD, run the current source as follows.

```cmd
set CARGO_INCREMENTAL=0
cargo run --release --locked --offline --quiet --example applicability -- development > target\applicability-candidate-development.csv 2> target\applicability-candidate-development-summary.txt
```

Run the same example files against a source archive of the baseline. These
commands start in the directory containing the standalone Git repository.

```cmd
mkdir lens-calibrator\target\applicability-baseline
git -C lens-calibrator archive --format=tar --output=target/applicability-baseline/source.tar 6955120
tar -xf lens-calibrator\target\applicability-baseline\source.tar -C lens-calibrator\target\applicability-baseline
mkdir lens-calibrator\target\applicability-baseline\examples\applicability
copy lens-calibrator\examples\applicability\*.rs lens-calibrator\target\applicability-baseline\examples\applicability\
cd lens-calibrator\target\applicability-baseline
set CARGO_INCREMENTAL=0
cargo run --release --locked --offline --quiet --example applicability -- development > ..\applicability-baseline-development.csv 2> ..\applicability-baseline-development-summary.txt
```

For the sealed run, replace `development` in the argument and output names
with `control`. Join the two CSV files by `family`, `level`, and `replica`.
Compare `status` for each pair, including all fitted results and errors.
The per-row stderr summary grades the unpaired targets. Compare paired
transitions separately. The runner reports fit time in microseconds, with
model evaluation and synthetic fixture generation outside the measured interval.
