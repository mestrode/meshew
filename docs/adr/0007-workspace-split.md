# ADR 0007: Workspace split - meshew-io interchange crate and CLI surface in meshew-cli

Status: accepted (amended 2027-01-01, issues #111 and #77; amended 2027-01-02, issue #136)

## Context

Rung R2 of the idiomatization ladder (ADR 0001) dissolves the tangle.cpp monolith into stage modules. In the Phase B grilling session (2026-12-28) the maintainer settled the target layout: all interchange file formats move into a dedicated file-io crate over neutral, self-contained types, and the CLI surface leaves the library crate.

## Decision

- New workspace crate meshew-io: the readers (.node/.poly/.fem/.fee/.feh/.fec), the writers (.node/.ele/.edge/.neigh/.poly/.pbc), file_io, number_format, strtod, and the neutral interchange types (Mesh, Options, Point, Segment, Hole, Region, Triangle, PBCDef, PBCNodePair, AGEDef, TangleStatus, TangleError) plus the interchange-side topology helpers (edgeKey, Mesh::rebuildAdjacency, Mesh::hasEdge). Zero dependencies, no unsafe. Dependency direction: meshew -> meshew-io.
- The meshew crate keeps the meshing core (pipeline stages, predicates, float256, cpp_sort) and re-exports the interchange surface, so the public meshew API stays the same except for the removed CLI items.
- The CLI surface (parseOptions, printUsage, tangleMain, platformMain) moves to the meshew-cli crate (lib plus thin bin). The meshew lib no longer exposes CLI functions; the binary behavior is byte-identical.
- Mesh::locateTriangle becomes the free function geometry::locateTriangle in the meshew core: its body needs the exact predicates (core numerics), and inherent impls must live in the crate that defines the type (meshew-io).
- float256, predicates and cpp_sort stay in the meshew core: they are numerics and algorithm kernels, not interchange formats.

## Consequences

- The seam-pin tests split accordingly: the reader pins stay with meshew (crates/meshew/tests/seam_pin.rs); the tangleMain-driven oracle pins, the writer pins, and the option-parser pin live in crates/meshew-cli/tests/seam_pin.rs with the shared test support and the output manifests (crates/meshew-cli/tests/output-manifests/seam-pin), because they drive the CLI surface (tangleMain, parseOptions) that moved to meshew-cli. (Rebase note onto post-#32 main: the checked-out golden blobs were already superseded by the SHA-256 output manifests there.)
- The femm-qt compat layer (Phase C) builds on meshew-io types plus the core; upstream symbol names remain confined to the compat layer.
- The parity corpus and the quality gates stay binding; this rung is pure restructuring with zero behavior change.

## Amendment (2027-01-01, issue #111): the core no longer re-exports the interchange surface

The maintainer approved the final architecture rung P4. This reverses the
Decision bullet that had the meshew crate re-export the interchange surface
so the public meshew API stays the same: the owning-crate module paths are
canonical (meshew_io::... for the readers, writers, file access, intake,
interchange types, number formatting, strtod, and the topology helpers;
meshew_float256::Float256 per ADR 0019). The core crate root keeps only
its own stage and numeric re-exports; no compatibility aliases replace the
removed forwarders, and consumers import from the owning crates directly.
Rust-level module paths are outside the CLI, C ABI, and C++ shim compat
surfaces (ADR 0017), every workspace crate is publish = false, and the
parity corpus stays binding: zero behavior change.

## Amendment (2027-01-01, issue #77): fem_reader is a module group

ADR 0029 splits the fem_reader monolith into a directory module of private
siblings behind the unchanged meshew_io::fem_reader paths. This refines the
Decision bullet listing the meshew-io contents: fem_reader names a module
group (mod.rs with the input-resolution seam, the shared parse state and
read_fem_file; cursor, sections, age, emission as private siblings), not a
single file. The zero-dependency, no-unsafe contract and the parity corpus
stay binding.

## Amendment (2027-01-02, issue #136): Mesh impl block in mesh.rs

The Decision bullet listing the meshew-io interchange-side topology helpers
(`edgeKey`, `Mesh::rebuildAdjacency`, `Mesh::hasEdge`) is refined:
`Mesh::rebuildAdjacency` (and `Mesh::segment_edge_set`, per ADR 0021)
now live in the inherent `impl Mesh` block in `mesh.rs`, alongside the
`Mesh` struct, not in `topology.rs`. `edge_key` and `EdgeKey`
stay in `topology.rs`. The zero-dependency, no-unsafe contract and the
parity corpus stay binding.

Correction to the original bullet: `Mesh::hasEdge` never existed as an
inherent method on `Mesh`. The edge-membership query is `V2t::has_edge`
in the meshew core (ADR 0011), not an interchange-side helper. The original
listing was inaccurate; this amendment records the correction.
