# Calibration model and acceptance rules

## Direction, units and assumptions

For each output pixel centre the map predicts **where to sample the source**.
The origin is the top-left pixel centre, with x to the right and y down. Both
coordinates can be fractional. For each image of width W and height H use

```text
C = ((W - 1) / 2, (H - 1) / 2)
R = hypot(W, H) / 2
p = (output - C_out) / R_out
q = (source - C_src) / R_src
u = p · p = r²
```

The half diagonal measures the whole pixel footprint. Even the outermost
pixel centres lie inside the unit disk. Fit the nested models

```text
Registration     q̂ = t + s p
Cubic            q̂ = t + (s + b u) p
Quintic          q̂ = t + (s + b u + g u²) p
source estimate   = C_src + R_src q̂
error in pixels   = R_src ||q̂ - q||₂
```

Positive b or g increases the sampling radius at fixed s. Translation t is
in source half diagonals. The local magnification at the centre in pixels
is s R_src / R_out. Translation and scale absorb registration and cropping.
A registration result supports no extra radial term under the current tests.
It cannot prove the absence of distortion.

The model assumes aligned axes, one isotropic scale and a known output
centre. It cannot separate lens effects from processing already present in
either image. Rotation, perspective, moving objects, tangential distortion,
anisotropic resizing and a displaced distortion centre can bias the result.
Source measurements must lie inside the declared image. A valid prediction
can fall outside its crop.

## Linear solve and robust reweighting

For p = (x, y), the rows for unknowns (t_x, t_y, s, b, g) are

```text
[1, 0, x, x·u, x·u²]   RHS q_x
[0, 1, y, y·u, y·u²]   RHS q_y
```

Drop unused trailing columns for simpler orders. Givens rotations update a triangular system one
row at a time. This avoids squaring the condition number in normal equations.
An absolute QR diagonal at most 10⁻⁷ of the first intercept diagonal rejects
the requested fit, even in a training fold. On the normalized disk each
column has norm bounded by that intercept norm. The cutoff reserves roughly
half the decimal precision of binary64 against a small pivot. It is a rank
screen and does not bound the condition number. Two distinct nonzero radii
alone cannot identify three radial terms since a quadratic in u can
vanish on both rings without all its coefficients being zero.

Each occupied spatial tile starts with total weight one, divided equally
among its matches. Replicating every observation of one tile leaves its
base contribution unchanged. After each solve, compute the median normalized
error per tile and the median M of those medians. Use a common Cauchy weight
for the two components of a match with normalized error e

```text
h = max(2 M, 10⁻¹²)
weight = 1 / (tile_count_of_matches × (1 + (e / h)²))
```

Both rows and right-hand sides receive the square root of this weight.
At M the robust factor is 0.8 when the floor is inactive and at 2 M it is
0.5. The floor protects exact synthetic fits against division by zero.
The multiplier, floor and budget of 16 solves are prototype heuristics.
Reweighting limits individual mismatches but has no guaranteed convergence
to the correct model. A cluster spanning several tiles can still bias a fit.

## Spatial validation and coverage

Divide the output rectangle into 12 by 8 tiles using (x_pixel + 0.5) / W
and (y_pixel + 0.5) / H. Number columns and rows from zero. Assign a tile
to fold (column + 2 row) mod 5. Horizontal, vertical and diagonal neighbours
have different fold labels. Each validation error uses a model trained
without that entire fold, including an independent estimate of robust weights.
This tests interpolation across missing patches. Nearby tiles can be
correlated, so reserve a separate region or image for final verification.

The prototype's screening values below are engineering defaults. They were
chosen to spread observations across the frame and to avoid single-point
statistics. They do not express a confidence level or a lens-specific prior.

- Require at least 32 matches and at least four occupied folds with at
  least three matches each. The 96 tiles give several opportunities for
  independent patches in each quadrant while keeping five training sets.
- Require 20 occupied tiles, at least three points at r < 0.30 to constrain
  registration and two points in each corner box. Each box spans the outer
  22.5% of both axes. The largest r must reach 0.78.
- Define the periphery by r ≥ 0.75. At this radius the fifth-power basis
  is already about 0.237, compared with 0.00243 at r = 0.30. Divide the
  periphery into output quadrants ordered top left, top right, bottom left,
  bottom right. Require two distinct peripheral tiles per quadrant so a
  single dense patch cannot supply a whole sector.
- Check tile, centre, corner and radius coverage on input, then on inliers
  of both the full fit and the out-of-fold predictions. An inlier is within
  the source-pixel tolerance (default 1 px). Require the consensus fraction
  (default 70%) overall, in the pooled periphery and separately in each
  sector for both fits. This demands a majority even where data are sparse.
  A single mismatch can therefore disqualify a very small sector.

