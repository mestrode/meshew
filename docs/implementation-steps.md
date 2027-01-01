# Implementation steps

Binding sequence for the meshew port, fixed in the map-completion review (issue #10, map #3). Derived from ADR 0001 (port strategy), ADR 0002 (compat layer contract), ADR 0003 (byte-parity harness), ADR 0004 (workspace and CI), and ADR 0006 (synthetic coverage). Implementation happens outside the wayfinder map, in separate steps; this document is the handoff. Any deviation is an explicit decision, not routine maintenance.

## Phase A: stage 0 transliteration

Five slices, one PR each, in fixed order. Interim gate per slice: unit and golden tests plus the quality job (fmt --check, clippy -D warnings, test, doc -D warnings). The full corpus gate becomes binding at A5 and stays binding from then on. Stage 0 targets the CLI path only.

- A1 float256 + predicates (orient2d/inCircle). Creates the meshew package and .github/workflows/ci.yml (quality job). Exit gate: unit/golden tests green; differential test against a live-compiled C++ micro-harness (float256.cpp plus a small driver: recreated pred_test.cpp cases and random vectors); quality job green.
- A2 number formatters, both families. Exit gate: golden tests byte-identical; numeric synthetic cases (R1/R3/R9) green. R2 remains an accepted non-C-locale limitation and R8 belongs to C1 under ADR 0005.
- A3 readers (.node/.poly/.fem/.fee/.feh/.fec). Exit gate: active reader synthetic cases (R11/R12/R16) green; unit/golden tests green. The CLI-reachable Steiner-cap gap remains explicit in `tests/parity/coverage.md`.
- A4 pipeline stages 0-12. Exit gate: interim unit/golden tests green.
- A5 CLI entry. Creates meshew-cli (binary meshew), the parity job and Windows smoke step 1. Exit gate: full active manifest byte-identical in a local build-server run with the CI runner script and in CI. Milestone: CLI parity; from here the corpus gate is binding permanently.

## Phase B: idiomatization rungs

Fixed ladder, one rung = one PR, each gated on the full active corpus byte-identical plus the quality job:

- R1 error flow: Result-based taxonomy mirroring TangleStatus; the "Error:" reason texts stay stable.
- R2 module boundaries: the pipeline stages become modules, the tangle.cpp monolith dissolves.
- R3 types and ownership: ids, bounds, container idioms; BTreeMap/BTreeSet and stable sorts stay, because ordering carries output (lookup-only exceptions recorded in ADR 0028).
- R4 naming and API polish: free core names; upstream names live only in the compat layer.

## Phase C: compat surface (after CLI parity)

- C1 meshew-capi: staticlib + cdylib owning capi/include (byte-identical tangle_c.h mirror, tangle_femm_c.h) per ADR 0002; unsafe confined to one ffi module. Exit gate: upstream tangle_c_test.c and test_tangle_c.py compile and run unmodified; Windows smoke step 2 (shim compile + C API round-trip on one small fixture); compat-only "Error:" text and open-retry behavior verified (R14/R15); corpus still green. The MXCSR exit gate per ADR 0005 requires permanent tests for Default (0x1f80), FTZ (0x9f80), DAZ (0x1fc0), FTZ|DAZ (0x9fc0), round-down (0x3f80), round-up (0x5f80), round-toward-zero (0x7f80), and round-down|FTZ|DAZ (0xbfc0). Every state shall compare the complete dump for invariance against the guarded Rust Default result and verify exact host MXCSR restoration on every return and error path. Coverage shall include wedge-reader and a reader sticky-flag fixture. Default-state oracle parity remains unchanged, and the active corpus gate remains the arbiter.
- C2 C++ shim: tangle_mesh.h + tangle_mesh_fem.cpp per ADR 0002. Exit gate: femm-qt sources compile and link unmodified; behavioral round-trip on one small fixture; docs/compat-femm-qt.md build instructions verified.

## Phase D: architecture improvement

One large refactoring run driven by the skill improve-codebase-architecture: scan the codebase for deepening opportunities, present them as a report, then grill through and implement the picked one. Binding gate on every PR: full active corpus byte-identical plus the quality job; the compat surface (CLI, capi, C++ shim) stays stable.

## Phase E: performance

Fog until byte parity is green end to end. Gate definition (oracle, machine, bands, serial-vs-MT) is deferred; no ticket exists yet.

## Standing policies

Settled in the map-completion review (issue #10):

- Upstream drift: the compat target is the vendored tangle 0.4.30 @ 8d6adc3 permanently. Any newer upstream release triggers an explicit re-baselining decision (re-vendor, new oracle pin, fresh parity evidence, new ADR), never automatic adoption.
- Publish and versioning: crates stay unpublished (no crates.io). femm-qt pins an exact meshew git tag. The tag numbering scheme is decided when the capi phase approaches.
- Synthetic coverage: issue #14 tracks risk-mapped synthetic coverage under ADR 0006, not exact-file sourcing. Parity claims stay limited to active manifest coverage and `tests/parity/coverage.md`. The R5 and R12 dispositions and the C1/C2 deferrals for R8/R14/R15 remain explicit; no exact legacy or complete historical-battery claim is made.
