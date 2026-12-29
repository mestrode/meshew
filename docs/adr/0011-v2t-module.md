# ADR 0011: V2T module in the meshew core (amends ADR 0007 and ADR 0009)

Status: accepted

## Context

The Phase D architecture review (issue #46, docs/implementation-steps.md)
found the V2T adjacency, a glossary domain token since rung R3, without a
module: its interface was the raw `Vec<Vec<i32>>` carrier. The build loop
with the dead-triangle invariant (`v[0] < 0` triangles are never listed) was
copied at four production sites (constraints.rs `build_v2t`, pipeline.rs
`split_unenforced_segments`, pbc.rs `build_pbc_twin_from_cdt`, refine.rs
`Refiner::run`) and one test site, and the maintenance helpers
`v2t_drop`/`v2t_add_current` were private to constraints.rs. The edge query
lived in meshew-io as `Mesh::has_edge(u, v, &v2t)`, so every caller had to
know how to build the carrier and keep it fresh.

Maintainer decisions of the grilling session (2026-12-29): the module lives
in the meshew core next to its consumers; `Mesh::has_edge` is removed from
meshew-io; the decision is recorded here and in the glossary.

## Decision

- New module `crates/meshew/src/v2t.rs`: `pub(crate) struct
  V2t(Vec<Vec<i32>>)` with `build(mesh)`, `tris_at(vi)`, `drop(tri, old_v)`,
  `add_current(mesh, tri)` and `has_edge(mesh, u, v)`. The carrier stays
  `Vec<Vec<i32>>` exactly as ADR 0008 records it; only the construction and
  maintenance interface deepens.
- `pub(crate)`: V2t appears in no public signature, so the public lib surface
  is unchanged.
- `Mesh::has_edge` is removed from meshew-io (amending ADR 0007's listing of
  interchange-side topology helpers): it had no compat-surface caller (CLI,
  capi, shim) and no seam pin; its body and unit test move to the V2T
  module. `edge_key` and `Mesh::rebuild_adjacency` stay in meshew-io.
- All five former construction sites use `V2t::build`; constraints.rs keeps
  its mutation flow through `V2t::drop`/`V2t::add_current`.
- Amends ADR 0009 (decision 3): the free-function names `build_v2t`,
  `v2t_drop` and `v2t_add_current` retire with the module. The V2T domain
  token lives on in the type name `V2t`; the followers become the methods
  `build`, `drop` and `add_current`. docs/r4-rename-record.md keeps the
  historical R4 mapping.

## Consequences

- The dead-triangle invariant and the build loop exist once; tests exercise
  the V2T interface directly (build, lookup, drop/add round trip).
- The corpus and quality gates stay binding; this rung is pure restructuring
  with zero behavior change.
- The glossary V2T entry is updated to the type form.
