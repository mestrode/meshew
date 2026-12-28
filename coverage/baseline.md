# Coverage Baseline Report

## Metadata

- **Date:** 2026-12-28
- **Commit:** bc638462466c389f992b9ab3985452817a9ec2c3 (main)
- **Branch:** coverage/baseline
- **Toolchain:** Rust 1.101.0 (4fe83d837 2026-12-22), LLVM 23.1.8
- **LLVM Tools:** llvm-cov 23.1.8, llvm-profdata 23.1.8 (from llvm-tools-preview)
- **Platform:** Linux x86-64 (Hetzner cx23, 2 vCPU)

## Measurement Method

Coverage was measured using LLVM source-based code coverage with `-C instrument-coverage`.

### Build

```bash
export RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64"
export CARGO_TARGET_DIR=/tmp/meshew-coverage-target
cargo build --workspace --release
```

### Test Execution

Three separate measurement runs were performed:

1. **Unit/Golden/Differential tests:** `cargo test --workspace --release` with `LLVM_PROFILE_FILE=/tmp/meshew-coverage-target/%m-%p.profraw`
2. **Full parity corpus:** `python3 tests/parity/run_parity.py --work-dir /tmp/meshew-parity-coverage --candidate-binary /tmp/meshew-coverage-target/release/meshew` with `LLVM_PROFILE_FILE=/tmp/meshew-coverage-target/parity-%m-%p.profraw`
3. **Combined:** All 169 .profraw files merged with `llvm-profdata merge -sparse`

### Profile Merging and Reporting

```bash
llvm-profdata merge -sparse /tmp/meshew-coverage-target/*.profraw -o /tmp/meshew-coverage.profdata
llvm-cov report /tmp/meshew-coverage-target/release/meshew -instr-profile=/tmp/meshew-coverage.profdata
llvm-cov export /tmp/meshew-coverage-target/release/meshew -instr-profile=/tmp/meshew-coverage.profdata -format=text > coverage.json
llvm-cov export /tmp/meshew-coverage-target/release/meshew -instr-profile=/tmp/meshew-coverage.profdata -format=lcov > coverage-lcov.info
```

## Test Scope

| Suite | Cases | Invocations | Description |
|-------|-------|-------------|-------------|
| Unit tests | 90 | N/A | Unit, golden, and differential tests via `cargo test --workspace` |
| Parity corpus | 130 | 266 | Full active manifest (92 fixtures, 1 output relation) |
| **Combined** | **220** | **266+** | Merged profile from all sources |

## Overall Coverage

| Metric | Covered | Total | Percentage |
|--------|---------|-------|------------|
| Lines | 6,979 | 7,682 | 90.85% |
| Regions | 9,192 | 10,068 | 91.30% |
| Functions | 228 | 235 | 97.02% |
| Branches | N/A | N/A | Not supported by LLVM 23.1.8 for Rust |

## Per-File Coverage

Sorted by line coverage (lowest first):

