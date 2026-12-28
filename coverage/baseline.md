# Coverage Baseline Report

## Metadata

- **Date:** 2026-12-28
- **Base commit:** bc638462466c389f992b9ab3985452817a9ec2c3 (main)
- **Head commit:** 754c4125b9755cba8921097fc7d82ba8976d53a1 (coverage/baseline)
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
3. **Combined coverage**: **Not produced by the current method.** Test binaries and the CLI binary have different coverage mappings in the current artifacts. A reliable combined report cannot be produced with the artifacts and commands described here. This is a statement about the current toolchain and methodology, not a claim of technical impossibility.

### Object Files and Profiles

| Measurement | Binaries | Object Files | Profiles |
|-------------|----------|--------------|----------|
| Test coverage | 21 test binaries + CLI unit test | `target/llvm-cov-target/release/build/*/out/*` | Managed by cargo-llvm-cov |
| Parity coverage | CLI binary (`meshew`) | `target/llvm-cov-parity/release/meshew` | See profile inventory below |

## Profile Inventory (Parity Measurement)

The parity runner (`tests/parity/run_parity.py`) executes each case with both the oracle (C++ tangle, not instrumented) and the candidate (Rust CLI, instrumented).

- **Cases:** 130 unique cases in the manifest
- **Total repetitions:** 133 (128 cases with repeat=1, 1 case with repeat=2, 1 case with repeat=3)
- **Invocations:** 266 = 133 oracle + 133 candidate (runner increments `invocation_count += 2` per repetition)
- **Candidate processes:** 133 (one per repetition, each instrumented)
- **Oracle processes:** 133 (one per repetition, C++ binary, NOT instrumented, writes no profile)
- **Expected .profraw files:** 133 (one per candidate process, using `%m-%p.profraw` pattern where `%p` is the PID)

### Profile Loss (Confirmed)

The parity measurement found **127 .profraw files from 133 candidate processes**. The 6 missing profiles are confirmed to be CLI error-path cases that abort with SIGABRT (signal 6):

| Case | Candidate Status | Effect on Coverage |
|------|-----------------|-------------------|
| cli-q-malformed-value | signal 6 (SIGABRT) | No profile; abort path not covered |
| cli-a-malformed-value | signal 6 (SIGABRT) | No profile; abort path not covered |
| cli-q-overflow | signal 6 (SIGABRT) | No profile; abort path not covered |
| cli-a-subnormal | signal 6 (SIGABRT) | No profile; abort path not covered |
| cli-C-malformed-value | signal 6 (SIGABRT) | No profile; abort path not covered |
| cli-C-overflow | signal 6 (SIGABRT) | No profile; abort path not covered |

These are all CLI optional-value parsing error paths in cli.rs. When the candidate process aborts via SIGABRT, the LLVM profile is not written. The coverage data does NOT include these abort paths. The uncovered lines in cli.rs (33 lines) correspond to these error-handling paths.

**Limitation:** Coverage numbers must not be interpreted as complete evidence for abort/crash paths. The reproduce.sh script includes a profile inventory check that reports missing profiles explicitly.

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

Generated with: llvm-cov using the CLI binary and merged .profraw files from the parity corpus.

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

The LCOV files use repository-relative paths (e.g., `crates/meshew/src/delaunay.rs`) compatible with VS-Code coverage extensions. All `SF:` entries are relative; no absolute paths remain.

### FN/FNDA Entries vs FNF/FNH Summary

The LCOV format distinguishes between individual function records and summary fields:

- **FN:&lt;line&gt;,&lt;mangled_name&gt;**: Defines a function at a source line. Each monomorphized instance or compilation unit produces its own FN entry with a unique mangled name.
- **FNDA:&lt;count&gt;,&lt;mangled_name&gt;**: Execution count for a specific FN entry.
- **FNF:&lt;n&gt;**: Total number of **unique source locations** (file:line pairs) where functions are defined.
- **FNH:&lt;n&gt;**: Number of unique source locations where at least one function instance was executed.

#### Test LCOV: 759 FN entries, FNF:255

The test coverage LCOV contains 759 FN entries but only 255 unique (file, line) pairs. This is because **multiple test binaries** each compile the `meshew` library separately, producing different crate hashes in the mangled names (e.g., `_RNvCshCKbtsZAXkl_` vs `_RNvCsbTMZJ36Bakv_`). The same source-level function appears as multiple FN entries with different mangled names but the same line number. FNF:255 counts unique source locations, not individual mangled instances.

Example from `crates/meshew-cli/src/main.rs`:
- FN:6,_RNvCshCKbtsZAXkl_6meshew4main
- FN:6,_RNvCsbTMZJ36Bakv_6meshew4main
- FNF:1 (one unique source location: line 6)

#### Parity LCOV: 400 FN entries, FNF:235

