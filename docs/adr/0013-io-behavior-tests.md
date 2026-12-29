# ADR 0013: meshew-io behavior tests live in the io crate

Status: accepted

## Context

The Phase D architecture review (issue #55, docs/implementation-steps.md)
listed meshew-io test locality as a candidate and deferred it: the io crate
had no tests of its own (its behavior tests lived in
crates/meshew/tests), but the friction was mild because the workspace
suite runs as one, and ADR 0007 had deliberately settled where the seam
pins live. The maintainer direction of 2026-12-29: meshew-io standalone
publication is planned for the long future, and the move is cheap now, so
the candidate is done in this phase.

## Decision

- The four self-contained behavior tests move into
  crates/meshew-io/tests: readers.rs, writers_a5.rs, number_format.rs,
  strtod.rs. They use temp-dir fixtures and import only meshew-io items,
  now via the io crate's existing module paths
  (meshew_io::writers::..., meshew_io::number_format::...,
  meshew_io::strtod_impl::strtod). No new flat re-exports are added to the
  io lib for the tests.
- The golden/differential a2/a3 suites stay with the core test tree: they
  share the a2/a3_common oracle harness, the committed golden vectors,
  and CARGO_MANIFEST_DIR-relative paths; relocating the C++ differential
  infrastructure belongs to the future standalone rung.
- The seam pins stay exactly where ADR 0007 placed them
  (crates/meshew/tests/seam_pin.rs and
  crates/meshew-cli/tests/seam_pin.rs); this ADR does not amend ADR 0007.

## Consequences

- meshew-io is verifiable through its own interface for the reader,
  writer, formatter and parser behavior; the crate keeps zero
  dependencies and no unsafe.
- The meshew crate's test tree keeps the pipeline, differential, golden
  and pin suites.
- The corpus and quality gates stay binding; this rung moves tests only,
  with no production code change.