| File | Lines | Regions | Functions | Missed Lines |
|------|-------|---------|-----------|--------------|
| delaunay.rs | 66.74% (295/442) | 64.96% (380/585) | 80.00% (4/5) | 147 |
| constraints.rs | 82.09% (559/681) | 80.43% (711/884) | 85.71% (12/14) | 122 |
| pbc.rs | 84.75% (239/282) | 85.76% (289/337) | 100% (3/3) | 43 |
| metric.rs | 88.89% (112/126) | 91.45% (139/152) | 100% (1/1) | 14 |
| fem_reader.rs | 89.76% (920/1025) | 91.72% (1229/1340) | 100% (25/25) | 105 |
| cli.rs | 91.15% (309/339) | 91.33% (453/496) | 87.50% (7/8) | 30 |
| refine.rs | 92.34% (1097/1188) | 93.66% (1493/1594) | 100% (26/26) | 91 |
| geometry.rs | 93.22% (110/118) | 95.63% (197/206) | 100% (8/8) | 8 |
| poly_reader.rs | 93.71% (432/461) | 94.29% (495/525) | 100% (16/16) | 29 |
| file_io.rs | 93.75% (30/32) | 91.43% (32/35) | 100% (3/3) | 2 |
| pipeline.rs | 95.01% (457/481) | 95.70% (578/604) | 100% (8/8) | 24 |
| clean.rs | 95.07% (386/406) | 95.75% (563/588) | 91.67% (11/12) | 20 |
| cpp_sort.rs | 95.18% (217/228) | 95.54% (257/269) | 93.75% (15/16) | 11 |
| insertion.rs | 95.69% (311/325) | 95.93% (424/442) | 100% (3/3) | 14 |
| float256.rs | 96.12% (248/258) | 97.08% (333/343) | 94.74% (18/19) | 10 |
| writers.rs | 96.34% (368/382) | 96.45% (516/535) | 100% (7/7) | 14 |
| regions.rs | 97.35% (110/113) | 97.96% (144/147) | 100% (2/2) | 3 |
| number_format.rs | 97.66% (417/427) | 96.91% (471/486) | 100% (33/33) | 10 |
| strtod.rs | 97.80% (222/227) | 96.49% (302/313) | 100% (14/14) | 5 |
| mesh.rs | 98.55% (68/69) | 98.41% (62/63) | 100% (7/7) | 1 |
| main.rs | 100% (2/2) | 100% (2/2) | 100% (1/1) | 0 |
| predicates.rs | 100% (70/70) | 100% (122/122) | 100% (4/4) | 0 |

## Files with Most Missed Lines

| Rank | File | Missed Lines | Missed Regions | Line Coverage |
|------|------|--------------|----------------|---------------|
| 1 | delaunay.rs | 147 | 205 | 66.74% |
| 2 | constraints.rs | 122 | 173 | 82.09% |
| 3 | fem_reader.rs | 105 | 111 | 89.76% |
| 4 | refine.rs | 91 | 101 | 92.34% |
| 5 | pbc.rs | 43 | 48 | 84.75% |
| 6 | cli.rs | 30 | 43 | 91.15% |
| 7 | poly_reader.rs | 29 | 30 | 93.71% |
| 8 | pipeline.rs | 24 | 26 | 95.01% |
| 9 | clean.rs | 20 | 25 | 95.07% |
| 10 | insertion.rs | 14 | 18 | 95.69% |

## Uncovered Functions

The following functions have 0% coverage (from LCOV FNDA records with 0 calls):

### Real gaps (source-level functions):

1. **clean.rs: `cleanPSLG::s0`** (closure variant, 0 calls)
2. **cli.rs: `platformMain::{}::{{closure}}`** (closure, 0 calls)
3. **constraints.rs: `enforceConstraints::s0`** and **`enforceConstraints::s`** (closure variants, 0 calls)
4. **delaunay.rs: `buildDelaunay::s0::s0`** (closure variant, 0 calls)
5. **float256.rs: `float256::new`** (constructor, 0 calls - may be dead code or only used in tests)

### Compiler-generated (monomorphized generic instantiations):

The majority of uncovered "functions" in cpp_sort.rs are monomorphized copies of generic functions (`adjustHeap`, `heapFallback`, `insertionSort`, `introsortLoop`, `moveMedianToFirst`, `finalInsertionSort`, `unguardedPartition`, `unguardedLinearInsert`, `unguardedInsertionSort`, `unguardedPartitionPivot`, `popHeap`, `makeHeap`, `pushHeap`, `sortHeap`, `cppSortBy`, `cppHeapSortBy`) instantiated for different closure types. These are compiler-generated duplicates of the same source-level generic functions, not independent coverage gaps. The source-level generic functions themselves have coverage through their used instantiations.

## Limitations

