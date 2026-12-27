# ADR 0004: Crate workspace layout and CI pipeline

Status: accepted

## Context

meshew ports the vendored tangle 0.4.30 to idiomatic Rust with byte-identical outputs. ADR 0001 fixes the port strategy and the crate triad, ADR 0002 the compat layer contract, ADR 0003 the parity harness and its job budgets. This ADR fixes the surrounding cargo workspace and the GitHub Actions pipeline that the implementation slices land in. Inputs: ADR 0001 (slice sequence, unsafe policy, local verification on the build server), ADR 0002 (capi owns the C headers and the shim, MinGW-only Windows, capi after CLI parity), ADR 0003 (pinned parity container, oracle build command, budgets, Windows build-and-smoke only), and the femm-qt consumption research (issue #4: the host never invokes the CLI). Decided in the grilling session of issue #9.

## Decision

### Workspace and crates

- Three packages, created incrementally rather than as stubs up front; CI jobs appear with the crates they gate:
  - meshew: the core library (rlib, lib name meshew), created at stage-0 slice 1 (float256 plus the predicates).
  - meshew-cli: the CLI package, binary named meshew, mirroring tangle's switches, created at stage-0 slice 5.
  - meshew-capi: staticlib + cdylib owning capi/include (the byte-identical tangle_c.h mirror, tangle_femm_c.h, tangle_mesh.h) and the tangle_mesh_fem.cpp shim per ADR 0002, created after CLI parity.
- The binary is named meshew, not tangle: no consumer invokes the CLI by name (femm-qt meshes in-process only), the parity harness invokes the candidate by explicit path in an isolated directory, and the compat contract is behavioral, not nominal. Distinct names keep oracle and candidate unambiguous in logs and failure artifacts.
- No cargo features at workspace start; a feature is added only when a concrete consumer demands one.
- Dependencies are std-only across all crates (core::ffi covers the C types in capi); any external dependency arrives through an explicit decision recorded where it is introduced.
- Cargo.lock is committed at the workspace root.

### Toolchain

- rust-toolchain.toml pins an exact stable release; edition 2024; resolver 3; MSRV declared as the pinned version. Toolchain bumps are deliberate standalone PRs: byte identity must not drift with rustc codegen between the build server and CI.
- Edition 2024 over 2021: the pinned toolchain removes the MSRV argument, no consumer toolchain constraint exists (femm-qt consumes the C ABI only), and the #[unsafe(...)] attributes make the capi ffi module's unsafe explicit per item, serving ADR 0001's small, visible, reviewable exception.

### Unsafe policy

- Unchanged from ADR 0001: unsafe_code = "forbid" in meshew and meshew-cli; meshew-capi is the single documented exception, unsafe confined to one ffi module, written with edition 2024 unsafe attributes.

### CI pipeline

- One workflow .github/workflows/ci.yml, created with the first crate.
- Quality job (ubuntu-latest): cargo fmt --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, cargo doc --no-deps with RUSTDOCFLAGS="-D warnings", and reuse lint (the repo carries REUSE.toml).
- Parity job: runs in the pinned Debian 12 container per ADR 0003 (digest-pinned image, GCC 12.2.0, Python 3.11.2, oracle built live from vendor/ with the exact ADR 0003 build command); the full active corpus on every push, no filters; budgets 60 s per case, 180 s thin-gap, 20 min per job.
- Triggers: push to main and pull_request. Concurrency group per ref with cancel-in-progress. timeout-minutes: 10 for quality, 20 for parity.
- Windows job (build-and-smoke only per ADR 0003), specified now, implemented in two steps:
  - With meshew-cli: windows-latest, MSYS2 MinGW-w64 (msys2/setup-msys2), cargo build plus a smoke run of one small fixture asserting exit code 0.
  - With meshew-capi: additionally compile the shim (g++ -std=c++17) and run a C API round-trip on one small fixture.

### Local verification

- Unchanged from ADR 0001: the full corpus runs on the build server before every PR, using the same runner script as CI.

## Considered options

- Binary named tangle (drop-in replacement): rejected, no consumer invokes the CLI by name; distinct names keep oracle and candidate unambiguous in logs and artifacts.
- Core package named meshew-core: rejected, the core is the principal artifact and Rust convention gives the main library the project name.
- Edition 2021: rejected, the pinned toolchain removes the MSRV argument and edition 2024's unsafe attributes serve the capi visibility goal.
- All three crates as stubs at workspace start: rejected, empty crates create CI surface and review noise without gating anything.
- capi as a cargo feature of the core: rejected, capi is a separate crate with its own crate-types and its own unsafe exception.
- External dependencies (for example libc for capi): rejected, std-only keeps the supply-chain and codegen-drift surface minimal against a byte-identity gate.

## Consequences

- Implementation slices land in a workspace whose gates are already defined; stage-0 slice 1 starts with the meshew package only.
- The Windows job and the capi crate arrive later; their design is fixed here so the later tickets execute without further design work.
- Any deviation (new dependency, feature, toolchain bump, CI budget change) is an explicit decision, not routine maintenance.
