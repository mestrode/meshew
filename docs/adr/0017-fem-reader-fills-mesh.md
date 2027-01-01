# ADR 0017: The FEM reader fills the interchange Mesh

Status: accepted

## Context

The Phase D architecture review run of 2026-12-30 (issue #67,
docs/implementation-steps.md) flagged `read_fem_file`'s outer seam as
shallow: seven parameters, five of them `Mesh` fields, so every caller
re-learned the reader's data model and destructured a `Mesh` by hand to
satisfy the borrow checker. Nine call sites across all four crates paid
for it (tangle_main, capi `femm_inner` plus two ffi test call sites, the
seam-pin reader pins in two crates, the two a3_common dispatch helpers,
the io behavior tests), while `read_poly_file` in the same crate already
had the deep fill-in-place shape.

ADR 0016 pinned the parameter list as part of its movement-rung
constraint ("the public interface stays exactly as it was"). This ADR
amends that one bullet. The section-seam shape ADR 0016 settled
(LineCursor, per-section functions, FemState) is untouched, and its
"future reviews should not re-litigate the section-seam shape" rule
keeps applying to the section seam, not to this outer seam.

## Decision

- `read_fem_file(filename, &mut Mesh, &mut Options)` fills the
  interchange `Mesh` in place and forces the FEMM option matrix on
  `opts`, mirroring `read_poly_file`. The 7-parameter signature is
  gone; there is no transition period (the crates are unpublished,
  nothing external pins Rust-level signatures).
- The section parsers and the post-loop phases keep their private
  signatures. The internal dedup candidates stay recorded in issue #66;
  this rung does not settle them.
- The compat surface is untouched: the compat surface is the CLI
  behavior, the capi C ABI and the C++ shim, not Rust-level signatures.
  The binding gates (full active corpus byte-identical plus the
  quality job) arbitrate.

## Consequences

- Callers hand over the same `Mesh` that the pipeline and the writers
  consume; the reader's work product has one home. Reader tests become
  `Mesh::default()` plus one call.
- Locality: the FEMM option forcing and the field filling live behind
  the seam; leverage: one interface, nine call sites shrink to
  one-liners.
- The meshew core re-export (crates/meshew/src/lib.rs) is unchanged:
  the function name is the same. (Historical record: this core re-export
  was removed on 2027-01-01 by the issue #111 API decision, recorded in
  the ADR 0007 amendment; the readers are imported from meshew_io::...
  directly.)
- Gates unchanged: full active corpus byte-identical plus the quality
  job (fmt --check, clippy -D warnings, test, doc -D warnings).
