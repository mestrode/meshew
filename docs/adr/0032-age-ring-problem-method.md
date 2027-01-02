# ADR 0032: AGEDef::ring_problem as inherent method

Status: accepted (issue #132; amends ADR 0029 and ADR 0021)

## Context

`writers.rs` imported `age_ring_problem` from `fem_reader::age`. A writer
reaching into reader internals leaked across the read/write seam. The
validation logic had no clear home: it sat in the reader module but served
both readers and writers. The core crate (`meshew/src/age.rs`) also imported
it from the io crate's reader module.

## Decision

Move `age_ring_problem` from `fem_reader/age.rs` to `mesh.rs` as an inherent
method `AGEDef::ring_problem(&self) -> String`. Both `fem_reader/age.rs` and
`writers.rs` (and the core crate's `age.rs`) now call `age.ring_problem()`.
The old `fem_reader::age_ring_problem` re-export is removed entirely — no
compat alias (#111 precedent: slim core re-exports as the final architecture
rung). The helper `cpp_lround` moves with the function as a private helper in
`mesh.rs`.

This is a public API change: the `fem_reader` module no longer re-exports
`age_ring_problem`, and downstream consumers must use
`AGEDef::ring_problem()` instead. The method is the single owner of the
ring-validation logic, co-located with the `AGEDef` data structure it
validates.

## Verification

Pure movement: corpus gate (130 cases / 522 invocations ALL ACTIVE CASES
MATCH) + normalized line comparison (every OLD-ONLY line classified).
fmt/clippy/test/doc all green.
