# ADR 0001: Port strategy - staged transliteration, corpus-gated idiomatization

Status: accepted

## Context

meshew ports the vendored tangle 0.4.30 (vendor/tangle @ 8d6adc3) to idiomatic Rust with byte-identical outputs. Byte identity is a permanent, serial property of the port. This ADR fixes how the port proceeds: a literal stage 0, then a fixed ladder of idiomatization rungs, each gated by the byte-parity corpus. Inputs are the tangle inventory and the divergence-risk register R1-R16 (issue #5, docs/research/2026-12-27-tangle-inventory.md on branch research/tangle-inventory).

## Decision

### Stage 0: mechanical transliteration

- One Rust function per C++ function. Names derive from the C++ originals. The module split mirrors the inventory line map of tangle.cpp. No algorithmic reorganization, no renames: stage 0 exists to be diffable against vendor/tangle @ 8d6adc3.
- The global mutable EPS (R6) is carried as a field of a pipeline-state struct from day one, preserving the exact set/read sequence (set in buildDelaunay, read by the later stages). No unsafe is introduced for this.
- Slices, one PR each, in fixed order: (1) float256 plus the predicates orient2d/inCircle, (2) both number-formatter families, (3) the readers (.node/.poly/.fem/.fee/.feh/.fec), (4) pipeline stages 0-12, (5) the CLI entry.
- The interim gate per slice is unit and golden tests. The full corpus gate becomes binding at stage-0 completion and stays binding from then on.
- Stage 0 targets the CLI path only. It covers all of tangle.cpp except tangle_mesh_fem; the FEMM option set is corpus-covered through .feh/.fee fixtures. tangle_mesh_fem, the capi crate and the C++ shim follow after parity, designed in their own tickets.
- unsafe_code = "forbid" holds in the core and cli crates. The capi crate is the single documented exception: unsafe is confined to the ffi module group (the facade plus its private siblings, ADR 0030), because a C ABI cannot be written without it.

### Verification workflow

- The local corpus run happens on the build server before every PR, using the same runner script as CI (runner design is owned by the parity-harness ticket). CI runs the full corpus on every push.
- float256 and the predicates are tested differentially against a live-compiled C++ micro-harness (float256.cpp plus a small driver): recreated pred_test.cpp cases plus random vectors. The oracle is built live in the parity job anyway; the same mechanism protects against toolchain drift.
- Byte parity covers all output files (.node/.ele/.edge/.neigh/.poly/.pbc), exit codes and refusal behavior. Console text is advisory, except the "Error:" lines the host captures.

### Idiomatization rungs

A fixed ladder, one rung = one PR, each corpus-gated:

- R1 Error flow: Result-based taxonomy mirroring TangleStatus; the "Error:" reason texts stay stable.
- R2 Module boundaries: the pipeline stages become modules, the tangle.cpp monolith dissolves.
- R3 Types and ownership: ids, bounds, container idioms. BTreeMap/BTreeSet and stable sorts stay, because ordering carries output.
- R4 Naming and API polish: free core names; upstream names live only in the compat layer.

### Idiomatic end state

Three parts:

1. Permanent byte-identity invariants, never idiomatized: FP operation order (including the coordinate-shift round trip R7 and the %.1e round trip R9), sort tie behavior (R4), ordered containers, stable sorts, both formatter families (R1), the strtod-compatible parser (R3), serial execution only.
2. Idiomatic means: clippy -D warnings clean, no unsafe in the core, Result-based error flow, stage modules, free core names, and R1-R16 cross-references documented at the divergence-critical spots.
3. Permission rule: any transformation is allowed as long as the corpus stays byte-identical. The corpus is the only arbiter.

## Considered options

- Idiomatic Rust from day one: rejected, it destroys diffability against the C++ source, which is the primary divergence control in stage 0.
- Workspace-wide unsafe_code = "forbid": rejected, the capi crate cannot comply; the exception is kept small, visible and reviewable instead.
- Ad-hoc rung selection: rejected, a fixed ladder keeps every rung reviewable as one PR with one theme.

## Consequences

- Stage 0 deliberately produces non-idiomatic Rust. That is the point, not a defect.
- Serial determinism is permanent; multi-threaded meshing is out of scope for this port.
