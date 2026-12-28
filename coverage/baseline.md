# Coverage Baseline Report

## Metadata

- **Date:** 2026-12-28
- **Base commit:** bc638462466c389f992b9ab3985452817a9ec2c3 (main)
- **Measured code state:** identical to the base commit. This branch changes only files under `coverage/` and `REUSE.toml`; no production logic, parity cases, expected outputs, `vendor/`, or oracle pins are modified. Coverage measurements remain valid across report revisions on this branch.
- **Branch:** coverage/baseline
- **Toolchain:** Rust 1.101.0 (4fe83d837 2026-12-22), LLVM 23.1.8
- **Coverage tools:** cargo-llvm-cov 0.9.4, llvm-cov 23.1.8, llvm-profdata 23.1.8
- **Platform:** Linux x86-64 (the reproduction script derives the llvm-tools path from the rustc host triple; the parity corpus and the `-C target-cpu=x86-64` build flag assume an x86-64 host)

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
| Test coverage | 21 test binaries + CLI unit test | managed by cargo-llvm-cov | managed by cargo-llvm-cov |
| Parity coverage | CLI binary (`meshew`) | one instrumented CLI build | see profile inventory below |

## Profile Inventory (Parity Measurement)

The parity runner (`tests/parity/run_parity.py`) executes each case repetition with both the oracle (C++ tangle, not instrumented) and the candidate (Rust CLI, instrumented).

- **Cases:** 130 unique cases in the manifest
- **Total repetitions:** 133 (128 cases with repeat=1, 1 case with repeat=2, 1 case with repeat=3)
- **Invocations:** 266 = 133 oracle + 133 candidate (runner increments `invocation_count += 2` per repetition)
- **Candidate processes:** 133 (one per repetition, each instrumented via `LLVM_PROFILE_FILE` with a `%m-%p.profraw` pattern; `%p` is the PID, so file names do not collide)
- **Oracle processes:** 133 (C++ binary, NOT instrumented, writes no profile)
- **Observed .profraw files:** 127 of 133 expected

### Profile Loss (Count-Consistent, Not Per-Case Proven)

The parity measurement found **127 .profraw files from 133 candidate processes**; 6 profiles are missing. The parity corpus contains exactly 6 candidate runs that end with `signal 6` (SIGABRT): the CLI optional-value error cases `cli-q-malformed-value`, `cli-a-malformed-value`, `cli-q-overflow`, `cli-a-subnormal`, `cli-C-malformed-value`, and `cli-C-overflow`. A process that dies from SIGABRT does not write its LLVM profile, so the missing count (6) matches the SIGABRT-ending candidate count (6).

**Evidence status:** This is a count-based consistency argument, not a per-case proof. The runner does not record PIDs, so no profraw-file-to-case mapping exists. The attribution "these six specific cases produced no profile" is plausible and consistent, but not individually demonstrated.

**Verifiable inventory method:** `coverage/reproduce.sh` prints the candidate-process count (from `summary.json`), the profraw-file count, and the SIGABRT-ending candidate-run count (parsed from the runner log), and cross-checks the missing-profile count against the SIGABRT count. Any future deviation is reported with the actual numbers rather than a fixed explanation.

**Effect on coverage:** The abort paths in `cli.rs` (lines 32-34, 39-41, 44-46, the three `std::process::abort()` branches of `stodOrAbort`) are executed by the corpus but produce no profile, so they appear as uncovered lines without being measured. Coverage numbers must not be read as evidence about these abort paths in either direction.

## Test Coverage (cargo test --workspace)

Generated with `cargo llvm-cov --workspace --release` (see `coverage/reproduce.sh` for the exact invocation).

| Metric | Covered | Total | Percentage |
|--------|---------|-------|------------|
| Lines | 6,961 | 7,820 | 89.02% |
| Regions | 9,232 | 10,324 | 89.42% |
| Functions | 248 | 255 | 97.25% |
| Branches | N/A | N/A | Not emitted by LLVM 23.1.8 for Rust (BRF:0, BRH:0) |

