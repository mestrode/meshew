# ADR 0021: Pipeline tail stage modules and one segment-edge-set owner

Status: accepted (amended 2027-01-01, issue #106; amended 2027-01-02, issues #132 and #136)

## Context

The third Phase D architecture review (2026-12-30, issue #80) found the
pipeline tail without seams: twelve pipeline stages, seven in named modules
the A4 harness drives directly, but five tail stages as private functions
inside crates/meshew/src/pipeline.rs (617 LOC, about 430 of them tail).
reorder_rcm (185 LOC, the -R reverse Cuthill-McKee pass with the
bandwidth/profile report and the score-bucket element sort) was the largest
unsplit algorithm left in the core; no seam reached it, only the composed
run_mesh_pipeline. ADR 0012's rationale (stage functions keep their
signatures so the differential and unit tests keep driving stages directly)
stopped at refine.

Second finding: the undirected edge set of the current segments is a derived
cache with no owner - the identical four-line loop lived at five production
sites under three names (seg_edges, constrained_edges, seg_set).

## Decision

- New module crates/meshew/src/reorder.rs: reorder_rcm moves verbatim (pure
  movement, normalized-line-verified) and is promoted to #[doc(hidden)]
  pub fn reorder_rcm(mesh: &mut Mesh, quiet: bool), re-exported in lib.rs
  next to its stage siblings (enforce_constraints, refine_quality,
  extract_edges).
- New module crates/meshew/src/jettison.rs: jettison_unused moves verbatim,
  promoted to #[doc(hidden)] pub fn jettison_unused(mesh: &mut Mesh) ->
  Result<(), TangleError>, re-exported in lib.rs.
- build_output_pairs moves to pbc.rs as pub(crate): its home next to
  build_pbc_twin_from_cdt and extract_edges (it fills mesh.pbc_pairs). No
  promotion - no test drives it past the composed pipeline today.
- compact_triangles and split_unenforced_segments stay in pipeline.rs:
  compaction is orchestration glue (19 LOC), the split recovery is the retry
  loop around enforce_constraints (pipeline control flow, not a stage).
- meshew-io: Mesh::segment_edge_set(&self) -> HashSet<(i32, i32)> in
  topology.rs next to rebuild_adjacency (same #[doc(hidden)]
  inherent-method form) is the one owner of the derived cache; the five
  production sites convert (pipeline.rs, regions.rs twice, refine.rs,
  constraints.rs). The a4_common mirror site stays verbatim: it mirrors the
  C++ oracle driver line for line (drift-tripwire design, the #69 pattern).
- Unit tests drive both promoted seams directly (the interface is the test
  surface; a promoted seam without a direct test would be hypothetical):
  reorder on a hand-built strip mesh (permutation invariants plus an exact
  renumbering pin), jettison on a hand-built mesh (drop, compaction, partner
  remap, the byte-stable AGE refusal). The RCM bandwidth console line stays
  unpinned in-process (stderr is not capturable there; the cli_process
  full-stderr pin covers a composed run).

## Consequences

- pipeline.rs shrinks from 617 to about 190 LOC of orchestration; the tail
  algorithms are editable and reviewable alone.
- The composed differential matrices (25 live-oracle runs with reorder=1,
  jettison=1) remain the byte-identity net for the tail; this rung buys
  locality and seam symmetry, not coverage. Stage-level C++ oracle drivers
  stay impossible without copying vendor code (the vendor keeps the tail
  inline in runMeshPipeline).
- The compat surface (CLI, capi, C++ shim) is untouched; the two promotions
  are crate-internal seams behind doc(hidden).
- Amends the ADR 0007 core contents (reorder, jettison modules); GLOSSARY
  gains "Node reordering" and "Jettison".

## Amendment (2027-01-01, issue #106): compaction and split recovery become named stages

The decision above kept compact_triangles and split_unenforced_segments
in pipeline.rs: compaction was classified as orchestration glue, the
split recovery as the retry loop around enforce_constraints (pipeline
control flow, not a stage). This amendment reverses that placement. The
maintainer approved the reversal explicitly on issue #106 before
implementation (triage plus amendment-approval comment), so the reversal
is a recorded decision, not silent drift.

Revised decision:

- compact_triangles moves verbatim (pure movement, normalized-line
  verified) into the new module crates/meshew/src/compact.rs as
  pub(crate); a direct unit test drives the seam (dead-triangle drop,
  live order, neighbor remapping). No promotion: no integration test
  drives it past the composed pipeline.
- split_unenforced_segments moves verbatim into constraints.rs as
  pub(crate), next to the enforce_constraints it retries. Signature,
  retry order, console lines, insertion calls, the full-rebuild branch
  (*state = build_delaunay(mesh), ADR 0012), and the enforce_constraints
  calls are unchanged; run_mesh_pipeline keeps the miss > 0 refusal.
- The coordinate shift round trip moves to the new module shift.rs
  (apply_shift / undo_shift, pub(crate)) with the exact bounding-box
  calculation and floating-point operation order (R7), the
  age_ring_problem loop to the new module age.rs (validate_age_defs,
  pub(crate)), and the PBC partner verification to pbc.rs
  (verify_pbc_pairs, pub(crate)). Each carries a direct unit test.
- run_mesh_pipeline remains an ordered composition of named stages and
  stays the owner of the option gates, the stage order, and the
  top-level guards. All new seams are pub(crate) with private modules;
  nothing is promoted to doc(hidden) pub in this rung because no
  integration test drives these seams past the composed pipeline.

Rationale: uniform named stage boundaries with direct seam tests
outweigh the orchestration-glue classification; the retry loop keeps
its exact PipelineState plumbing and enforcement order, so the movement
buys locality and testability without touching behavior.

Evidence: the normalized old-vs-new line comparison accounts for every
changed line (moved lines identical; the remainder is signatures,
imports, visibility, and the state plumbing the issue allows); the full
active parity corpus stays byte-identical (ALL ACTIVE CASES MATCH) and
the quality gates (fmt, clippy -D warnings, test, doc -D warnings,
reuse) stay green on the pinned toolchain.

## Amendment (2027-01-02, issue #132): ring validation renamed

The `age_ring_problem` loop referenced above now calls the inherent
method `AGEDef::ring_problem` in `meshew-io::mesh` (ADR 0032). The
stage module `age.rs` (`validate_age_defs`) is unchanged apart from
that call; the historical text above is preserved.

## Amendment (2027-01-02, issue #136): Mesh impl block reunited in mesh.rs

The inherent `impl Mesh` block (`rebuild_adjacency` and
`segment_edge_set`) moves from `topology.rs` to `mesh.rs`, alongside
the `Mesh` struct definition. Every other type in `mesh.rs`
(`TangleError`, `Options`, `Marker`, `Point`, `Segment`,
`Triangle`, `AGEDef`) already carries its `impl` inline; only
`Mesh` was split across files. The reversal of the placement recorded in
the Decision above (`segment_edge_set` "in topology.rs next to
rebuild_adjacency") is a recorded maintainer decision, not silent drift.
`topology.rs` keeps `edge_key` and `EdgeKey`: edge identity is
genuinely topological. Pure movement; the corpus gate and normalized line
comparison stay binding.
