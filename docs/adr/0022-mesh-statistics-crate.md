# ADR 0022: mesh statistics in an own crate behind the -s switch

Status: accepted (amended 2027-01-02, issue #120)

## Context

The vendored tangle has no mesh quality assessment, and meshew mirrors
that: the per-triangle `tri_metric` drives `-q` refinement but is never
reported, and the console lines carry counts only. Issue #82 settled a
comprehensive statistics report behind two entry paths: a `-s` modifier
on a normal CLI run, and post-hoc assessment of existing result files
(Rung 2). Neither path may touch the oracle gates: the parity corpus
never passes `-s` and never compares stderr, the stderr pin is scoped to
one run without `-s`, and the usage pins are meshew-owned.

## Decision

- New workspace crate `meshew-stats` (`publish = false`, workspace lints,
  `#![forbid(unsafe_code)]`): a read-only cross-section over the
  interchange `Mesh` that reuses the core `tri_metric` detector instead
  of reimplementing it (dependency `meshew-stats` -> `meshew` +
  `meshew-io`). Amends the ADR 0007 workspace contents list.
- One report type (`StatsReport`) with `Option` sections; `from_mesh` is
  the single computation path, so the post-hoc binary can feed the same
  path and report `n/a` for what result files cannot reconstruct.
- Metric catalog: counts (vertices, triangles, segments, boundary
  edges, unique edges, unused vertices), areas (total/min/max/mean),
  angles (min/max/mean plus a fixed histogram with bins [0,10), [10,20),
  [20,30), [30,45), [45,60), [60,90] degrees), shape metrics (aspect
  ratio longest/shortest edge, radius ratio 2r/R, Triangle's quality
  coefficient 4*sqrt(3)*A/sum(l^2)), and unique edge lengths.
- Constraint violations are recounted through `tri_metric` with
  `cos_min_ang = -1.0`, which selects its exact per-triangle min-angle
  path; region area limits count as constraints. The section exists only
  when the run requested `-q` or `-a`.
- The CLI parses `-s` adapter-locally in `meshew-cli` (the core
  `parse_options`/`Options` stay vendor-shaped; the capi never sees the
  switch). `-s` is a modifier: output files and exit codes unchanged, the
  block prints to stderr after the `Wrote` line, `-s` overrides `-Q`
  for the block, `-g` never reaches it (it exits before meshing).
- The CLI fills the Steiner count only while no pipeline stage removed
  or merged input vertices (`-j` jettison, `-C` clean PSLG); otherwise
  the report keeps `n/a`.
- The usage text gains the `-s` line: a deliberate, documented
  divergence from the C++ advisory; the meshew-owned usage pins were
  updated with it.
- Numbers print in Rust default formatting; angles use four decimals
  because they are acos-derived. The block has no oracle path.
- Rung 3: the post-hoc binary takes an optional original-input argument
  (.node or .poly). `reconstruct_counts` then derives the Steiner count
  (output vertices whose (x, y) bit pattern is not among the input
  vertices) and the jettisoned count (input vertices not among the
  output vertices) by bit-exact coordinate matching — the pipeline copies
  surviving input vertices unchanged, so any tolerance would hide real
  differences — and the block labels both "(reconstructed)". Caveat: a
  -C clean PSLG run merged near-duplicates and moved coordinates, so
  after -C both counts are estimates; the tool cannot detect -C.

## Consequences

- No oracle surface is touched: corpus invocations, the pinned stderr
  run, and the capi are unchanged; the existing gates stay binding.
- `meshew-io` stays vendor-shaped in this rung; the `.ele` reader the
  post-hoc binary needs is Rung 2 and will be a clearly marked
  meshew-native extension module there.
- The reconstruction labels make the post-hoc block honest about its
  derivation; the in-memory CLI path keeps its exact, unlabeled counts.
- Tests are hand-computed unit fixtures plus process-level CLI tests;
  no oracle is involved.

## Amendment (2027-01-02, issue #120): one report-assembly seam

The count-provenance policy and the violations gate moved out of the
adapters into the stats crate. The new flat module `assemble` (peer
of `render` and `weak_spots`, ADR 0030) exposes
`assemble(mesh, &ReportContext) -> StatsReport`; `ReportContext`
carries the raw provenance facts (`InPipeline { n_input_vertices, opts }`
or `PostHoc { original_input }`), and the seam derives the policy from
them:

- `InPipeline` keeps the Decision bullet above unchanged: steiner exact
  only while no pipeline stage removed or merged input vertices,
  jettisoned n/a, nothing labeled reconstructed, violations following the
  options.
- `PostHoc` reconstructs both counts when the original input exists
  (labeled "(reconstructed)"), keeps them n/a without it, and never emits
  a violations section.

The computation blocks (`from_mesh`, `violations_from_options`,
`reconstruct_counts`, `write_report`) are unchanged; the CLI `-s`
block and the post-hoc binary are now thin adapters that only choose the
stream and handle write failures. Characterization tests pin the seam
matrix; the process pins stay byte-identical.
