# ADR 0023: mesh quality extension and composite quality score

Status: accepted (amends ADR 0022)

## Context

ADR 0022 delivered the statistics report behind `-s` and the post-hoc
binary. The quality-criteria discussion (issue #86, 2026-12-31) asked
for the remaining mesh quality criteria — the Jacobian criterion, size
gradation, vertex valence — and for one number that merges mesh quality
into a single 0..=100 score with real predictive value.

## Decision

- Three new report sections, computed in the same single `from_mesh`
  pass, read-only, no oracle path:
  - **Degenerate count** (`n_degenerate`): live triangles with zero
    area or perimeter. Linear triangles carry a constant Jacobian 2A,
    so this is the Jacobian criterion; the interchange mesh enforces
    positive orientation, so inverted elements cannot occur. The
    count prints unconditionally after the counts line.
  - **Size gradation** (`Gradation`): per interior edge with exactly
    two incident live, non-degenerate triangles, the ratio of the
    larger to the smaller longest edge (h) of the adjacent pair;
    reported as max/mean ratio and the count of pairs above 2. Pairs
    with a degenerate triangle are excluded (the score punishes
    degenerates through q = 0).
  - **Vertex valence** (`Valence`): per-vertex degree over unique
    edges, min/max/mean over used vertices plus irregular counts
    (interior != 6, boundary != 4). Report-only, never scored: the
    average valence of every triangulation is fixed by Euler's
    formula (interior strictly below 6; gradation and the boundary
    force the spread), so a valence score term would re-punish
    gradation and geometry corners. Corners necessarily deviate; the
    counts are diagnostics. Self-loops (a degenerate triangle with a
    repeated vertex) exist in the unique-edge walk and count twice
    toward the degree, matching that walk.
- Out of scope, documented here: conformity is guaranteed by
  construction (triangles share full edges, no hanging nodes in the
  interchange mesh), and curvature resolution is not reconstructible
  (segments are straight after the CDT; the post-hoc pair carries no
  segments at all).
- **Composite quality score** (`QualityScore { score, shape_mean,
  shape_p1, gradation }`), printed as one line with its sub-terms at
  four decimals (the derived-values precedent of the angle lines):
  `Quality score: 87/100 (shape mean 0.9234, shape p1 0.7100,
  gradation 0.9512)`.
  - `score = 100 * (0.5 * mean(q) + 0.3 * p1(q) + 0.2 *
    gradation_term)`, rounded to nearest, clamped to 0..=100, carried
    as u8.
  - `q` is the quality coefficient 4*sqrt(3)*A/sum(l^2) over ALL live
    triangles; degenerate triangles count as q = 0. The q Summary
    section keeps excluding degenerates; the score deliberately
    includes them.
  - `p1(q)` is the first percentile: ascending order, index
    floor(0.01*n), which is the strict minimum below 100 triangles.
    Chosen over the strict minimum for predictive value: one
    unavoidable sliver at a geometric singularity must not dominate a
    large mesh's score, while systematic badness still moves the
    percentile.
  - `gradation_term` is the mean over valid interior pairs of
    clamp((4 - ratio)/2, 0, 1): full credit up to 2x size growth,
    linear decay to 0 at 4x; vacuously 1.0 when no valid pair exists.
  - An all-degenerate mesh scores 0 (no vacuous gradation credit); a
    mesh without triangles reports n/a.
- Reference points: a uniform equilateral mesh scores 100; a typical
  -q30 tangle mesh lands around 90-95.

## Consequences

- No oracle surface is touched; the ADR 0022 guarantees carry over
  unchanged (the corpus never passes -s, the stderr pin stays scoped
  to one run without -s).
- The score is a heuristic summary, not a physical error bound; the
  per-section metrics remain the diagnostic truth, and the sub-terms
  print alongside so the number stays explainable.
- Tests are hand-computed fixtures: the equilateral rhombus scores
  100, the 4:1 gradation pair, the all-degenerate mesh scores 0, the
  percentile index rule, and the square-pair Display pins in the
  post-hoc binary test.