LCOV summary fields (from coverage/lcov-test.info):
- LF (lines found): 7,820
- LH (lines hit): 6,961
- FNF (functions found): 255
- FNH (functions hit): 248
- BRF (branches found): 0
- BRH (branches hit): 0

Note: `cargo llvm-cov` prints a `warning: 19 functions have mismatched data` for the test run. This is an llvm-cov warning about profile/coverage-mapping mismatches across the merged test binaries; the summary values above are the ones llvm-cov itself reports despite the warning.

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

Generated with llvm-cov from the instrumented CLI binary and the merged .profraw files of the parity corpus (see `coverage/reproduce.sh`).

| Metric | Covered | Total | Percentage |
|--------|---------|-------|------------|
| Lines | 6,809 | 7,682 | 88.64% |
| Regions | 8,948 | 10,068 | 88.88% |
| Functions | 224 | 235 | 95.32% |
| Branches | N/A | N/A | Not emitted (BRF:0, BRH:0) |

LCOV summary fields (from coverage/lcov-parity.info):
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

### Uncovered cli.rs Lines: Measured vs. Unmeasured

The 33 uncovered `cli.rs` lines in the parity LCOV fall into two distinct classes that must not be conflated:

**Unmeasured abort paths (9 lines, no profile written):** lines 32-34, 39-41, 44-46 are the three `std::process::abort()` branches of `stodOrAbort` (out-of-range on the finite path, out-of-range on the non-finite path, and invalid-argument on the parse-failure path). The corpus executes them via the six SIGABRT cases, but aborted processes write no profile, so these lines appear uncovered without being measured.

**Measured but uncovered paths (24 lines, profile written, path never taken by the corpus):**

| Lines | Logic | Why uncovered in the corpus |
|-------|-------|----------------------------|
| 72-73, 75 | `-q` clamp warning and clamping when the requested angle exceeds the termination limit | No corpus case requests a quality angle above the clamp limit |
| 226 | `readNodeFile` failure return (`TANGLE_ERR_PARSE`) | No corpus case feeds an unparseable `.node` file reaching this return |
| 233, 239 | Input summary parts (segments/regions counts) in non-quiet mode | Non-quiet runs in the corpus have empty segments/regions at these points |
| 254-255 | Output-open failure fallback for the dump-poly output (warning + `io::sink()`) | The corpus open-failure case exercises a different writer |
| 329-334 | PSLG write summary message (non-quiet) | Dump-poly runs in the corpus use quiet mode |
| 389-390 | Stamp-file open failure fallback (warning + `io::sink()`) | No corpus case fails the stamp-file open |
| 419-421 | Stamp write summary message (non-quiet) | Stamp runs in the corpus use quiet mode |
| 430, 432, 435, 441 | Output-filename advice parts (`.edge`, `.neigh`, `.poly`, `.tstamp`) in non-quiet mode | The corresponding switch combinations are not used with non-quiet runs |
| 452 | Non-UTF-8 argument conversion fallback in `platformMain` | All corpus arguments are valid UTF-8 |

Only the first class is affected by profile loss. The second class is normal, measured non-coverage: the parity corpus simply never takes these paths.

## LCOV Reconciliation

The LCOV files use repository-relative `SF:` paths (e.g., `crates/meshew/src/delaunay.rs`); no absolute paths remain. Both files were validated with lcov 1.16 (`lcov --summary`) and genhtml 1.16, which parse them cleanly.

### Semantics verified against the LLVM 23.1.8 implementation

The following semantics were checked against the actual LLVM 23.1.8 sources `CoverageExporterLcov.cpp`, `CoverageReport.cpp`, and `CoverageSummaryInfo.cpp` (release/23.x branch), not only against format descriptions:

- **FN/FNDA entries**: `renderFunctions` in `CoverageExporterLcov.cpp` writes one `FN:`/`FNDA:` pair per function record returned by `Coverage.getCoveredFunctions(Filename)`. A function record is one compiled instantiation: the same source function compiled into multiple test binaries yields multiple records with different crate-disambiguator hashes in their mangled names, and each monomorphized generic instantiation is its own record.
- **FNF/FNH**: `renderFunctionSummary` writes these from `FileCoverageSummary.FunctionCoverage`, which `CoverageReport::prepareSingleFileReport` populates with exactly one `addFunction(GroupSummary)` call per element of `Coverage.getInstantiationGroups(Filename)`. FNF therefore counts function instantiation **groups**, not individual records. Per the `InstantiationGroup` implementation, records are grouped by a `LineColPair` (line and column of the function start); within a group, coverage summaries are merged by taking the `max` of each metric, and the file summary then sums one value per group. Empirically, FNF equals the number of distinct function start lines per file in both committed LCOV files (255 test, 235 parity).
- **DA entries**: `renderLineExecutionCounts` writes one `DA:` per line for which the file-level line-coverage statistics (`Coverage.getCoverageForFile`) report `isMapped()`. Each source line appears at most once per file record.
- **LF/LH**: `renderLineSummary` writes these from `FileCoverageSummary.LineCoverage`. Per `CoverageSummaryInfo.cpp`, each function group summary contributes a `LineCoverageInfo` computed from that group's per-function line statistics (`getCoverageForFunction`), and the file summary accumulates these per-group counts. LF is therefore a per-group accumulation, while DA entries are unique file-level mapped lines. The observed LF-minus-DA differences (44 test, 34 parity) are consistent with lines being counted once per enclosing function group and once per nested function record (a closure within its enclosing function), but the exact cause of each individual difference was not proven line-by-line; the grouping and merge mechanics above are the verified statements.

### Reconciling the committed files

| Quantity | Test LCOV | Parity LCOV |
|----------|-----------|--------------|
| FN/FNDA entries (function records) | 759 | 400 |
| FNF (instantiation groups) | 255 | 235 |
| FNH (executed groups) | 248 | 224 |
| DA entries (unique mapped lines) | 7,776 | 7,648 |
| LF (per-group line accumulation) | 7,820 | 7,682 |
| LH (per-group covered accumulation) | 6,961 | 6,809 |

The test file has far more records than groups because every test binary compiles the library separately: the same source function appears once per binary with a different crate hash. The parity file comes from a single binary, so its record/group difference is caused by monomorphized generic instantiations (concentrated in `cpp_sort.rs`: 181 records across 16 start lines).

### LCOV consumer validation (lcov 1.16)

lcov and genhtml (1.16) parse both files without errors. Note that lcov recomputes its summary from the detail records and ignores the FNF/FNH/LF/LH summary fields:

| lcov summary | Test LCOV | Parity LCOV |
|--------------|-----------|--------------|
| lines | 89.0% (6924 of 7776) | 88.6% (6779 of 7648) |
| functions | 54.0% (410 of 759) | 79.0% (316 of 400) |
| branches | no data found | no data found |

The function percentages differ strongly from the llvm-cov report (97.25% / 95.32%) because lcov counts individual FNDA records while llvm-cov counts instantiation groups. Both readings are internally consistent; they answer different questions (per-instantiation execution vs. source-level function coverage). Consumers should be aware which metric they are shown.

### Zero-Hit Function Records (Parity)

The parity LCOV contains 84 FNDA records with count 0:

- 74 in `cpp_sort.rs`: monomorphized instantiations of the generic sort helpers (`adjustHeap`, `heapFallback`, `insertionSort`, `introsortLoop`, `moveMedianToFirst`, `finalInsertionSort`, `unguardedPartition`, `unguardedLinearInsert`, `unguardedInsertionSort`, `unguardedPartitionPivot`, `popHeap`, `makeHeap`, `pushHeap`, `sortHeap`, `cppSortBy`, `cppHeapSortBy`) whose comparator closures originate in `enforceConstraints`, `cleanPSLG`, `buildDelaunay`, and `reorderRcm` - that is, call sites on uncovered paths. These are compiler-generated monomorphizations tied to uncovered callers, not dead source code.
- 10 source-level records: `clean.rs:270` (`cleanPSLG` duplicate-search closure), `cli.rs:452` (`platformMain` non-UTF-8 argument closure), `constraints.rs:279` and `constraints.rs:508` (`enforceConstraints` sort-comparator closures), `delaunay.rs:484` (`buildDelaunay` closure), `float256.rs:31` (`float256::new`, no production caller; see follow-up row 16), `geometry.rs:34` (`cppClamp`), `geometry.rs:44` (`minAngle`), `strtod.rs:220` (`nanPayload`), `strtod.rs:272` (`strtod` closure).