The parity coverage LCOV comes from a **single binary** (the CLI), so there are no duplicate compilation units. However, it still contains 400 FN entries vs 235 unique (file, line) pairs. The difference is caused by **monomorphized generic instantiations**: generic functions (e.g., in `cpp_sort.rs`) are instantiated for different closure/type combinations, each producing a unique mangled name at the same source line.

Example from `crates/meshew/src/cpp_sort.rs` (parity):
- 181 FN entries across only 16 unique source lines
- Each generic sort function (`adjustHeap`, `insertionSort`, etc.) is instantiated for multiple comparator types
- FNF counts unique source lines, not monomorphized instances

#### Verification

The FNF values match the count of unique (file, line) pairs in both LCOV files:
- Test: 255 unique (file, line) pairs = FNF:255
- Parity: 235 unique (file, line) pairs = FNF:235

There is **no discrepancy** between FNF and the reported function counts. The FN/FNDA entry counts (759 test, 400 parity) are higher because they count individual mangled instances, while FNF/FNH count unique source locations.

### DA Entries vs LF/LH Summary

The DA (line data) entries and LF/LH summary fields measure the same thing at different granularity:

- **DA:&lt;line&gt;,&lt;count&gt;**: Line-level execution count for a specific source line.
- **LF:&lt;n&gt;**: Total number of lines found (with coverage mapping) in the file.
- **LH:&lt;n&gt;**: Number of lines hit (execution count > 0).

Small differences between DA entry counts and LF values (2-8 lines per file) are **format/export artifacts** of llvm-cov's LCOV export. Specifically:

- LF counts lines that llvm-cov identifies as having coverage mapping, including lines that may only have region/branch mapping without a corresponding DA entry.
- DA entries are emitted only for lines with explicit line-level coverage data.
- The difference is consistent across both test and parity LCOV for the same files (e.g., clean.rs: LF=406, DA=399 in both), confirming it is a deterministic export behavior, not a measurement error.

Affected files (parity): clean.rs (diff 7), constraints.rs (diff 5), delaunay.rs (diff 3), fem_reader.rs (diff 3), number_format.rs (diff 5), pipeline.rs (diff 2), poly_reader.rs (diff 3), refine.rs (diff 4), strtod.rs (diff 2).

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

Based on the parity coverage (single binary, cleanest measurement). Each entry verified against source code at the base commit.

| # | File | Lines | Function | Uncovered Logic | Output Relevance | CLI Reachable | R-Register | Test Approach | Priority |
|---|------|-------|----------|-----------------|------------------|---------------|------------|---------------|----------|
| 1 | constraints.rs | 273-303 | `enforceConstraints` closures | Constraint enforcement edge cases (segment intersection, blocking logic) | High (affects mesh validity) | Yes | R4, R12 | Synthetic PSLG with crossing segments requiring constraint enforcement | High |
| 2 | delaunay.rs | 124-125, 151, 155-164, 166-168, 173-174 | `buildDelaunay` inner loop | Delaunay triangulation edge cases (point location, triangle walking) | High (core meshing algorithm) | Yes | R4, R9 | Differential test with near-collinear point sets | High |
| 3 | delaunay.rs | 41-42 | `buildDelaunay` early return | Empty mesh handling (n==0) | Low (degenerate input) | Yes | R4 | Unit test with empty vertex list | Medium |
| 4 | refine.rs | 201 | `gridAddSeg` early return | Degenerate segment rejection (D <= 0) | Medium (affects grid indexing) | Yes | R9 | Test with zero-length or duplicate segments | Medium |
| 5 | refine.rs | 250, 254 | `gridRemoveSeg` early returns | Bounds check (si >= len) and invalid level (sft < 0) | Low (defensive programming) | Yes | R9 | Unit test with out-of-bounds segment indices | Low |
| 6 | refine.rs | 283, 286 | `rebuildLevels` / triangle validation | Triangle index bounds checking | Medium (affects mesh integrity) | Yes | R9, R12 | Test with invalid triangle references | Medium |
| 7 | fem_reader.rs | 41, 61, 91-109 | FEM header parsing | Header keyword handling and parsing edge cases | Medium (input parsing) | Yes | R3, R16 | Synthetic FEM files with varied headers | Medium |
| 8 | pbc.rs | 17, 36-45, 55 | `buildDirectedChain` | Chain building: empty input, start node search, visited segment skip | High (affects PBC output) | Yes | R9, R16 | PBC fixtures with complex periodic topologies (no degree-1 nodes, cycles) | Medium |
| 9 | strtod.rs | 21, 61, 81, 95, 99, 113-135 | `hexValue`, `parseExponent`, `parseDecimal` | Hex digit parsing, exponent parsing edge cases, decimal normalization | Medium (numeric parsing) | Yes | R3 | Unit tests for strtod edge cases (hex floats, exponents, malformed input) | Medium |
| 10 | strtod.rs | 220-244 | `nanPayload` | NaN payload parsing (hex/octal/decimal) | Medium (numeric parsing) | Yes | R3 | Unit tests for NaN with various payload formats | Low |
| 11 | cli.rs | 32-46, 72-75 | `stodOrAbort`, option parsing | CLI error handling for malformed optional values | Low (error paths) | Yes | R12 | CLI tests with malformed optional values | Low |
| 12 | writers.rs | 70, 85-86, 129-130 | Writer functions | Output formatting edge cases | High (output bytes) | Yes | R1, R11 | Golden tests with varied mesh configurations | Low |
| 13 | geometry.rs | 34-55 | `cppClamp`, `minAngle` | Geometry helper functions | Medium | Yes | R9 | Unit tests for geometry helpers | Low |
| 14 | clean.rs | 270 | `cleanPSLG::s0` closure | Cleanup closure variant | Medium | Yes | R4 | Test with specific cleanup scenarios triggering this closure | Low |
| 15 | float256.rs | 31 | `float256::new` | Constructor (possibly dead code) | Low | No direct CLI path | None | Code audit to determine if dead code; remove if unused | Low |

