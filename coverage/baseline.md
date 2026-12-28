# Coverage Baseline Report

## Metadata

- **Date:** 2026-12-28
- **Base commit:** bc638462466c389f992b9ab3985452817a9ec2c3 (main)
- **Branch:** coverage/baseline
- **Toolchain:** Rust 1.101.0 (4fe83d837 2026-12-22), LLVM 23.1.8
- **Coverage tools:** cargo-llvm-cov 0.9.4, llvm-cov 23.1.8, llvm-profdata 23.1.8
- **Platform:** Linux x86-64

## Measurement Methodology

### Critical Correction

The previous version of this report merged 169 .profraw files from multiple test binaries and the CLI binary, then evaluated them with llvm-cov using only the CLI binary object file. This was **technically invalid** because:

- Each binary (test binaries and CLI) has its own coverage mapping with different function/region IDs
- The `meshew` library is compiled separately into each binary
- Merging profiles from different binaries and using a single object file produces incorrect coverage data

### Corrected Approach

Coverage is now measured as **separate, independent reports**:

1. **Test coverage** (`cargo test --workspace`): Measured with `cargo llvm-cov` which correctly handles all test binaries and their object files.
2. **Parity coverage** (full parity corpus): Measured with llvm-cov using the CLI binary and its corresponding profiles.
3. **Combined coverage**: **Not available.** Test binaries and the CLI binary have different coverage mappings. A reliable combined report cannot be produced with the current artifacts.

### Object Files and Profiles

| Measurement | Binaries | Object Files | Profiles |
|-------------|----------|--------------|----------|
| Test coverage | 21 test binaries + CLI unit test | `target/llvm-cov-target/release/build/*/out/*` | Managed by cargo-llvm-cov |
| Parity coverage | CLI binary (`meshew`) | `target/llvm-cov-parity/release/meshew` | 127 .profraw files from parity invocations |

## Test Coverage (cargo test --workspace)

Generated with: `cargo llvm-cov --workspace --release`

| Metric | Covered | Total | Percentage |
|--------|---------|-------|------------|
| Lines | 6,961 | 7,820 | 89.02% |
| Regions | 9,232 | 10,324 | 89.42% |
| Functions | 248 | 255 | 97.25% |
| Branches | N/A | N/A | Not emitted by LLVM 23.1.8 for Rust (BRF:0, BRH:0) |

LCOV summary (from coverage/lcov-test.info):
- LF (lines found): 7,820
- LH (lines hit): 6,961
- FNF (functions found): 255
- FNH (functions hit): 248
- BRF (branches found): 0
- BRH (branches hit): 0

### Per-File Coverage (Test)

| File | Lines | Regions | Functions |
|------|-------|---------|-----------|
| predicates.rs | 100% (70/70) | 100% (122/122) | 100% (4/4) |
| mesh.rs | 98.55% (68/69) | 98.41% (62/63) | 100% (7/7) |
| strtod.rs | 97.80% (222/227) | 96.49% (302/313) | 100% (14/14) |
| number_format.rs | 97.66% (417/427) | 96.91% (471/486) | 100% (33/33) |
| regions.rs | 95.58% (108/113) | 96.60% (142/147) | 100% (2/2) |
| insertion.rs | 95.69% (311/325) | 95.93% (424/442) | 100% (3/3) |
| float256.rs | 96.12% (248/258) | 97.08% (333/343) | 94.74% (18/19) |
| writers.rs | 94.50% (361/382) | 94.39% (505/535) | 100% (7/7) |
| cpp_sort.rs | 99.22% (256/258) | 99.14% (344/347) | 96.30% (26/27) |
| clean.rs | 93.10% (378/406) | 93.71% (551/588) | 91.67% (11/12) |
| pipeline.rs | 86.49% (416/481) | 87.42% (528/604) | 100% (8/8) |
| poly_reader.rs | 93.71% (432/461) | 94.29% (495/525) | 100% (16/16) |
| file_io.rs | 93.75% (30/32) | 91.43% (32/35) | 100% (3/3) |
| geometry.rs | 95.12% (156/164) | 96.93% (284/293) | 100% (11/11) |
| refine.rs | 89.39% (1,062/1,188) | 90.21% (1,438/1,594) | 100% (26/26) |
| cli.rs | 80.83% (274/339) | 80.24% (398/496) | 87.50% (7/8) |
| fem_reader.rs | 86.44% (886/1,025) | 89.03% (1,193/1,340) | 100% (25/25) |
| metric.rs | 88.89% (112/126) | 91.45% (139/152) | 100% (1/1) |
| pbc.rs | 84.40% (238/282) | 85.46% (288/337) | 100% (3/3) |
| constraints.rs | 81.79% (557/681) | 80.09% (708/884) | 85.71% (12/14) |
| delaunay.rs | 70.83% (357/504) | 69.67% (471/676) | 90.91% (10/11) |
| main.rs | 100% (2/2) | 100% (2/2) | 100% (1/1) |

## Parity Coverage (Full Corpus, CLI Binary)

