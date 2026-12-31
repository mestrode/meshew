# ADR 0025: weak spots section - located hints in the statistics block

Status: accepted (amends ADR 0022)

## Context

The statistics block counts constraint violators, degenerate triangles
and gradation pairs above 2, but says nothing about where they sit. A
run like `meshew -s -q40 lrk.fem` ends with `61 above area limit,
worst severity 1.71` and leaves the user to find the 61 triangles by
hand (issue #90, 2026-12-31).

## Decision

- A conditional `Weak spots` section in the `-s` block, printed after
  the `Constraint violations` line and before `Quality score`.
  Every criterion gates on its own data, so a clean mesh prints
  nothing.
- Four criteria:
  - **Area violators** (CLI-only, they need the requested options):
    header with count and region count, per-region aggregate lines
    (region attribute number, effective limit, count, worst severity
    `{:.2}x`), max 10 region lines sorted by count desc then region
    number (`... and N more regions`), then `top offenders:` with
    up to 10 worst by severity desc, each with the triangle centroid
    in document coordinates, area vs limit, severity and region.
  - **Angle violators** (CLI-only): up to 10 `(x, y) angle {:.4} vs
    target` lines, worst first.
  - **Degenerate triangles** (mesh-internal): up to 10 vertex means,
    the only stable location of a triangle with no meaningful area.
  - **Gradation pairs above 2** (mesh-internal): up to 10 shared-edge
    midpoints with the h ratio, worst first; the shared edge is where
    the size jump happens.
- Data model: every spot carries a `Location` (x, y) in document
  coordinates; `WeakSpots { degenerate, gradation }` on
  `StatsReport` is filled by the single `from_mesh` walk, so the
  post-hoc binary shows the mesh-internal criteria too; the constraint
  spots extend `Violations` with `area_spots`/`angle_spots` in the
  one `tri_metric` recount (`Copy` dropped). Region aggregates are
  a private render-time function of the area spots; its line shows the
  limit of the region's worst violator, so with mixed effective limits
  inside one region (lfs or global `-a` mixing) it speaks for that
  worst violator, not every entry.
- Sorting is severity desc with the collection order (triangle walk,
  BTreeMap edge order) as the deterministic tie-break; every list caps
  at 10 with an `... and N more` line. Top-10 is fixed, no new
  switch.
- Locations are document coordinates: the pipeline adds the
  bounding-box shift back at the end, so GUI and report agree.
- The displayed angle is the detector's own: the core `min_angle`
  (the exact path behind `tri_metric`) is promoted from
  `pub(crate)` to `pub` for the stats crate, so the printed number
  can never disagree with the violation decision. Its epsilon guard
  (a side shorter than `state.eps`) also replaces the local NaN
  fallback for repeated-vertex degenerates.
- Region identification is the `region_attrib` number; FEMM block
  names stay out of scope (a fem_reader extension would be its own
  rung).

## Consequences

- No oracle surface is touched: the corpus never passes `-s` and
  never compares stderr, the pinned stderr run has no `-s`; the ADR
  0022 guarantees carry over.
- Display pins (block-format test, post-hoc binary test) follow the
  new lines; the styled variant shares the layout with the
  cargo-like palette (ADR 0024).
- `Violations` loses `Copy`; the in-repo consumers move it.
