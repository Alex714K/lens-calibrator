# Parameter study I · frozen before fitting

Base 076aada, standalone 0.1.1. The independent math adviser received the
model, input domain and roles of the eight controls in isolation, without
values, prior results, files or tools. Its prior was 8×8, K=5, step 2,
minimum 5, (A,B,T,F)=(.05,.10,.50,.90). The study designer knows the
baseline. The blind component is the prior. Final seeds are public but
reserved until selection. No external data.

## Decision contract

Use the existing [estimator](../MATH.md) throughout. In particular T tests
observations against full and excluded predictions separately and bounds
full-to-fold map drift. No added pairwise drift or training coverage gate.
A and B apply to gains and vetoes. Compare on a clean independent 65×65
uniform grid including boundaries, using source-pixel Euclidean distances.
Budget a quarter pixel at P95 (nearest rank) and half a pixel at the worst
grid point. This is an engineering target for subpixel sampling, with
twice the typical tail allowance at corners. A grid cannot bound the continuum.

Per true order require ≤5% refusals on nominal cases and ≤5% failures
(refusal or either accuracy miss). Also require ≤1% promotions above truth
separately on registration and cubic, and ≤1% acceptances on structural
negatives. Every trial is in the denominator, including refusals.
Require one-sided 95% exact binomial upper limits within these targets on
final cases. With 300 draws this allows zero events for 1%, at most eight
for 5% (invert the lower binomial tail). Marginal statements under independent
draws from the stated mixture, no simultaneous or real-world guarantee.

## Generator contract

- Pseudorandom independent trials indexed from zero. Seed = phase base +
  10000 × series + index. Bases 1000000 selection and 2000000 final.
  Same draws across settings. Series 0–2 nominal by order, 3 negatives,
  4 borderline, 5 stress, 6 local corruption, 7 outside family.
- Selection uses 3:2 and 4:3 frames, final uses 16:9 and 5:4, both with
  random orientation. Output long side near 1200–2000 px, source resized
  uniformly, independent translations within ±3 source px. Nominal scale
  .82–.88, final .75–.85. Require valid in-frame coordinates and positive
  derivative. Stratify 16×12 or 24×16 jittered positions across the frame,
  optionally add a dense patch of 64 points (central at selection,
  off-centre at final). Use different jitter widths across phases.
- Both signs. Set the additional term by projecting its pixel displacement
  onto the lower radial span by least squares on a separate 40×40
  cell-centred grid. Scale the residual P95 uniformly to .75–2 px
  (three to eight budgets), or .10–.35 for borderline cubic/quintic.
  Include a separate signed cubic in quintics. Truth is computed directly
  in pixels. Never fit the oracle to training or evaluation pairs.
- Independent source-axis noise with equiprobable standard deviations
  0, .05, .10 px, Gaussian at selection, uniform at final. Outlier probability
  per point 0 or .02 per trial, direction uniform, length uniform 2–10 px.
  Stress uses .20 px and .08 probability. Local corruption adds 4 px
  horizontally to roughly 40% of one outer sector. Outside family adds
  horizontal shear reaching 1 px. These three series and borderline are
  descriptive, with uniformly sampled applicable orders.
- Negatives draw uniformly from missing centre, narrow ring, missing
  periphery, empty outer quadrant, narrow strip and a whole outer quadrant
  shifted by 8 px to destroy inlier support. A separate occupancy probe
  removes each single label and each pair of labels from a dense exact cubic.
  Report admissibility and accuracy separately as masks differ by partition.

## Comparisons and stopping

Selection uses 60 per nominal family, 60 negatives and 15 per descriptive
series. Compare the prior, its stricter (.08,.15,.40,.95) and looser
(.03,.05,.50,.85) versions, and the shipped baseline (12×8,5,2,4,
.01,.08,1,.70). Around baseline change one component at a time:

- 8×8 and 12×12 grids, K=4 or 7 (one missing allowed, peripheral fold
  votes floor(K/2)+1), step 1, minimum 3 or 5.
- A=.05, B=.10, T=.50, F=.90. Also test the prior's four thresholds
  together on baseline geometry. Keep all other screens fixed.

Require distinct labels for all eight neighbours, at least three independent
fold votes possible with one dissent at minimum occupancy, and allow a
single reserved label when supported by exact masked fits. These are design
preferences for interpolation and robustness. Report controls that violate
them. Exclude any structural false accept. Among eligible settings minimize
promotions, then nominal failures (one event slack at each step). Break
ties in favour of keeping shipped settings, then fewer changed parameters,
then listed order. Avoid changes without material evidence. Stress and weak
signals cannot select a winner. Record selection before final evaluation.
Final runs once on the winner and shipped reference if different, 300 per
nominal family and negatives, 60 per descriptive series, plus occupancy.
If a final gate fails, report the limitation without retuning or retrying.
Only adopt a change if confirmed on final and compatible with regressions.
