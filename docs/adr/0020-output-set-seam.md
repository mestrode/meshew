# ADR 0020: One output-set seam for every output

Status: accepted

## Context

The Phase D architecture review of 2026-12-30 (candidate 3) flagged the
output-set policy as homeless: which of the seven output files exist under
which options, the out_base naming (base plus ".1" unless suppress_iter),
the derived flags (has_markers = n_markers > 0 || opts.pslg), and the
console summary lines all lived in tangle_main's tail
(crates/meshew-cli/src/lib.rs), and two test consumers re-derived the
policy: crates/meshew/tests/differential_a5.rs (hand-copied writer call
sequence) and crates/meshew-cli/tests/seam_pin.rs (per-writer pins
re-deriving call and flag policy). A future output file meant three edits.

ADR 0018 settled the mirror image for the input side (`meshew_io::intake`).

## Decision

- New module `meshew_io::outputs` is the one home of the output-set
  policy (amends the ADR 0007 meshew-io contents):
  - `write_outputs(base, &Mesh, &Options, n_attribs, n_markers) ->
    OutputSet` transliterates the output tail of the vendor main(): the
    out_base naming, the seven-file policy (.node/.ele always; .edge,
    .neigh, .poly, .pbc, .tstamp option-gated), the derived flags, and
    the console lines (Stamp, Wrote), the latter gated on !quiet.
    `OutputSet` is a typed struct: node/ele always carry the written
    filename, the conditional outputs are `Option<String>`.
  - `write_pslg_dump(base, &Mesh, &Options) -> String` transliterates the
    -g dump branch: the {base}_pslg.poly filename, the write, and its
    console line; the CLI keeps the Fem-format check and the early
    return.
- The eight write_* functions and the open_output seam (issue #52) stay
  untouched behind the module. Writers are nonfatal by design (the
  writers_a5 pin output_open_failure_is_nonfatal_and_writes_nothing);
  neither entry point returns a Result, no new error paths exist.
- The transliterated .pbc asymmetry is preserved verbatim: the file is
  written when pbc_pairs OR age_defs is non-empty, the Wrote line lists
  .pbc only when pbc_pairs is non-empty. The console line is therefore
  not derivable from the written set alone; the module owns both
  policies side by side.
- Console-line ownership deliberately differs from the ADR 0018
  precedent (the intake's error line stayed at the CLI boundary via
  report_error): the summary lines report exactly what the module
  wrote, so locality demands they live where the writes happen. Fact on
  record: the corpus parity runner never compares stderr (the logs are
  captured outside the snapshot root), so the Wrote/Stamp lines were
  pinned nowhere; a process-level stderr pin in cli_process.rs (one
  successful non-quiet run, oracle vs candidate byte-for-byte) closes
  that gap.
- tangle_main's tail and -g branch become thin adapters.
- Test consumers: differential_a5 stays a direct writer-byte
  differential (driving it through the option-gated module would change
  what it tests). The seam_pin per-writer pins stay deliberately
  independent tripwires (the ADR 0018 harness pattern); a new module pin
  drives write_outputs on the meshed upstream fixture against the
  writers-upstream-myExample manifest, and an option-matrix
  characterization pins the policy table (suppress_iter, -P, stamp
  naming, pbc condition).

## Consequences

- Adding an output file or changing a naming rule is one edit behind the
  seam; the CLI and the pins cannot drift apart silently.
- The compat surface is untouched: CLI behavior is corpus-gated byte
  identity, the capi C ABI and the C++ shim do not change. Rust-level
  signatures are not compat surface (ADR 0017).
- Gates unchanged: full active corpus byte-identical plus the quality
  job (fmt --check, clippy -D warnings, test, doc -D warnings).
