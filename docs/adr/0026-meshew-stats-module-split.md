# ADR 0026: meshew-stats module split

Status: accepted (amends ADR 0022)

## Context

Through the #82/#86/#88/#90 chain, crates/meshew-stats/src/lib.rs grew
to 1,194 lines, past the threshold where this repo splits modules
(#77, #78). Three concerns share one file: the report vocabulary and
computation, the weak spots data model, and the text rendering.

## Decision

- Pure movement into three modules, one rung, no behavior change:
  - `src/weak_spots.rs`: the located-spot vocabulary (`Location`,
    `AreaViolator`, `AngleViolator`, `DegenerateSpot`,
    `GradationSpot`, `WeakSpots`), the private `RegionViolators`
    aggregate, `region_aggregates` and `centroid`.
  - `src/render.rs`: everything that turns a `StatsReport` into
    text — `GridRow`, `BlockStyles`, the style helpers, `render`,
    `render_grid`, `WEAK_SPOT_TOP`, the weak spots rendering, the
    `Display` impl and `write_report`.
  - `src/lib.rs`: the report vocabulary (`Summary`,
    `AngleHistogram`, `Violations`, `Gradation`, `Valence`,
    `QualityScore`, `StatsReport`, `ANGLE_BIN_EDGES`), the single
    computation path (`from_mesh` with its three section helpers,
    `violations_from_options`, `reconstruct_counts`,
    `percentile_index`, `EdgeAcc`, `TriSample`, `dist2`) and the
    unit tests.
- The public API is unchanged: `pub use` re-exports keep every
  existing path (`meshew_stats::Location`,
  `meshew_stats::write_report`, ...); the modules themselves are
  private.
- The only edited lines (10, verified by normalized line comparison):
  `region_aggregates`, `RegionViolators` (with its four fields) and
  `centroid` go private -> `pub(crate)` (render reads the
  aggregates, the crate root's violations path uses the centroid); three
  doc lines adapt (one "so private" -> "so crate-visible", two
  intra-doc links scoped to `crate::` after the move).

## Consequences

- Pure move verified mechanically: the normalized line comparison
  shows every old lib.rs line in the three new files; the old-only
  lines are exactly the ten edited ones.
- No oracle surface is touched; the ADR 0022 guarantees carry over
  unchanged (the corpus never passes -s, the stderr pin stays scoped,
  the capi never sees the block).
- lib.rs lands at 642 lines, render.rs at 453, weak_spots.rs at 132.