## Uncovered Regions (Follow-up Test Candidates)

Based on the parity coverage (single binary). Every row was checked against the source at the base commit and the uncovered DA lines of `coverage/lcov-parity.info`. R-register references use only the R1-R16 register of `tests/parity/coverage.md`; rows without a defensible register reference say "none".

| # | File | Lines | Function | Uncovered Logic | Output/Status Relevance | CLI Reachable | R-Register | Test Approach | Priority |
|---|------|-------|----------|-----------------|------------------------|---------------|------------|---------------|----------|
| 1 | constraints.rs | 273-303 | `enforceConstraints` | Segment-splitting branch: vertices lying on a segment are collected (273-274), sorted by parameter with a tie-breaking comparator (279), and the segment is split into sub-segments (280-303). The comparator closure at 279 is also a zero-hit record. | High: changes segment topology and PBC partner reset (`pbc_partner: -1`) | Yes | R4 (tie-breaking sort comparator); the splitting logic itself has no direct register | Synthetic PSLG with a vertex exactly on a segment interior, forcing a split; assert sub-segment order and markers | High |
| 2 | delaunay.rs | 124-125, 151, 155-174 | `buildDelaunay` | Point-location walk: dead-triangle reset (124-125), walk termination (151), linear fallback scan for a containing triangle (155-168), skipped-point accounting (173-174) | High: decides which points get triangulated | Yes | none (core triangulation; no dedicated register) | Unit/differential test with near-collinear or duplicate-adjacent points that defeat the walk | High |
| 3 | delaunay.rs | 41-42 | `buildDelaunay` | Empty-input early return (n == 0 clears triangles) | Low: degenerate input | Yes (empty input file) | none | Unit test exists in test coverage (`empty_input_clears_triangles`); a parity-reachable empty-mesh case would be new | Low |
| 4 | refine.rs | 201 | `gridAddSeg` | Early return when the segment length D <= 0 (degenerate segment) | Medium: skips grid registration for degenerate segments | Yes | none | Unit test with a zero-length segment reaching the refiner | Medium |
| 5 | refine.rs | 250, 254 | `gridRemoveSeg` | Bounds guard (si >= segLev.len) and invalid-level guard (sft < 0) | Low: defensive guards | Yes | none | Unit test driving gridRemoveSeg with out-of-range/removed segment indices | Low |
| 6 | refine.rs | 283, 286 | `noteTris` | vertTri resize guard (283) and invalid triangle-index skip (286) | Medium: vertex-triangle adjacency bookkeeping | Yes | none | Unit test calling noteTris with a stale/removed triangle list | Medium |
| 7 | fem_reader.rs | 41, 61, 91-109 | `stripKey`, `parseNums`, `parseInt` | `stripKey` returns empty when a line has no `=` (41); `parseNums` stops when strtod fails mid-list (61); `parseInt` implements C-locale num_get integer parsing with i32 clamping (91-109: empty-stream None, sign-only, clamp to MIN/MAX) | Medium: reader helpers used across FEM parsing; wrong clamping would shift header fields | Yes | R16 (reader semantics), R3 (strtod grammar dependency) | Synthetic FEM files: header line without `=`, truncated numeric lists, integer overflow/underflow values | Medium |
| 8 | pbc.rs | 17, 36-45, 55 | `buildDirectedChain` | Empty-input return (17), start-node search fallback when no degree-1 v0 exists (36-45), visited-segment skip (55) | High: chain construction feeds PBC pair matching; a wrong chain breaks PBC output | Yes | R16 (reader/PBC semantics) | PBC fixtures where the chain start is only findable via the v1 fallback, plus a repeated-segment topology | Medium |
| 9 | strtod.rs | 21, 61, 81, 95, 99, 113, 117, 131-135 | `hexValue`, `parseExponent`, `parseDecimal`, `roundRight`, `hexFloat` | Uppercase hex digit (21); exponent without digits (61); decimal without digits (81); `.5`/`5.` normalization (95, 99); round-to-nearest-even mantissa rounding in `roundRight` (113, 117); `hexFloat` leading-digit normalization (131-135) | Medium: numeric parsing affects every coordinate; rounding differences change output bytes | Yes | R3 (strtod grammar) | Unit tests: `0x1.A` forms, `1e`/`1e+` malformed exponents, `.5`/`5.` mantissas, values that hit the round-up path | Medium |
| 10 | strtod.rs | 220-244 | `nanPayload` | NaN payload parsing (hex/octal/decimal base detection, saturating accumulation) | Medium: `nan(...)` payloads feed float bit patterns | Yes | R3 | Unit tests with `nan(0x10)`, `nan(017)`, `nan(123)`, `nan(nohex)` forms | Low |
| 11 | cli.rs | 32-46 | `stodOrAbort` | The three abort branches (out-of-range twice, invalid-argument once) | Unmeasured: executed by the six SIGABRT corpus cases but no profile is written on abort | Yes (corpus cases exist) | none (R12 covers the Steiner-cap refusal, not general CLI aborts; the abort console text falls under R14, deferred) | To measure these paths, a process-level test harness capturing the abort is needed; line coverage cannot see them | Low |
| 12 | cli.rs | 72-75 | option parsing (`-q` handling) | Clamp warning and clamping when the requested angle exceeds the termination limit | Medium: changes the effective quality angle | Yes | R12 documents the q<=33.8 clamping behavior; the warning text itself is R14 (deferred) | Corpus/unit case requesting `-q40` and asserting the clamped effective angle | Medium |
| 13 | writers.rs | 85-86, 129-130 | `writeEleFile`, `writeEdgeFile` | Output-open failure fallbacks (warning + `io::sink()`); the analogous fallback in other writers is covered | Low: diagnostic fallback; outputs go to a sink | Yes (open-failure is corpus-reachable for other writers) | R15 (openWithRetry timing, deferred) owns the retry policy; the fallback lines have no dedicated register | Extend the open-failure harness to ele/edge outputs | Low |
| 14 | geometry.rs | 34-55 | `cppClamp`, `minAngle` | Both helpers fully unexecuted in the parity corpus; `minAngle` is called from `metric.rs:122` on an uncovered metric path | Medium: quality-angle computation; uncovered means the parity corpus never reaches the calling metric path | Yes (via quality refinement) | none (R9 covers arc discretization, not min-angle) | Find the metric.rs path that calls minAngle (line 122 neighborhood) and build a fixture that reaches it | Medium |
| 15 | clean.rs | 270 | `cleanPSLG` | The closure `|best| i >= best` inside `Option::is_some_and` is never invoked because `best_i` is always `None` at this point in the corpus; the enclosing line is covered | Medium: duplicate-candidate pruning in the duplicate-point search | Yes | R4 (duplicate/tie handling context) | Fixture with multiple duplicate candidates in one grid cell so `best_i` becomes `Some` | Low |
| 16 | float256.rs | 31-36 | `float256::new` | Constructor (positive zero); no production caller, but `tests/float256.rs:13` calls it. Uncovered in parity (no CLI path reaches it). Its test-coverage attribution is unstable across runs (0 hits in the committed measurement, covered in a rerun), consistent with the mismatched-data warning. | Low: no production path | No (parity); Yes (test) | none | If a production caller is never intended, consider removing the constructor in a separate change; this PR does not touch production code | Low |

