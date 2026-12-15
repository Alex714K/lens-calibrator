# Model applicability study II

## Selection record before opening control

[Protocol](applicability-plan.md) in bbd3fbb. The independent generator in
40c8cfc clarifies clipping, separates gain and translation and adds an inner
cluster alongside the original peripheral cluster. These refinements preceded
development trials. The two cluster rows have the same nominal target.
The generator and estimator use different grids. Only the former knows
the clean truth. Both builds get identical observations per case.

Development used 296 cases per build. Of 88 nominal cases both accepted
76, all within budget. Both refused 8/8 peripheral and 4/8 inner clusters,
missing the nominal targets. Both refused 16/16 support negatives. Both
accepted 64/64 weak departures within budget. The baseline accepted 59/64
moderate and 2/64 strong departures outside budget.

The first diagnostic used the first six terms per component described in
[MATH.md](../MATH.md). It removed 60 of those 61 misses. Moderate displaced
centre replica 3 still passed with truth P95 0.215179 and peak 0.987010 px.
This motivated adding the two fourth-degree terms per component from the
first variation of the quintic. The resulting diagnostic removed all 61,
with no other change in decisions. This case is now a development regression
test. To reproduce the first projection, omit all basis entries after the sixth
and solve only the leading six columns with the RHS in column six.

**Initial choice** at 8d3d852, superseded below before control. Use all eight terms per axis, zero start,
four tile-balanced Cauchy iterations, existing QR rank guard, at least 32
observations, 33 × 33 rectangular grid including corners, nearest-rank P95
at most 0.25 and peak at most 0.50 source pixels. Keep the earlier model
selection and consensus rules, including local refusals. No changes based
on the published study I control or the new reserved sample. Report all
missed targets even if shared with the baseline. The registered targets are
empirical rates within each row, without confidence guarantees.

### Final lock after independent review, still before control

A reviewer constructed a wrong frozen quintic on a 1000 × 1000 square.
A 0.9 px quintic contribution at unit radius passed the eight-term screen
by symmetry and satisfied point consensus. The new regression reproduced
that failure. Add the two odd radial columns per axis to cover the exact
difference of any two supported maps. Apply the same screen to fit and
frozen evaluation. The original competing-tail selection test now correctly
refuses the full-amplitude pattern (estimated P95 .468, peak .842 px).
It also checks the original order and both error ratios at quarter amplitude.

**Final configuration** uses ten columns per axis. Everything else in the
initial choice stays fixed. All 296 development decisions match the
eight-column version. No control cases were run before this amendment.
The additional example test is compiled only for tests, so the same runner
builds with the old library via cargo run.

## Reserved control after b9cddf9

One run per version on Windows with rustc 1.95.0, release mode. A fresh
archive of 6955120 received only the two example files, byte-compared
with the candidate before execution. The [commands](applicability-plan.md)
use CMD. Compare rows by family, level and replica. All 888 identifiers,
training counts and injected amplitudes matched. For all 421 shared
successes the order and reported grid errors matched to nine decimals.

| Series | Cases | 0.1.1 good / bad / refused | 0.1.2 good / bad / refused |
| --- | ---: | ---: | ---: |
| Nominal, including both clusters | 264 | 229 / 4 / 31 | 229 / 0 / 35 |
| Insufficient coverage | 48 | 0 / 0 / 48 | 0 / 0 / 48 |
| Weak departures | 192 | 192 / 0 / 0 | 192 / 0 / 0 |
| Moderate departures | 192 | 0 / 174 / 18 | 0 / 0 / 192 |
| Strong departures | 192 | 0 / 2 / 190 | 0 / 0 / 192 |

Good and bad mean accepted inside and outside the clean mapping budget.
The old acceptance error rate over all cases was 180/888 (20.27%),
or 180/601 (29.95%) conditional on acceptance. New rates were 0/888
and 0/421. There were 180 transitions from bad to ModelMismatch,
zero new unsafe acceptances, zero lost good maps and 287 unchanged
refusals. Of the latter, 222 failed consensus and 65 lacked coverage
(including 17 deformation cases). No additional Inconclusive variant
occurred. A separate two-diagonal test exercises that variant.

### Nominal recovery

Each row has 24 trials. Extrema are worst individual clean-map metrics
in source pixels among 0.1.2 acceptances. The version columns count refusals.

| Family | 0.1.1 | 0.1.2 | Worst P95 | Worst peak |
| --- | ---: | ---: | ---: | ---: |
| Registration | 0 | 0 | 0.0082 | 0.0092 |
| Cubic | 0 | 0 | 0.0089 | 0.0161 |
| Quintic | 0 | 0 | 0.0111 | 0.0340 |
| WeakRadial | 0 | 0 | 0.0558 | 0.1079 |
| Translation | 0 | 0 | 0.0118 | 0.0323 |
| Scale | 0 | 0 | 0.0112 | 0.0336 |
| UnequalSizes | 0 | 0 | 0.0124 | 0.0324 |
| UnevenDensity | 0 | 0 | 0.0099 | 0.0255 |
| HigherNoise | 0 | 0 | 0.0452 | 0.1568 |
| ClusteredOutliers | 24 | 24 | — | — |
| InnerClusteredOutliers | 7 | 11 | 0.0111 | 0.0312 |