These thresholds can reject sparse, tightly cropped or extreme-aspect-ratio
data. A frozen model can be evaluated on a smaller holdout to inspect errors.
Calling `Assessment::validate` separately applies the coverage and consensus
screens. Selection and validation statistics count every match, including
outliers, once. Quantiles interpolate linearly at zero-based sorted position
(N − 1) p. A few large outliers can dominate P95 on small samples.

### Scope of the other screening constants

These are inexpensive safeguards. The [parameter study](docs/validation-plan.md)
varies the partition and decision margins while keeping these guards fixed.

| Guard | Engineering reason and limit of evidence |
| --- | --- |
| 32 pairs, 3 per occupied fold | 64 scalar rows for at most five unknowns before splitting. Three observations give a median with a middle value despite one extreme. Neither count guarantees rank, independent observations or balanced training sizes. |
| 20 tiles, 2 per corner, 3 central | Require spatial spread, repeated corner observations and more than one central pair. Corner pairs can coincide. The separate two-tile outer rule limits single-patch support. No proof of minimum sample size. |
| r < .30, r ≥ .75, reach .78, axis offset ≥ .275 | Separate small and large radial leverage. At .78 the fifth power is about .289, above .237 at the reporting boundary. The reach test adds a small buffer in at least one direction. Each corner box covers about 5% of the rectangle. Neither implies coverage to r = 1. |
| P95 | Retain sensitivity to a minority of large errors without selecting on a single maximum in large samples. With 20 values it interpolates the largest two. A sector with only a few points has no reliable tail estimate. |
| 16 solves, twice the median, floor 10⁻¹² | Bounded run time and reproducible weight updates, with a half-weight point and a positive divisor. At a 2000 px radius the floor corresponds to 2 × 10⁻⁹ px. No convergence certificate or comparison against a high-precision solver. |
| QR cutoff 10⁻⁷, derivative floor 10⁻⁸ | Reject weak pivots and almost stationary radial maps. An inverse radial slope near the floor could still amplify perturbations by nearly 10⁸. Neither constant certifies conditioning. |

The tests include rank loss, unstable rings, an interior fold and missing
support. The study adds spatial masks and noisy recovery. It does not measure
the optimum of these guards, boundary behaviour near every cutoff or
inverse-map accuracy. Their exact historical choices remain unresolved.

## Invertibility and stability

For ρ(r) = r (s + b r² + g r⁴) the radial derivative is

```text
D(u) = s + 3 b u + 5 g u²
```

Its minimum on [0, 1] occurs at an endpoint or, for g > 0, at an interior
vertex u = −3 b / (10 g). Require this minimum to exceed 10⁻⁸ in the full
fit and every fold. The floor is on the order of the square root of
binary64 machine epsilon and excludes near-singular maps. Since ρ(0) = 0,
strict increase also gives positive tangential scale ρ(r)/r for r > 0.
Translation preserves injectivity. This proof covers only the unit disk.

Compare each fold fit with the full fit. For the highest added coefficient
require the absolute change to be smaller than its full-fit magnitude.
This excludes sign changes and drift as large as the estimated signal.
Also bound the change of the entire sampling map. With Δ denoting the
coefficient difference and A = Δs, B = Δs + Δb / 2, C = Δs + Δb + Δg,

```text
Δs + Δb u + Δg u² = A (1 − u)² + 2 B u (1 − u) + C u²
||Δq̂||₂ ≤ ||Δt||₂ + max(|A|, |B|, |C|)
```

The three basis weights are nonnegative and sum to one, and ||p||₂ ≤ 1.
Require this upper bound times R_src to stay within the same pixel tolerance
as consensus. The bound is conservative even for coefficients that partly
cancel. A stable fit alone cannot establish that the model is correct.

## Selection

For a simpler model's statistic v, define the margin
`max(min_gain_px, min_relative_gain × v)`. Both the absolute floor
(default 0.01 px) and relative floor (default 8%) must be exceeded for a
gain. They screen tiny numerical changes and small changes relative to
existing scatter. They are practical effect sizes inherited from the
prototype. Set them to match the measurement precision of the application.

Compare an order with **every simpler order** on identical out-of-fold
points. This prevents a fifth-order fit from receiving credit for a gain
already explained by a cubic. For each comparison apply these rules.

1. Veto a rise larger than its margin in either median or P95 globally
   or on the pooled periphery. Also veto a material median increase in
   any peripheral sector.