### Compiler-Generated Artifacts (Not Real Gaps)

The following are monomorphized generic instantiations, not source-level gaps:
- `cpp_sort.rs`: ~165 uncovered FN entries (181 total - 16 unique lines) are generic sort function instantiations (`adjustHeap`, `heapFallback`, `insertionSort`, `introsortLoop`, `moveMedianToFirst`, `finalInsertionSort`, `unguardedPartition`, `unguardedLinearInsert`, `unguardedInsertionSort`, `unguardedPartitionPivot`, `popHeap`, `makeHeap`, `pushHeap`, `sortHeap`, `cppSortBy`, `cppHeapSortBy`) for different closure types

These correspond to type combinations not exercised by the current test corpus. They do not represent dead code.

## Limitations

1. **Branch coverage:** Not available. LLVM 23.1.8 with Rust does not emit branch coverage data. BRF:0 and BRH:0 in LCOV indicate missing branch data, not zero branches or full branch coverage.
2. **Combined coverage:** Not produced by the current method and artifacts. Test binaries and the CLI binary have different coverage mappings. This report does not claim that combined coverage is technically impossible; it states only that the current methodology and artifacts do not produce a combined report.
3. **Profile loss:** 6 of 133 candidate parity executions produced no .profraw file (127 found vs 133 expected). All 6 are CLI error-path cases that abort with SIGABRT (signal 6): cli-q-malformed-value, cli-a-malformed-value, cli-q-overflow, cli-a-subnormal, cli-C-malformed-value, cli-C-overflow. Coverage for these abort paths is NOT measured. The reproduce.sh script includes a profile inventory check.
4. **Monomorphization:** Generic functions produce multiple monomorphized copies. Uncovered copies may correspond to type instantiations not exercised by tests.
5. **Closure coverage:** Some closures show 0% coverage. These may be error-path closures or closures only reachable under specific conditions.
6. **Coverage vs. parity:** This report measures code coverage, not byte parity. The parity corpus passing does not imply 100% code coverage.
7. **Instrumented binary:** The coverage-instrumented binary is diagnostic only and produces no parity hashes.
8. **Path coverage:** Line/region coverage does not prove complete path coverage. Some execution paths may remain untested despite high line coverage.

## Reproduction

See `coverage/reproduce.sh` for a portable script that works from a fresh clone. The script:

- Uses the pinned Rust toolchain (1.101.0) via `cargo +1.101.0` (no `rustup default`)
- Pins cargo-llvm-cov to version 0.9.4
- Resolves llvm-tools from the toolchain sysroot (no hardcoded paths)
- Uses `mktemp` for temporary directories
- Converts LCOV paths to repository-relative using a working sed command
- Includes a profile inventory check

Key commands:

```bash
# Test coverage
cargo +1.101.0 llvm-cov --workspace --release --lcov --output-path coverage/lcov-test.info

# Parity coverage
CARGO_TARGET_DIR=$(mktemp -d)/llvm-cov-parity \
RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64" \
cargo +1.101.0 build --release -p meshew-cli

LLVM_PROFILE_FILE="${CARGO_TARGET_DIR}/%m-%p.profraw" \
python3 tests/parity/run_parity.py \
    --work-dir $(mktemp -d)/parity-cov-work \
    --candidate-binary "${CARGO_TARGET_DIR}/release/meshew"

# Merge and export (see reproduce.sh for full commands)
```

## Artifacts

- `coverage/lcov-test.info`: Test coverage in LCOV format (relative paths)
- `coverage/lcov-parity.info`: Parity coverage in LCOV format (relative paths)
- `coverage/reproduce.sh`: Reproduction script
- Raw .profraw files, .profdata, instrumented binaries: Not committed

## Non-Claims

This report does NOT claim:
- Branch coverage (not measured)
- Complete path coverage (line/region coverage only)
- Byte parity (this is a coverage report, not a parity report)
- Combined test+parity coverage (not produced by current method)
- Coverage of abort/crash/timeout paths (6 candidate executions produced no profile)