### writers.rs line 70

`writers.rs:70` (the closing region of the `hasMarkers` branch in `writeNodeFile`) is uncovered while the branch body (lines 68-69) is covered. This is an llvm-cov region-mapping subtlety of the if-continuation, not a missing marker-output test, and it is not listed as a follow-up candidate.

## Limitations

1. **Branch coverage:** Not available. LLVM 23.1.8 with Rust does not emit branch coverage data. BRF:0 and BRH:0 indicate missing branch data, not zero branches or full branch coverage.
2. **Combined coverage:** Not produced by the current method and artifacts. This report does not claim that combined coverage is technically impossible; it states only that the current methodology and artifacts do not produce a combined report.
3. **Profile loss:** 6 of 133 candidate parity executions produced no .profraw file (127 found). The count matches the 6 SIGABRT-ending candidate runs; the per-case attribution is plausible but not individually proven (no PID-to-case mapping). The abort paths in `cli.rs` lines 32-46 are unmeasured.
4. **Monomorphization:** Generic functions produce multiple monomorphized records. Zero-hit records correspond to instantiations whose call sites are on uncovered paths (not dead source code).
5. **Closure coverage:** Some closures are zero-hit because their invoking condition never occurs (e.g., `clean.rs:270`: `is_some_and` short-circuits on `None`). These are real logic gaps, not compiler artifacts.
6. **Coverage vs. parity:** This report measures code coverage, not byte parity. The parity corpus passing does not imply 100% code coverage, and coverage does not prove byte parity.
7. **Instrumented binary:** The coverage-instrumented binary is diagnostic only and produces no parity hashes.
8. **Path coverage:** Line/region coverage does not prove complete path coverage.
9. **Test-run warning and observed run-to-run variance:** `cargo llvm-cov` reports `19 functions have mismatched data` for the test measurement. A fresh reproduction of the test coverage showed a small deviation confined to `float256.rs` (FNH 249 vs. 248, LH 6967 vs. 6961; `float256::new` attributed 0 hits in the committed file but covered in the rerun). This variance is an observed phenomenon; its exact cause is not proven beyond the mismatched-data warning. The parity coverage reproduced identically (FNF/FNH/LF/LH all equal). Test-coverage totals should therefore be read as subject to minor variance; parity totals are stable.
10. **Grouping key:** FNF counts instantiation groups; the grouping uses a `LineColPair` (line and column) per the `InstantiationGroup` implementation, with `max`-merge inside a group and summation over groups. The empirical equality of FNF with distinct function start lines was verified for these two files.
11. **DA-difference cause:** The LF-minus-DA differences are consistent with per-group accumulation over nested function records, but the exact cause of each individual difference was not proven line-by-line.

