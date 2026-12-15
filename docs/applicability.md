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
test. To reproduce the first projection, zero the final two basis entries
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
