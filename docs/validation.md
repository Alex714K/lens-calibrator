# Independent synthetic parameter validation

These historical results and reproduction commands describe version 0.1.1
at 6955120. Run them on that revision to reproduce the original screen.
See [study II](applicability.md) for the paired 0.1.2 regression.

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

## Final control after selection commit 8e79e4f

The baseline passed the nominal and structural gates on Windows. P95 and
maximum below are worst per-map values among accepted fits on 4225
noise-free oracle positions per fit. All 898 accepted nominal orders were
correct. No accepted nominal map exceeded either budget.

| Truth | Trials | Refused | Promoted | Worst P95 px | Worst point px | 95% upper failure rate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Registration | 300 | 0 | 0 | .038876 | .045510 | .994% |
| Cubic | 300 | 2 | 0 | .058055 | .120977 | 2.084% |
| Quintic | 300 | 0 | inapplicable | .083802 | .239435 | .994% |

Cubic seeds 2010109 and 2010139 returned Coverage and NoConsensus.
Both count as false refusals even if justified by that realisation.
All 300 structural negatives were refused. The six masks in protocol order
occurred 52, 47, 56, 45, 54 and 46 times. The pooled structural acceptance
bound and each applicable promotion bound are .994% (0/300). Single and
double label omissions reproduced the selection diagnostic.

For k events solve sum from i=0 to k of C(300,i) p^i (1−p)^(300−i) = .05
for p. For zero events p = 1−.05^(1/300). The bounds assume iid trials
within a series. Deterministic seed streams approximate this design.
No independence guarantee for a pseudorandom sequence, per-mask rate
claim or correction for multiple comparisons is implied.

| Descriptive series | Refused / 60 | Accepted over budget | Worst accepted P95 / max px |
| --- | ---: | ---: | --- |
| Borderline | 0 | 0 | .112399 / .269270 |
| Elevated noise and outliers | 14 | 0 | .114797 / .259033 |
| Local corruption | 60 | 0 | no accepted maps |
| Horizontal shear | 16 | 44 | .971733 / 1.290316 |

Two borderline fits selected a simpler order within budget. **All 44
accepted shear fits missed the target.** A good consensus cannot establish
axis alignment. Check geometry first and inspect an independent region
before using a map. Selection with T=.50 rejected more stress cases and
screened this particular shear, with no independent final test of that
alternative. This does not establish a general shear detector.

## Parameter decisions

The prior is the independent pre-trial proposal. The recommendation after
paired selection and final checks is to retain the existing values for
the specified domain. No inference about the origin of the old numbers
follows. See [mathematical scope](../MATH.md) for the other guards.

| Parameter | Shipped | Prior | Recommendation | Evidence and qualification |
| --- | --- | --- | --- | --- |
| Grid | 12×8 | 8×8 | Keep 12×8 | 64, 96 and 144 cells all passed nominal selection. The 64-cell grid had a smaller observed peak. No gate advantage. |
| Groups | 5 | 5 | Keep 5 | Five accommodates a reserved group, three votes and one dissent. Seven needs eight fits per order instead of six on a full partition, with no nominal benefit. |
| Label | (i+2j) mod 5 | same | Keep | All eight neighbours differ from the centre. Step 1 aliases a diagonal. |
| Minimum occupied | 4 | 5 | Keep 4 | Five would reject 5/5 exact single omissions. Four preserves three votes with one dissent. |
| Absolute gain A | .01 px | .05 px | Keep .01 | The larger floor missed the budget in 4/15 weak cases versus 1/15. No nominal over-promotion at .01. |
| Relative gain B | 8% | 10% | Keep 8% | No nominal distinction or difference in weak failure counts. Exact percentage weakly identified. |
| Tolerance T | 1 px | .50 px | Keep 1 | Both passed nominal selection. One stress refusal versus three, but worse shear screening at 1. |
| Consensus F | 70% | 90% | Keep 70% | Changing F alone caused 27/180 nominal refusals. The shipped rule rejected 60/60 final sector corruptions. |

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