2. Require a median gain globally and in a strict majority of occupied
   folds, **or** a peripheral median gain repeated in at least three of
   four sectors and at least three of the five possible peripheral folds.
   Empty peripheral folds do not vote. Each vote uses its own margin.
3. Retain the higher order only if its full and fold checks also pass.
   Otherwise keep the previously accepted model. If none qualifies,
   return an error. Numerical failure to solve a requested design stops
   the fit because the nested comparison cannot be made.

This uses replicated improvements without assigning a numeric trade-off
between centre and edge. The medians and P95 values in `Fit::candidates`
come from held-out folds. The returned model and `Fit::assessment` use all
training points. Selection on the folds makes their scores optimistic as
estimates of future performance. For an independent check freeze the model,
including its registration, before evaluating unused points.

### Why retain these defaults

The [paired comparison and reserved control](docs/validation.md) support
keeping this combination within the tested family. A 12×8 grid has square
cells on a 3:2 landscape frame and averages 2–4 observations per cell on
the study's unclustered grids. On portrait frames those cells are elongated.
Five is the smallest group count allowing one reserved group, three
supporting votes and one dissent. The increments ±1, ±2 and ±1 ±2 are
nonzero modulo five, so the assignment separates every immediate neighbour
from the centre. Overlapping training sets make the votes dependent.

The two gain floors cross at .125 px, close to the .118 px median norm of
two independent Gaussian errors of standard deviation .10 px
(σ √(2 ln 2)). This explains their joint scale in the selection design.
It does not identify 8% uniquely. The .01 px floor is 4% of the .25 px
clean P95 budget. A 1 px observation and drift tolerance leaves room for
measurement noise and the conservative drift bound. It is four times the
clean P95 budget and cannot enforce that budget by itself. At 70%, a sector
of seven may lose two points. At 90%, even one loss fails. The control
found false acceptances under shear outside the assumed family.

### Rank loss at a higher order

If a requested higher order loses rank in any solve, `trial(...)?` propagates the error even when a simpler candidate passed. For example, observations on two rings can identify a cubic while leaving infinitely many quintic maps consistent with those observations. Returning the cubic as the automatic winner would hide that ambiguity. Callers with an independent reason to restrict the model can set `max_order` before fitting.

A possible future opt-in fallback could return a previously validated lower order together with a mandatory warning identifying the failed order, fold and rank loss. It would qualify the comparison as incomplete and preserve errors for invalid data, arithmetic failures and rejected lower orders.

## Frozen models and experimental XML

The CLI snapshot is a single whitespace-delimited line
`lc-fit-v1 OUT_WxH SRC_WxH tx ty s b g` with round-trippable decimal values.
The sizes guard against changed aspect ratios. A compatible size cannot
establish that the physical crop and orientation are unchanged.

