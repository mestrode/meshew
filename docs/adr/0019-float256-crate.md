# ADR 0019: float256 in its own unpublished workspace crate

Status: accepted

## Context

ADR 0007 settled "float256, predicates and cpp_sort stay in the meshew
core: they are numerics and algorithm kernels, not interchange formats."
The extended-precision arithmetic has since grown a contract of its own:
word order, truncation, and operation order kept identical to
`vendor/tangle/float256.cpp`, certified by the differential harnesses and
the parity corpus. On 2026-12-30 the maintainer decided to give this
contract its own crate boundary, unpublished, ahead of any second consumer.

## Decision

- New workspace crate `meshew-float256` (lib name `meshew_float256`),
  `publish = false`, zero dependencies, workspace lints,
  `#![forbid(unsafe_code)]`. It contains `Float256` and its private `U256`
  helpers, moved unchanged from `crates/meshew/src/float256.rs` (pure file
  move; amends the ADR 0007 meshew-core contents list).
- Crate-internal layout: `src/lib.rs` (crate root, module declarations, the
  `Float256` re-export), `src/float256.rs` (`Float256` and its C++-mirror
  arithmetic), `src/u256.rs` (the private `U256` mantissa helpers).
- Dependency direction: meshew -> meshew-float256. The meshew crate
  re-exports `Float256`, so the public `meshew::Float256` API and every
  consumer (predicates, differential harnesses, capi) are untouched.
- The float256 unit tests move with the type into
  `crates/meshew-float256/tests/float256.rs`.
- The crate stays unpublished: its semantics are deliberately C++-mirror
  semantics (truncating arithmetic, no division/sqrt/ordering), not a
  general-purpose float library; publication is out of scope.

## Consequences

- Pure restructuring with zero behavior change; the parity corpus stays
  binding for this rung.
- `coverage/baseline.md` is a dated measurement record and is not
  rewritten; future coverage measurements attribute `float256.rs` to the
  new crate.