Generated with: llvm-cov using `target/llvm-cov-parity/release/meshew` and 127 merged .profraw files from 266 parity invocations.

| Metric | Covered | Total | Percentage |
|--------|---------|-------|------------|
| Lines | 6,809 | 7,682 | 88.64% |
| Regions | 8,948 | 10,068 | 88.88% |
| Functions | 224 | 235 | 95.32% |
| Branches | N/A | N/A | Not emitted (BRF:0, BRH:0) |

LCOV summary (from coverage/lcov-parity.info):
- LF (lines found): 7,682
- LH (lines hit): 6,809
- FNF (functions found): 235
- FNH (functions hit): 224
- BRF (branches found): 0
- BRH (branches hit): 0

### Per-File Coverage (Parity)

| File | Lines | Regions | Functions |
|------|-------|---------|-----------|
| predicates.rs | 100% (70/70) | 100% (122/122) | 100% (4/4) |
| mesh.rs | 98.55% (68/69) | 98.41% (62/63) | 100% (7/7) |
| strtod.rs | 74.89% (170/227) | 72.84% (228/313) | 85.71% (12/14) |
| number_format.rs | 94.15% (402/427) | 92.18% (448/486) | 100% (33/33) |
| regions.rs | 96.46% (109/113) | 97.28% (143/147) | 100% (2/2) |
| insertion.rs | 94.46% (307/325) | 95.02% (420/442) | 100% (3/3) |
| float256.rs | 93.41% (241/258) | 93.29% (320/343) | 94.74% (18/19) |
| writers.rs | 92.15% (352/382) | 92.52% (495/535) | 100% (7/7) |
| cpp_sort.rs | 95.18% (217/228) | 95.54% (257/269) | 93.75% (15/16) |
| clean.rs | 95.07% (386/406) | 95.75% (563/588) | 91.67% (11/12) |
| pipeline.rs | 94.80% (456/481) | 95.53% (577/604) | 100% (8/8) |
| poly_reader.rs | 93.71% (432/461) | 94.29% (495/525) | 100% (16/16) |
| file_io.rs | 93.75% (30/32) | 91.43% (32/35) | 100% (3/3) |
| geometry.rs | 79.66% (94/118) | 74.27% (153/206) | 75.00% (6/8) |
| refine.rs | 90.74% (1,078/1,188) | 92.47% (1,474/1,594) | 100% (26/26) |
| cli.rs | 90.27% (306/339) | 90.52% (449/496) | 87.50% (7/8) |
| fem_reader.rs | 89.66% (919/1,025) | 91.64% (1,228/1,340) | 100% (25/25) |
| metric.rs | 84.92% (107/126) | 84.21% (128/152) | 100% (1/1) |
| pbc.rs | 84.75% (239/282) | 85.76% (289/337) | 100% (3/3) |
| constraints.rs | 77.68% (529/681) | 77.26% (683/884) | 85.71% (12/14) |
| delaunay.rs | 66.74% (295/442) | 64.96% (380/585) | 80.00% (4/5) |
| main.rs | 100% (2/2) | 100% (2/2) | 100% (1/1) |

## LCOV Reconciliation

The LCOV files use repository-relative paths (e.g., `crates/meshew/src/delaunay.rs`) compatible with VS-Code coverage extensions.

### Why FNF (255) differs from the report's function count

The test coverage LCOV contains 255 function entries because it includes entries from **multiple compilation units**: each test binary compiles the `meshew` library separately, creating duplicate function entries with different crate hashes (e.g., `_RNvNtCsju4rpe7lwVE_` vs `_RNvCshCKbtsZAXkl_`). These are the same source-level functions compiled into different binaries.

The parity coverage LCOV contains 235 function entries because it comes from a single binary (the CLI), which has a single compilation unit for the `meshew` library.

### Why DA sums differ from LF/LH

The DA (line data) entries in LCOV may include lines from multiple compilation units. When the same source line appears in multiple binaries, it may appear multiple times in the LCOV file. The LF/LH summary counts are computed per-compilation-unit and then summed, which can differ from a naive count of DA entries.

### Monomorphization and Closures

Many "uncovered functions" in the LCOV are **monomorphized generic instantiations**. For example, `cpp_sort.rs` contains generic functions (`adjustHeap`, `heapFallback`, `insertionSort`, etc.) that are instantiated for different closure types. Each instantiation gets a unique mangled name. Uncovered instantiations correspond to type combinations not exercised by the test corpus, not to dead source code.

Real source-level gaps (functions with 0 hits in the parity coverage):
- `clean.rs:270`: `cleanPSLG::s0` (closure variant)
- `cli.rs:452`: `platformMain::{{closure}}`
- `constraints.rs:279,508`: `enforceConstraints::s`, `enforceConstraints::s0` (closures)
- `delaunay.rs:484`: `buildDelaunay::s0::s0` (closure)
- `float256.rs:31`: `float256::new` (constructor, possibly dead code)
- `geometry.rs:34,44`: `cppClamp`, `minAngle`
- `strtod.rs:220,272`: `nanPayload`, `strtod::s_`

