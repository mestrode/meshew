# ADR 0005: MXCSR compatibility boundary

Status: Accepted

## Context

The meshew oracle contract requires byte-identical output, but floating-point behavior also depends on the process MXCSR state. The upstream C++ pipeline guard starts in `runMeshPipeline`, after reader processing. It therefore does not cover the complete Rust call path and does not necessarily restore the host's original word.

An external capi-like prototype exercised the Rust reader, option processing, pipeline, and dump path under default and nondefault MXCSR states. The original prototype gate in issue #23 failed. On 2026-12-28 the maintainer explicitly superseded that issue's R8 condition which had made a failed prototype a blocker for an accepted ADR. This ADR records the replacement contract. It does not retroactively mark the original prototype gate as passed.

## Decision

### Oracle and core boundary

- Normative oracle byte identity applies at the pinned initial x86-64 Default MXCSR state `0x1f80` for both oracle and candidate. The active corpus gate remains the arbiter for its declared coverage.
- `meshew` and `meshew-cli` contain no MXCSR code and retain `unsafe_code = "forbid"`.
- Direct unguarded core calls under nondefault MXCSR are outside the invariance guarantee.
- The CLI assumes a default process MXCSR state.

### Guarded capi boundary

- Later `meshew-capi` owns the guard in its unsafe `ffi` module group, in the `mxcsr` sibling (ADR 0030).
- The guard uses `asm!` with `stmxcsr`/`ldmxcsr`. The pinned state is established at the outermost FFI entry and is active before every Rust floating-point operation, including readers, option processing, and dump formatting.
- The guard restores the exact host word after the last Rust floating-point operation on every return and error path.
- Guarded capi results are intentionally invariant under the tested nondefault states. This is deterministic Rust behavior, not bug-for-bug parity with C++ reader behavior.

### Permanent C1 gate

C1 shall permanently test Default, FTZ, DAZ, FTZ|DAZ, round-down, round-up, round-toward-zero, and round-down|FTZ|DAZ. Every state shall compare the complete dump against the guarded Rust Default result and verify exact host MXCSR restoration. Coverage shall include `wedge-reader` and a reader sticky-flag fixture. Default-state oracle parity remains unchanged.

## Prototype evidence

The original external prototype used `meshew` as a path dependency and kept unsafe code outside this repository in its own `ffi` module. The toolchain was rustc/cargo 1.101.0 on `x86_64-unknown-linux-gnu` with GCC 12.2.0. Rust used release opt-level 3 offline. The C++ oracle used `-O3 -ffp-contract=off -std=c++17 -static`; the Rust host used `-O2 -ffp-contract=off -std=c++17`.

The matrix covered 11 fixtures, eight states, and two hosts: 176 runs. Fixtures were `square`, `clean-duplicates`, `clean-crossing`, `hole-region-quality`, `pbc-success`, `pbc-refusal`, `shift-roundtrip`, `wedge-reader`, `collinear-refusal`, `constraint-refusal`, and `steiner-refusal`. States were Default `0x1f80`, FTZ `0x9f80`, DAZ `0x1fc0`, FTZ|DAZ `0x9fc0`, round-down `0x3f80`, round-up `0x5f80`, round-toward-zero `0x7f80`, and round-down|FTZ|DAZ `0xbfc0`.

The original gate result remains `prototype_ok=false` with exit status 1. Its 104 deviation records comprise:

- 48 C++ host-exit records.
- The corresponding 48 host-restore records.
- Eight complete-dump comparison records.

Six fixtures times eight states changed sticky reader flags before the upstream pipeline guard: `clean-duplicates`, `hole-region-quality`, `pbc-success`, `pbc-refusal`, `shift-roundtrip`, and `wedge-reader`. For example, an initial Default word `0x1f80` became `0x1fa0` in the reader, and the C++ pipeline restored `0x1fa0`, not the original `0x1f80`. This restoration deviation also occurs from the Default initial state. Direct measurements showed `pipeline_after == reader_after` in all 88 C++ runs.

`wedge-reader` produced last-ULP changes in reader-generated arc points 2-9 under round-down, round-up, round-toward-zero, and round-down|FTZ|DAZ. Each state differed both from the C++ Default dump and from the guarded Rust dump, yielding eight dump-comparison records. FTZ and DAZ produced no dump differences; nor did their combination.

All 88 guarded Rust runs restored the exact requested host word and matched the guarded Rust Default dump. This evidences the deterministic Rust boundary above, not C++ reader parity and not a passing result for the original prototype gate.

Evidence SHA-256 values:

- `matrix.json`: `4b5912e2feab09660161ec2a73a6ff6c5372eae6da0667f848ff8835721d309b`
- `report.md`: `2d330d4c3a70f23b64338cf1d4bcb0c7a6f49e8cfc3a41bcf30677832bba3df5`
- `toolchain-and-sha256.txt`: `418293f9b763c15e9bda630de2b13a860cdc8d95af1a55c85c139d48cf33166d`

## Considered options

- Transliterating the upstream guard into `meshew` or `meshew-cli`: rejected because both crates retain `unsafe_code = "forbid"` and the guard belongs to the later capi boundary.
- Claiming bug-for-bug parity with C++ reader behavior under nondefault MXCSR: rejected by the recorded reader restoration and `wedge-reader` evidence.
- Reporting the original prototype gate as passed: rejected. The maintainer superseded its blocking condition, not its failed result.

## Consequences

- Initial sticky-flag states are unproven. The tested initial words did not establish every possible preexisting exception-flag combination.
- Non-x86 targets are unproven.
- 32-bit x86 is unproven.
- Direct unguarded core calls are unproven and remain outside the invariance guarantee.
- C1 must preserve the complete-dump and exact-restoration tests permanently. Default-state oracle parity and the active corpus gate are unchanged.