## Reproduction

`coverage/reproduce.sh` is the canonical reproduction instruction. It is the single source of truth for the exact commands; this report deliberately does not duplicate them, so the script and report cannot drift apart. The script:

- Uses the pinned Rust toolchain (1.101.0) via `cargo +1.101.0` and `rustup run` (never `rustup default`)
- Installs, and pins, cargo-llvm-cov 0.9.4
- Resolves llvm-tools from the toolchain sysroot using the rustc host triple from `rustc -vV`
- Uses `mktemp -d` for all temporary directories
- Converts both LCOV exports to repository-relative `SF:` paths via exact string-prefix replacement (no regex)
- Prints a data-driven profile inventory and cross-checks missing profiles against SIGABRT-ending candidate runs
- Produces `coverage/lcov-test.info` and `coverage/lcov-parity.info` with exit code 0 from a fresh clone

Platform note: the script runs the llvm-tools for the rustc host triple and assumes a Linux host; the parity corpus and the `-C target-cpu=x86-64` instrumentation flag additionally assume x86-64. Portability beyond Linux x86-64 is not claimed.

## Artifacts

- `coverage/lcov-test.info`: Test coverage in LCOV format (relative paths)
- `coverage/lcov-parity.info`: Parity coverage in LCOV format (relative paths)
- `coverage/reproduce.sh`: Canonical reproduction script
- Raw .profraw files, .profdata, instrumented binaries: not committed

## Non-Claims

This report does NOT claim:
- Branch coverage (not measured)
- Complete path coverage (line/region coverage only)
- Byte parity (this is a coverage report, not a parity report)
- Combined test+parity coverage (not produced by the current method)
- Coverage of abort paths (the SIGABRT executions write no profile)
- Per-case proof of the profile-loss attribution (count-consistent only)
- A proven cause for the test-coverage run-to-run variance (observed phenomenon)
- A proven line-level cause for every DA-vs-LF difference (consistent with per-group accumulation)
- Portability of the reproduction script beyond Linux x86-64
