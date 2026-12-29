# ADR 0012: PipelineState narrowing - run_mesh_pipeline owns the state

Status: accepted

## Context

The Phase D architecture review (issue #53, docs/implementation-steps.md)
found PipelineState, the explicit replacement of the upstream mutable
global EPS (R6), threaded as `&mut` through the public surface although
eps is written at exactly one site: inside build_delaunay, from the
bounding-box diagonal. Every caller of run_mesh_pipeline had to construct
a default state it never meaningfully chose, and the public signatures
advertised an ordering constraint (build_delaunay must run first) that no
signature could express. The review card's "eleven &mut signatures" was a
miscount: the real inventory is three &mut signatures (run_mesh_pipeline,
build_delaunay, the private split_unenforced_segments) plus eight
already-immutable stage signatures.

Maintainer decisions of the grilling session (2026-12-29): the state
becomes a product of the Delaunay stage; the stage functions keep their
`&PipelineState` signatures so the differential and unit tests keep
driving stages directly; the decision is recorded here, with no glossary
change (PipelineState is code-internal, not domain language).

## Decision

- `run_mesh_pipeline(mesh, opts) -> Result<(), TangleError>` drops the
  state parameter; the state is internal to the pipeline.
- Explicit evidence reduction (maintainer decision of 2026-12-29): the
  composed-pipeline differential dump drops the eps line on both sides
  (mesh_dump_no_eps on the Rust side; pipeline_oracle.cpp skips the eps
  print for stage == "pipeline"). The C++ oracle prints the global EPS
  unconditionally, failed runs included, and the refusal fixtures
  (pbc_mismatch, pbc-refusal, the quality-limit square) are failed runs
  whose eps the narrow interface can no longer observe; the idiomatization
  is worth more than continuing that one pin. The stage-level eps pins
  survive through the state build_delaunay returns, so the eps formula
  stays verified at every stage boundary; the eps component of the unit_a4
  determinism check retires with it (implied by mesh determinism). The
  active corpus gate remains the arbiter.
- `build_delaunay(mesh) -> PipelineState`: the state is born where eps is
  computed from the bounding box (unchanged formula and point in the
  sequence); the n == 0 path returns `PipelineState::default()`, the
  value the caller's state would have carried before.
- The private full-rebuild path in split_unenforced_segments keeps a
  `&mut` rebind (`*state = build_delaunay(mesh)`): on a full rebuild the
  vendor recomputes EPS from the mutated mesh, and the subsequent
  enforce_constraints must see the updated value. The one remaining
  `&mut` in the core sits exactly where the value changes.
- The stage functions (enforce_constraints, insert_point_lawson,
  tri_metric, refine_quality, remove_holes, assign_regions,
  locate_triangle) keep their `&PipelineState` signatures unchanged;
  locate_triangle's pinned signature (ADR 0008) is untouched.

## Consequences

- The public lib surface changes on two functions (run_mesh_pipeline,
  build_delaunay); the compat surface (CLI, capi, shim) shrinks to the
  two-argument call with byte-identical behavior.
- The stage-driving tests construct the state from build_delaunay's
  return; a4_common's render_stage closures return (i32, PipelineState).
- The corpus and quality gates stay binding; this rung is pure
  restructuring with zero behavior change.
