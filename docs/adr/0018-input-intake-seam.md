# ADR 0018: One input intake seam for every format

Status: accepted

## Context

The Phase D architecture review of 2026-12-30 (candidate 2) flagged the
input intake knowledge as homeless: which reader reads which file, with
which side outputs and which format flag. `tangle_main`
(crates/meshew-cli/src/lib.rs) owned the extension split, the .poly/FEMM
probe order, the three-way reader dispatch and the n_attribs / n_markers
/ is_fem side channels, and crates/meshew/tests/a3_common/mod.rs
re-implemented the same dispatch twice (`read_reader` and `read_mesh`),
so a new format or a probe-rule change needed three edits and the test
copies could drift silently.

ADR 0017 settled the fill-in-place shape for `read_fem_file`
(filename, &mut Mesh, &mut Options); this rung builds on it.

## Decision

- New module `meshew_io::intake` is the one home of the intake knowledge
  (amends the ADR 0007 meshew-io contents):
  - `InputFormat { Node, Poly, Fem }` names the interchange input
    formats; `as_str` keeps the A3 reader-oracle vocabulary.
  - `resolve_input(input_file, &Options) -> ResolvedInput { input_file,
    base }` owns the filename resolution transliterated from the
    tangle.cpp main(): extension split, .poly probe before the FEMM
    probes, default extension by the pslg switch. Probes stay attribute
    queries.
  - `read_input(filename, &mut Mesh, &mut Options, &mut n_attribs,
    &mut n_markers) -> Result<InputFormat, TangleError>` owns the
    bounded-lock open pre-check (returning the NoFile "Cannot open"
    reason, so the CLI console line stays byte-identical through
    `report_error` at the boundary) and the three-way dispatch, derives
    the format itself (FEMM extension, else pslg switch or .poly
    extension, else node), forces `opts.pslg` on the poly branch, and
    returns the format it read.
- `read_node_file` changes to (filename, &mut Mesh, &mut n_attribs,
  &mut n_markers), filling `mesh.vertices`: all three readers now fill
  the interchange Mesh in place, completing the ADR 0017 shape.
  `read_poly_file` keeps its settled signature.
- The CLI driver and the reader test harness become thin adapters over
  the seam. The harness keeps its case tables as tripwires: the intake's
  derived format must match the table's kind, and the error mapping
  stays NoFile -> status 2, every other reason -> 3, exactly as the
  per-kind pre-check produced before. `ReaderKind` is deleted in favor
  of the re-exported `InputFormat`. The harness's own
  extension-to-format mapping (`a4_common::input_kind`) stays
  deliberately independent of the intake's derivation: a divergence
  between the two must fail the tests, not follow silently.
  (Historical record: the core re-export of `InputFormat` was removed on
  2027-01-01 by the issue #111 API decision, recorded in the ADR 0007
  amendment; the harness uses meshew_io::intake::InputFormat directly.)
- The capi femm path (`femm_inner`) stays on `resolve_fem_input` +
  `read_fem_file`: its contract is FEMM-only with its own error text
  ("Could not find .fem file for: ..."), not the three-format intake.
- Error-path fidelity is binding: every TangleError and console line
  fires at the same point as before (the issue #62 guarantee);
  probe-order behavior is arbitrated by the corpus gate.

## Consequences

- Adding a format or changing a probe rule is one edit behind the seam;
  the CLI and the harness cannot drift apart anymore.
- The compat surface is untouched: CLI behavior is corpus-gated byte
  identity, the capi C ABI and the C++ shim do not change. Rust-level
  signatures are not compat surface (ADR 0017).
- Gates unchanged: full active corpus byte-identical plus the quality
  job (fmt --check, clippy -D warnings, test, doc -D warnings).