1. **Branch coverage:** Not available. LLVM 23.1.8 with Rust does not emit branch coverage data for this build configuration. The report shows 0 branches for all files.
2. **Monomorphization:** Generic functions produce multiple monomorphized copies. Uncovered copies may correspond to type-instantiations not exercised by any test, rather than genuinely dead source code.
3. **Closure coverage:** Some closures show 0% coverage. These may be error-path closures or closures only reachable under specific conditions not covered by the current test corpus.
4. **Parity vs. coverage:** This report measures code coverage, not byte parity. The parity corpus (130 cases, 266 invocations) passing with 100% byte-identical output does not imply 100% code coverage, and vice versa.
5. **Instrumented binary:** The coverage-instrumented binary has different performance characteristics and a different SHA-256 than the release binary. It is used solely for coverage diagnostics.

## Prioritized Follow-up Tests

Based on the coverage gaps, the following areas are candidates for additional tests (in priority order):

### High Priority (output-relevant, CLI-reachable):

1. **delaunay.rs (66.74% line coverage, 147 missed lines):** The Delaunay triangulation core has the largest coverage gap. Additional differential tests with varied geometric configurations (collinear points, near-degenerate triangles, large coordinate ranges) would improve coverage of edge cases.

2. **constraints.rs (82.09% line coverage, 122 missed lines):** The constraint enforcement module has significant uncovered regions. Tests with crossing segments, complex PSLG topologies, and edge-case constraint interactions would help.

3. **pbc.rs (84.75% line coverage, 43 missed lines):** Periodic boundary condition handling has gaps. Additional PBC test cases with different periodicity configurations and edge cases.

4. **fem_reader.rs (89.76% line coverage, 105 missed lines):** FEM file reader has uncovered paths. More varied FEM file formats and edge cases in header parsing.

5. **refine.rs (92.34% line coverage, 91 missed lines):** Quality refinement has gaps. Tests with different quality thresholds and refinement scenarios.

### Medium Priority:

6. **cli.rs (91.15% line coverage, 30 missed lines):** CLI argument parsing has some uncovered paths, particularly in error handling for malformed optional values.

7. **poly_reader.rs (93.71% line coverage, 29 missed lines):** POLY file reader edge cases.

8. **metric.rs (88.89% line coverage, 14 missed lines):** Triangle metric computation edge cases.

### Lower Priority:

9. **Clean-up closures:** Several closure variants in clean.rs and constraints.rs show 0% coverage. These may be error-path or rarely-reached branches.

10. **float256.rs constructor:** The `float256::new` constructor shows 0% coverage, possibly dead code or only used internally.

## Reproduction Commands

```bash
# Setup
rustup toolchain install 1.101.0 --profile minimal --component llvm-tools-preview

export PATH="$HOME/.cargo/bin:$PATH"
export LLVM_PROFDATA="$HOME/.rustup/toolchains/1.101.0-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-profdata"
export LLVM_COV="$HOME/.rustup/toolchains/1.101.0-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-cov"

# Build with coverage
cd repos/meshew
export CARGO_TARGET_DIR=/tmp/meshew-coverage-target
export RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64"
cargo build --workspace --release

# Run tests with coverage
export LLVM_PROFILE_FILE="/tmp/meshew-coverage-target/%m-%p.profraw"
cargo test --workspace --release

# Run parity with coverage
export LLVM_PROFILE_FILE="/tmp/meshew-coverage-target/parity-%m-%p.profraw"
python3 tests/parity/run_parity.py --work-dir /tmp/meshew-parity-coverage --candidate-binary /tmp/meshew-coverage-target/release/meshew

# Merge and report
$LLVM_PROFDATA merge -sparse /tmp/meshew-coverage-target/*.profraw -o /tmp/meshew-coverage.profdata
$LLVM_COV report /tmp/meshew-coverage-target/release/meshew -instr-profile=/tmp/meshew-coverage.profdata
$LLVM_COV export /tmp/meshew-coverage-target/release/meshew -instr-profile=/tmp/meshew-coverage.profdata -format=lcov > coverage/lcov.info
```

## Artifacts

- Raw profiles (.profraw): Not committed (169 files, ~10 MB)
- Merged profile (.profdata): Not committed
- LCOV output: coverage/lcov.info (committed)
- JSON export: Not committed (regenerable from LCOV)
