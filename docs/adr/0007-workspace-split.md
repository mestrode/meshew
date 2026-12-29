# ADR 0007: Workspace split - meshew-io interchange crate and CLI surface in meshew-cli

Status: accepted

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