## Uncovered Regions (Follow-up Test Candidates)

Based on the parity coverage (single binary, cleanest measurement):

| # | File | Lines | Function/Region | Logic Type | Output Relevance | CLI Reachable | R-Register | Test Approach | Priority |
|---|------|-------|-----------------|------------|------------------|---------------|------------|---------------|----------|
| 1 | constraints.rs | 279-303, 307-308 | `enforceConstraints` closures | Constraint enforcement edge cases | High (affects mesh validity) | Yes | R4, R12 | Synthetic PSLG with crossing segments requiring constraint enforcement | High |
| 2 | delaunay.rs | 155-164, 166-168, 173-174 | `buildDelaunay` inner loop | Delaunay triangulation edge cases | High (core meshing algorithm) | Yes | R4, R9 | Differential test with near-collinear point sets | High |
| 3 | delaunay.rs | 124-125, 151 | `buildDelaunay` setup | Initialization and super-triangle handling | High | Yes | R4 | Unit test with minimal input geometries | High |
| 4 | refine.rs | 201, 250, 254 | `Refiner::run` quality loop | Quality refinement decisions | High (affects output mesh quality) | Yes (`-q` switch) | R9, R12 | Tests with various `-q` angles and thin geometries | Medium |
| 5 | fem_reader.rs | 41, 61, 91-109 | FEM header parsing | Header keyword handling | Medium (input parsing) | Yes | R3, R16 | Synthetic FEM files with varied headers | Medium |
| 6 | pbc.rs | 36-41, 45, 55 | `buildPbcTwinFromCDT` | Periodic boundary condition matching | High (affects PBC output) | Yes | R9, R16 | PBC fixtures with complex periodic topologies | Medium |
| 7 | strtod.rs | 21, 61, 81-135 | `strtod` special values | NaN/inf/hex parsing | Medium (numeric parsing) | Yes | R3 | Unit tests for strtod edge cases | Medium |
| 8 | cli.rs | 32-46, 72-75 | `stodOrAbort`, option parsing | CLI error handling | Low (error paths) | Yes | R12 | CLI tests with malformed optional values | Low |
| 9 | writers.rs | 70, 85-86, 129-130 | Writer functions | Output formatting edge cases | High (output bytes) | Yes | R1, R11 | Golden tests with varied mesh configurations | Low |
| 10 | geometry.rs | 34-55 | `cppClamp`, `minAngle` | Geometry helper functions | Medium | Yes | R9 | Unit tests for geometry helpers | Low |

### Compiler-Generated Artifacts (Not Real Gaps)

The following are monomorphized generic instantiations, not source-level gaps:
- `cpp_sort.rs`: ~60 uncovered entries are generic sort function instantiations (`adjustHeap`, `heapFallback`, `insertionSort`, `introsortLoop`, `moveMedianToFirst`, `finalInsertionSort`, `unguardedPartition`, `unguardedLinearInsert`, `unguardedInsertionSort`, `unguardedPartitionPivot`, `popHeap`, `makeHeap`, `pushHeap`, `sortHeap`, `cppSortBy`, `cppHeapSortBy`) for different closure types

These correspond to type combinations not exercised by the current test corpus. They do not represent dead code.

## Limitations

1. **Branch coverage:** Not available. LLVM 23.1.8 with Rust does not emit branch coverage data. BRF:0 and BRH:0 in LCOV indicate missing branch data, not zero branches or full branch coverage.
2. **Combined coverage:** Not available. Test binaries and the CLI binary have different coverage mappings. A reliable combined report cannot be produced.
3. **Monomorphization:** Generic functions produce multiple monomorphized copies. Uncovered copies may correspond to type instantiations not exercised by tests.
4. **Closure coverage:** Some closures show 0% coverage. These may be error-path closures or closures only reachable under specific conditions.
5. **Coverage vs. parity:** This report measures code coverage, not byte parity. The parity corpus passing does not imply 100% code coverage.
6. **Instrumented binary:** The coverage-instrumented binary is diagnostic only and produces no parity hashes.

## Reproduction

See `coverage/reproduce.sh` for a portable script that works from a fresh clone.

Key commands:

```bash
# Test coverage
cargo llvm-cov --workspace --release --lcov --output-path coverage/lcov-test.info

# Parity coverage
cargo install cargo-llvm-cov --locked  # if not already installed
export CARGO_TARGET_DIR=target/llvm-cov-parity
export RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64"
cargo build --release -p meshew-cli
export LLVM_PROFILE_FILE="target/llvm-cov-parity/%m-%p.profraw"
python3 tests/parity/run_parity.py --work-dir target/parity-cov-work --candidate-binary target/llvm-cov-parity/release/meshew
# ... (see reproduce.sh for full commands)
```

## Artifacts

- `coverage/lcov-test.info`: Test coverage in LCOV format (relative paths)
- `coverage/lcov-parity.info`: Parity coverage in LCOV format (relative paths)
- `coverage/reproduce.sh`: Reproduction script
- Raw .profraw files, .profdata, instrumented binaries: Not committed