**Missed target.** Counting every nominal refusal as false, the rates
were 31/264 (11.74%) and 35/264 (13.26%). Both cluster rows missed the
5% limit in both builds. Peripheral contamination overwhelmed local
agreement. On the inner cluster seven trials returned NoConsensus.
The four additional refusals (replicas 12, 14, 16 and 20) blocked
registration maps with P95 from .740 to 1.006 px. Total nominal failures
including accepted misses stayed at 35. All nine other rows passed,
216/216 accepted within budget. Both structural negatives passed.
Retain the conservative refusals. No adjustments were made on control.

### Departures from the centred model

Each row has 24 weak, 24 moderate and 24 strong trials. All weak maps
passed in both versions. Every moderate and strong trial was refused
in 0.1.2. The two count columns show the unsafe acceptances in 0.1.1
that the additional screen removed. Error columns summarize accepted
maps as worst P95 / worst peak in px, rounded separately.

| Family | Moderate | Strong | Weak, both builds | Unsafe, 0.1.1 |
| --- | ---: | ---: | ---: | ---: |
| HorizontalShear | 18 | 0 | 0.1184 / 0.1509 | 1.1059 / 3.8322 |
| VerticalShear | 23 | 0 | 0.1173 / 0.1420 | 0.9931 / 3.1205 |
| Rotation | 23 | 0 | 0.1077 / 0.1255 | 1.1106 / 3.3854 |
| AnisotropicScale | 24 | 0 | 0.1076 / 0.1404 | 0.7539 / 0.9532 |
| Perspective | 19 | 0 | 0.0627 / 0.1224 | 1.0059 / 3.9506 |
| Tangential | 20 | 0 | 0.0567 / 0.1134 | 1.0833 / 4.1109 |
| DisplacedCenter | 23 | 2 | 0.0644 / 0.1697 | 0.8829 / 4.0199 |
| Mixed | 24 | 0 | 0.0806 / 0.1392 | 0.9223 / 3.5793 |

Across the 384 moderate and strong trials, unsafe acceptance fell from
176/384 (45.83%) to zero. All predeclared departure targets passed.
A refusal supplies no oracle error for an unreturned map. This does
not prove that no valid approximation exists on a refused trial.

**Limits of the design.** The unequal-size row uses only 1230 × 820
output, an exception to the general size cycle. Six departure families
couple radial order and dimensions by replica modulo three. Signs are
paired across some factors, including displacement and order for the
shifted centre. Strengths reuse the same draws. The control changes
seeds, not the underlying generator. These are small, structured samples
with a gap between weak and moderate amplitudes. They do not locate the
detection boundary or establish distribution-free rates.

## Regression against study I

Running `cargo run --release --locked --example validation -- final`
on both builds reproduced 898/900 nominal successes, all in budget,
worst P95 .083802 and maximum .239435 px. Both refused 300/300
structural negatives and 60/60 local corruptions. The 44/60 unsafe
horizontal shear acceptances became 0/60. Borderline radial results
and all 15 label-mask outcomes stayed unchanged. Elevated noise and
outliers increased refusals from 14 to 19 of 60, losing five in-budget
maps. This known set was used only for regression after selection.

## Experimental release scope

The original nominal refusal limit of 5% remains unmet in the two cluster
rows. Version 0.1.2 is accepted for experimental release with that
limitation and the five additional in-budget refusals in the elevated-noise
regression. Further work on clustered outliers is deferred.

The diagnostic can miss spatial errors with little projection onto its
finite polynomial basis. The study provides no universal detection
guarantee for nonradial deformations. Accuracy on real lenses remains
unverified. The applicability of Craft clean-room §2.3 to camera-derived
JPEG measurements remains open. All trials here use synthetic data.

The acceptance policy and public API compatibility changes are documented
in the [README](../README.md#api-compatibility).

## Cost

Summed fit times on the 888 cases were 13.976 s and 13.853 s, respectively.
Run order, variable machine load and early exits make the difference a
poor measure of incremental work. A separate optimized probe on the first
development quintic (560 pairs) measured median 1.166 ms for the screen
and 21.065 ms for the complete new fit across seven rounds. That is about
5.5% of total time, or roughly 5.9% relative to the remaining steps.
The probe times each field batch of 32 calls on prepared samples and
divides by 32. These are local observations, without a performance gate.

To reproduce the probe, create a temporary directory under `target`.
Copy `src/estimate.rs`, `src/diagnostic.rs` and
`examples/applicability/cases.rs` there. Copy `src/lib.rs` to
`main.rs` there and append the snippet below. From that directory run
`rustc --edition 2024 -O -Funsafe-code main.rs -o bench.exe` and
`bench.exe`. Columns are round, full fit µs and diagnostic µs.
Unused generator cases can produce dead-code warnings in this probe.

```rust
extern crate self as lens_calibrator;
mod cases;
fn main() -> Result<(), Error> {
    use std::{hint::black_box, time::Instant};
    let c = cases::generate(0x7138cbfeedf05b19, cases::Family::Quintic, cases::Level::Nominal, 0);
    let g = c.geometry;
    let data = samples(g, &c.training)?;
    for run in 0..7 {
        let start = Instant::now();
        let m = fit(g, &c.training, Options::default())?.model;
        let total = start.elapsed().as_secs_f64();
        let start = Instant::now();
        for _ in 0..32 {
            black_box(diagnostic::measure(g, black_box(&data), m)?);
        }
        println!("{run} {} {}", total * 1e6, start.elapsed().as_secs_f64() * 1e6 / 32.0);
    }
    Ok(())
}
```
