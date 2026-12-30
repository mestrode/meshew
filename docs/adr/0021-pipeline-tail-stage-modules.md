# ADR 0021: Pipeline tail stage modules and one segment-edge-set owner

Status: accepted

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
  geometry.rs next to rebuild_adjacency (same #[doc(hidden)]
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
