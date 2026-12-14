# Independent synthetic parameter validation

## Selection decision before final trials

[Protocol](validation-plan.md) frozen in 16ebc25. [Generator](../examples/validation/cases.rs)
and [runner](../examples/validation/main.rs) frozen in 97446a0. Keep **base**
for the single final run. All 16 candidates had zero nominal promotions,
zero accepted nominal accuracy misses and zero acceptances of 60 structural
negatives. In fact every accepted nominal order was correct. The baseline
had no nominal failures. Several alternatives tied it, so the declared
compatibility rule applies. These comparisons establish no unique optimum.

Selection counts below are refusals out of 180 nominal, then descriptive
counts out of 15 each. Weak shows refusals / accepted accuracy misses.
Stress shows refusals. Shear shows accepted accuracy misses. Every setting
refused all 15 local-corruption cases. Peak is the largest clean point
error in pixels among accepted nominal maps, rounded to three places.

| Setting | Nominal | Peak | Weak | Stress | Shear |
| --- | ---: | ---: | ---: | ---: | ---: |
| base | 0 | .192 | 0 / 1 | 1 | 13 |
| prior | 27 | .151 | 6 / 0 | 15 | 0 |
| strict | 65 | .151 | 11 / 0 | 15 | 0 |
| loose | 3 | .151 | 0 / 1 | 11 | 0 |
| small (8×8) | 0 | .151 | 0 / 1 | 1 | 12 |
| large (12×12) | 0 | .167 | 0 / 2 | 1 | 14 |
| four | 0 | .192 | 0 / 1 | 1 | 13 |
| seven | 0 | .192 | 0 / 1 | 1 | 13 |
| diagonal (step 1) | 0 | .192 | 0 / 2 | 1 | 13 |
| min3 | 0 | .192 | 0 / 1 | 1 | 13 |
| min5 | 0 | .192 | 0 / 1 | 1 | 13 |
| A only | 0 | .192 | 0 / 4 | 1 | 13 |
| B only | 0 | .192 | 0 / 1 | 1 | 13 |
| T only | 0 | .192 | 0 / 1 | 3 | 0 |
| F only | 27 | .192 | 4 / 0 | 14 | 5 |
| joint (prior thresholds) | 27 | .192 | 6 / 1 | 15 | 0 |

On the dense exact mask probe base accepted all five single-label
omissions and rejected all ten double omissions. With minimum five it
rejected all single omissions. Minimum three accepted even the ten double
omissions accurately, but leaves no dissent for three supporting votes.
This is a robustness preference, not evidence of rank loss with three folds.
Votes refer to distinct validation groups whose training sets overlap.

## Reproduction

Run from the package root with the standard Rust toolchain in release mode.

```text
cargo run --release --locked --offline --example validation -- select
cargo run --release --locked --offline --example validation -- final
```

The second command runs only the locked winner, which is also the baseline.
Selection builds temporary partition variants with rustc under
`target/validation/`. Each phase writes a CSV per setting there. Repeating
a command replaces that phase's generated logs. Standard output gives
setting, series, trials, refusals, promotions, demotions, accepted accuracy
misses, worst accepted P95 and maximum. Zero extrema with no acceptances
are placeholders. Series 0–7 follow the plan, 8–9 remove one or two labels
on the same deterministic 72×72 probe in both phases. The probe is a
repeatable diagnostic excluded from frequency estimates. For shear, order
counts compare with the radial component only. The runner reports results
for inspection and does not enforce statistical gates through its exit code.
