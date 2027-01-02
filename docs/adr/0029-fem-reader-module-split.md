# ADR 0029: fem_reader module split

Status: accepted (amends ADR 0007; amended 2027-01-02, issue #132)

## Context

Issue #77 (architecture review candidate): crates/meshew-io/src/fem_reader.rs
was the largest module in the workspace (1,438 lines at 96d9d76) with no
internal seams behind its deep interface: the FEM section parser, the
segment/arc emission and range building, the AGE machinery, PBC pairing and
the FEM-side error production all lived in one file. ADR 0016 had already
settled the function-level shape (per-section functions behind the
LineCursor, one FemState, read_fem_file as the single entry per ADR 0017);
this ADR records the file-level shape on top of it.

A by-FEMM-section split was rejected: it would produce seven 15-70 line
modules that all share the FemState/cursor protocol and have exactly one
caller each (the dispatch loop). A pure parse/emit split was rejected: AGE
(analysis + emission + validation) and PBC pairing (consumes the emission
ranges, is not emission) have no honest home in a two-way cut.

## Decision

- fem_reader becomes a directory module of private siblings behind the
  unchanged public paths (the refine/ pattern of issue #78):
  - mod.rs: the input-resolution seam (FEM_INPUT_EXTENSIONS,
    fem_input_extension, probe_fem_input, resolve_fem_input), the shared
    record types (BdryProp, FemArc, FemSeg) and FemState, read_fem_file as
    the orchestrator, the mod decls and the pub use re-exports.
  - cursor.rs: LineCursor, the num_get emulators (parse_int, parse_double),
    and the text helpers (parse_nums, strip_key,
    starts_with_ignore_ascii_case).
  - sections.rs: the seven keyword-section parsers (the ADR 0016
    per-section functions).
  - age.rs: the AGE machinery (AGEInfo, age_ring_problem, build_age_info,
    collect_age_arc_indices, tune_age_arcs, build_age_defs and their
    private helpers).
  - emission.rs: validate_point_refs, the LFS passes, the segment/arc
    emission and range building, the chord overrides, discretization, PBC
    pairing and the region area default.
- Pure movement: bodies move verbatim, no control-flow restructuring, no
  parse-logic changes; every TangleError::Parse fires at the same point of
  the parse sequence by construction.
- Visibility: previously-pub items keep pub in their sibling plus a pub use
  in mod.rs, so the externally consumed paths stay stable (read_fem_file,
  resolve_fem_input, probe_fem_input, age_ring_problem); cross-module items
  get exactly the needed pub(super) (LineCursor and its fields included,
  because mod.rs constructs the cursor); no visibility reductions ride
  inside the movement rung.
- The module-level lint allows are distributed per file: each file carries
  only the allows its lines trigger, proven by remove-and-clippy probes.
- The input-resolution seam stays in fem_reader: ADR 0018's boundary is
  unchanged (intake owns the dispatch, fem_reader owns the FEM format).
- Later rungs build on these modules (the #66 boundary-format cascade
  helper homes in mod.rs); future reviews should not re-litigate the
  concern cut.

## Consequences

- Each concern is readable in isolation; the dispatch loop and the
  post-loop phase sequence stay the single orchestration point in mod.rs.
- No public API change: Rust-level paths are outside the compat surface
  (ADR 0017); the CLI behavior, the capi C ABI and the C++ shim are
  untouched, arbitrated by the corpus gate plus the quality job.
- The normalized line comparison against the pre-split tree shows only
  classified deltas (visibility edits, imports, SPDX headers, mod decls,
  pub use lines, the redistributed lint allows, rustfmt reflows of edited
  signatures); the proof obligation for future rungs continues from the
  split tree.

## Amendment (2027-01-02, issue #132): ring validation moved to AGEDef::ring_problem

The ring-validation function `age_ring_problem` moved out of `age.rs`
into `crates/meshew-io/src/mesh.rs` as the inherent method
`AGEDef::ring_problem` (ADR 0032). The module map and the stable-path
list above describe the split tree as settled by this ADR: `age.rs` no
longer contains `age_ring_problem`, and `mod.rs` no longer re-exports
it. All other entries are unchanged.
