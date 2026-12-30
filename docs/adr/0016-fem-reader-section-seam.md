# ADR 0016: The FEM reader parses through per-section functions behind the LineCursor

Status: accepted

## Context

The second Phase D architecture review (issue #62, docs/implementation-steps.md)
flagged `read_fem_file` in crates/meshew-io/src/fem_reader.rs as the
zero-locality candidate: the whole FEMM format was parsed in one ~900-line
body, so a bug in any section forced holding the entire cursor protocol, and
the module was only testable through full-file reads.

## Decision

- The public interface stays exactly as it was:
  `read_fem_file(filename, pts, segs, holes, regions, opts, age_defs)
  -> Result<(), TangleError>`. No new flat re-exports (ADR 0013 rule).
- The keyword-section bodies and the post-loop phases move verbatim into
  private functions behind the `LineCursor` seam, called in the original
  execution order. One private `FemState` struct carries the format flags,
  the scalar header values and the accumulated collections (`bdry_props`,
  `arcs`, `fem_segs`, `ext_region_indices`) between them; the output
  vectors stay `read_fem_file` parameters.
- The four identical skip sections ([pointprops], [blockprops],
  [circuitprops], [conductorprops]) share one skip helper with the end-tag
  pair as parameter.
- The opts mutation block stays inline at the end of `read_fem_file`.
- This is a movement rung: no control-flow restructuring, no renames beyond
  the `state.` field access, no parse-logic changes. Every
  `TangleError::Parse` fires at the same point of the parse sequence by
  construction.
- Future reviews should not re-litigate the section-seam shape; later rungs
  on this module build on the per-section functions, not on re-inlining them.

## Consequences

- Each section is readable in isolation and verifiable through the io crate's
  behavior tests (ADR 0013); the a3/a4 differential and golden suites and the
  active corpus gate stay the binding arbiters, unchanged on both sides.
- Parsed-but-unused state (`is_magnetics`, `is_heat`, `ext_ro`, `ext_ri`,
  `ext_region_indices`) stays accumulated as fields, kept alive by the same
  `let _` read at the end of `read_fem_file`; retiring it is upstream
  behavior, not a Rust-side cleanup.
- No dump format change; the compat surface (CLI, meshew-capi, C++ shim) is
  untouched.