The export follows the Lensfun 0.3.99.0 [lens record](https://lensfun.github.io/manual/latest/el_lens.html)
and [LF_DIST_MODEL_POLY5](https://lensfun.github.io/manual/latest/group__Lens.html)
convention. Remove translation and express the ideal radius using y = s p.
With T = hypot(W_src, H_src) / min(W_src, H_src), one radius unit in
the XML convention is half the short side. Substitution gives

```text
q̂ − t = y (1 + b ||y||² / s³ + g ||y||⁴ / s⁵)
r_u = T ||y||
r_d = r_u (1 + k1 r_u² + k2 r_u⁴)
k1 = b / (s³ T²)     k2 = g / (s⁵ T⁴)
```

The cubic case uses poly5 with k2 = 0 since Lensfun poly3 also changes
the central scale. The CLI refuses a registration-only export. The ideal
disk may extend beyond the fitted region when s < 1, so the exporter
checks the derivative again with (1, b/s³, g/s⁵). This check cannot
predict the accuracy of extrapolation or guarantee filled borders.

The exporter requires matching frame aspects so its single aspect and
change of radial units describe both rectangles without modelling another
crop. It accepts a long/short ratio ≤ 10, crop factor in [0.05, 20] and
a positive focal length below 10⁶ mm. These are local input limits.
The [lens record description](https://lensfun.github.io/manual/latest/el_lens.html)
defines field meanings, units and the aspect convention. It supplies no
basis for attributing these numeric cutoffs to Lensfun. The limits screen
extreme inputs, with no claim about consumer support at their endpoints.
The record has a synthetic mount and body,
one focal length and no automatic camera association. Keep the snapshot
to reproduce the framing. Use an isolated database for consumer tests.

## Applicability of the selected or frozen map (0.1.2)

### Why a vector field

Write e = q − q̂ after the **entire** mapping above, including translation.
At nonzero radius the signed components are

    radial = (x e_x + y e_y)/r
    transverse = (x e_y − y e_x)/r

Their squared sum equals ||e||². The direction is undefined at the origin
and sensitive to errors in the centre nearby. An error parallel to p can
also depend on azimuth. For example p/(1 + d·p) − p has zero transverse
component but a direction-dependent radial gain. A transverse threshold
alone would miss it. Cartesian residuals use both components even at r = 0.

A general linear residual A p can be decomposed into an isotropic part,
rotation, axis imbalance and symmetric shear. Together they span both
single-axis shears. Subtracting the fitted radial model first prevents
legitimate curvature from masquerading as an affine deviation. Keep a
constant term because the fitted shift can absorb a mean displacement.
An affine comparison alone misses even errors on symmetric grids. In
particular the first-order projective term −p(d·p) is quadratic. Purely
local tile medians can be noisy or undefined in sparse areas and provide
no prediction at a missing corner. Instead project the **signed** errors
onto a small smooth field, balancing spatial density during the solve.

### Derivation of the basis

For component j and v = p_j use the row below with u = x² + y².

    1, x, y, x², xy, y², u(u + 4v²)/5, 4uxy/5, vu, vu²

The first six entries span all affine and quadratic terms. These include
u c + 2p(p·c), a tangential-shaped field, for any two-vector c. To see
why a displaced centre can give similar evidence, differentiate
F_k(p) = p u^k along c. For a small displacement,

    F_k(p − c) − F_k(p) = −u^k c − 2k u^(k−1) p(p·c) + O(||c||²).

For k = 1 the leading term is quadratic. For k = 2 the two fourth-degree
entries give its component along axis j up to a factor of five, keeping
the columns bounded on the unit disk. The last two entries and the
affine terms span the exact difference of any two centred maps in this
package. A frozen model can have the wrong radial shape even when its
axes align. The [development record](docs/applicability.md) explains the
misses that justified each extension.

Each component has its own coefficients. This relaxes cross-axis
constraints and permits two small solves with the existing incremental
QR routine. The field is a diagnostic projection only. No coefficient
enters Model, order selection, snapshot or XML. Similar fields can arise
from unrelated causes. No inference of physical origin follows.

### Robust projection and decision

1. Retain the existing coverage, consensus, rank, fold and selection
   checks. Only inspect the selected map after selection. For evaluate,
   keep the supplied map fixed. A small holdout still returns residuals.
2. Start with zero field. Four times, compute the norm of each remaining
   vector e − field(p) in normalized source units. Use the same median
   of tile medians, Cauchy width, tile counts, joint row weight and QR
   rank threshold as in radial fitting. Solve for the entire field against
   the original e with the new weights. Starting at zero downweights
   isolated mismatches immediately. Four updates bound cost for a
   diagnostic pass without a convergence guarantee. The 32-pair floor
   reuses the fit minimum, giving more than three observations per column
   per axis. It counts observations, not independent locations. Missing
   support or rank gives no field. For example data on two diagonals can
   satisfy quadrant counts while x² and y² remain proportional.
3. Evaluate the vector norm times R_src on 33 × 33 equally spaced output
   positions from pixel centre to pixel centre, including the frame centre
   and corners. This fixed odd grid samples smooth trends at modest cost
   independently of match density. Take nearest rank ceil(.95 N) and the
   largest value. This differs from the interpolated raw residual quantile.
   Reject if either exceeds 0.25 or 0.50 source pixels respectively.
   The limits are the synthetic accuracy budget applied to the estimated
   systematic field. Changing point tolerance does not rescale them.

A random zero-centred error tends to cancel across positions. A dense bad
patch has limited base weight, yet can still defeat the earlier sector
consensus or tail checks. A global trend can persist even when every point
passes consensus. Inadequate support and numerical failure are distinct
from a detected systematic discrepancy. Complexity after selection is
linear in observations apart from the per-tile median sorts, with linear
temporary storage and fixed-size grid and triangular systems.

### Interpretation and blind spots

The estimated field is conditional on the matched points. Its norm is
neither a confidence interval nor an upper bound on true mapping error.
The grid can miss extrema. Weak signals, high or correlated noise,
unobserved regions, ill-conditioned layouts and coherent outliers can
mislead this screen. For example a horizontal error proportional to
y³ − a y can change sign across rows and have little projection on y.
The x equation has no independent y³ column. Localized damage can also
escape both screens. Even a passing result needs independent verification.
Real-lens performance and physical causality remain untested.
