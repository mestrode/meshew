# tangle 0.4.30 inventory and byte-identity risk map

Research ticket #5 of the meshew wayfinder map (#3). Date: 2026-12-27.

## Pins

- Oracle: meshew `vendor/tangle`, dcm3c/tangle master @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2, tangle 0.4.30 (19 Dec 2026). All `tangle.cpp:line` citations below refer to this vendored snapshot (5983 lines).
- Further inventoried files: `float256.h` (80 lines), `float256.cpp` (706), `tangle_mesh.h` (110), `tangle_c.h` (192), `tangle_c.cpp` (373), `sanity_check.sh` (329), `README.md` (250), `polyformat.txt` (260).
- Method: static source reading with targeted extraction (function index, container/sort/format greps). No compiler was available on the research box, so no empirical rates were measured; upstream's own measured claims are quoted as claims.

## 1. Module and algorithm inventory

### 1.1 File map of tangle.cpp

| Lines | Content |
|---|---|
| 84-160 | `TangleStatus` enum (0-5), `fsPath` (UTF-8 path), `fileExists` (attribute query), `openWithRetry` (lock retry) |
| 161-273 | Constants (`EPS_SCALE`, global `EPS`, `CLOSE_ENOUGH`, `MINANGLE_MAX_VAL`), `Options`, geometry structs (`Point`, `Segment`, `Hole`, `Region`, `Triangle`), predicates `orient2d_xy`/`orient2d`/`inCircle`, `triArea`, `minAngle`, `edgeKey`, `PBCNodePair`/`PBCDef`/`AGEDef`, `Mesh` (`rebuildAdjacency`, `locateTriangle`, `hasEdge`) |
| 502-854 | `buildDelaunay`: Bowyer-Watson with super-triangle, x/y-sorted insertion order, cavity BFS, triangle-slot reuse, orphan-vertex re-insertion |
| 855-1429 | `enforceConstraints`: CDT enforcement (collinear-vertex splitting, ear-clipping cavity retriangulation, crossing-segment cavities) |
| 1430-1503 | `removeHoles`: exterior + explicit-hole flood fills |
| 1504-1545 | `assignRegions`: region flood fill (attributes and area limits) |
| 1546-1834 | `insertPointLawson`: Lawson-flip insertion with exact locate, on-edge split, CCW guard, too-close rejection |
| 1835-1899 | `TriMetricResult` + `triMetric`: angle/area violation metric |
| 1900-3029 | `refineQuality`: size estimation, bucket-queue refinement loop, off-center insertion, segment encroachment index, acute-apex shells, Steiner backstop |
| 3030-3330 | `buildPbcTwinFromCDT`: PBC segment orientation from CDT, directed chains, node twin pairing |
| 3331-3370 | `extractEdges`: deterministic edge emission order |
| 3371-3417 | `TokScan`: whole-file token scanner for .node/.poly |
| 3418-3437 | `readNodeFile` |
| 3438-3679 | `readPolyFile` incl. tangle extensions (arcs, PBC declarations) |
| 3680-3744 | `iPrefix`, `stripKey`, `parseNums`, `ageRingProblem` |
| 3745-4551 | `readFemFile`: .fem/.fee/.feh/.fec reader (header, nodes, segments, arcs, holes, regions, AGE, PBC, options) |
| 4552-4823 | Output formatting helpers + `writeNodeFile`/`writeEleFile`/`writeEdgeFile`/`writeNeighFile`/`writePolyFile`/`writePbcFile` |
| 4824-4883 | `parseOptions` (CLI switches) |
| 4884-5229 | `cleanPSLG`: node merge, degenerate/duplicate segment removal, intersection splitting (spatial grid) |
| 5230-5266 | `printUsage` |
| 5267-5743 | `runMeshPipeline`: shared pipeline, stages 0-9 incl. RCM reordering |
| 5744-5908 | `tangleMain`: CLI body (argument parsing, extension resolution, reader dispatch, -g dump, writers, .tstamp) |
| 5909-5928 | `wmain` (Windows wide argv) / `main` |
| 5929-5983 | `tangle_mesh_fem`: library entry point |

### 1.2 Pipeline stages (runMeshPipeline, tangle.cpp:5267-5743)

0. MXCSR pin to IEEE defaults on x86 only (`TANGLE_HAVE_MXCSR`, :5269-5284); refuse < 3 vertices (:5286-5293); shift all coordinates by the bounding-box center (:5296-5307).
1. Optional `cleanPSLG` for PSLG input: always-on hygiene pass with tol = bbDiag*1e-12, or -C default bbDiag*1e-6 / explicit (:4890-4904, call at :5315); AGE ring re-validation after merging.
2. `buildDelaunay` (:5328).
3. `enforceConstraints` plus up to 10 split rounds: unenforced segments are split at midpoints via `insertPointLawson` into the existing triangulation, full Bowyer-Watson rebuild as fallback; hard failure (no output) if segments remain unenforced (:5332-5412).
4. `removeHoles` (:5415), then `buildPbcTwinFromCDT` (:5418).
5. `assignRegions` when -A or region area limits exist (:5420-5430).
6. `refineQuality` when quality/area limiting is on; failure if the Steiner backstop is hit with violations left (:5433-5436).
7. PBC partner completeness check over segments (:5439-5461).
8. Dead-triangle compaction with neighbor remap; refuse empty mesh (:5463-5496); `extractEdges` when .edge output is requested (:5498).
9. `pbc_pairs` emission from segment partners, deduplicated by ordered set (:5503-5526).
10. Jettison of unused vertices incl. segment/pair/AGE-ring remapping (:5528-5583).
11. RCM reordering + stable counting sort of elements by vertex-index sum, only when `opts.reorder` (:5585-5729).
12. Shift coordinates back (:5731-5733), return `TANGLE_OK` (:5736).

### 1.3 Entry paths

- CLI `tangleMain` (:5744-5908): switches are concatenated from all `-x` args; a full filename with extension is honored; a bare base probes `.poly` first, then `.fem/.fee/.feh/.fec`, defaulting to `.poly` with -p else `.node` (:5760-5775); existence probe distinguishes NO_FILE from PARSE (:5777-5782); reader dispatch by extension/:5784-5799; `-g` writes `<base>_pslg.poly` and exits without meshing (:5815-5840); on pipeline failure no output is written (:5843); output base is `base + ".1"` unless -I (:5845); writers :5846-5851; `-x` writes `<base>.tstamp` with setprecision(15) (:5853-5888). Process exit code = TangleStatus.
- Library `tangle_mesh_fem` (:5929-5983): full FEMM filename honored, bare base probes .fem then .fee/.feh/.fec; `outMesh` cleared on entry; `readFemFile` sets the FEMM option set (below), then `opts.quiet = true`; pipeline; returns status, mesh only on success.
- FEMM option set forced by `readFemFile` (:4528-4541): pslg, clean_pslg, reorder, quality, min_angle = min([MinAngle], 33.8), edges, regions, area_limit, zero_indexed, suppress_iter, jettison, no_poly_out, no_lfs_output. `[Depth]` and `[Precision]` header fields are parsed and ignored (:3809-3811); `[ExtRo]`/`[ExtRi]` are read (:3822-3827) but unused beyond that; `[DoSmartMesh]` drives segment max-side defaults (:4108-4114) and the region default area (:4517-4519).
- C API `tangle_c.h`/`tangle_c.cpp`: experimental plain-C API with its own docs and tests; not used by femm-qt; not inventoried in depth here (input to ticket #7).

### 1.4 Data structures

`Point` (x, y, id, marker, attribs, lfs), `Segment` (v0, v1, marker, lfs, pbc_type, no_split, pbc_side, pbc_partner), `Triangle` (v[3], neighbors[3], region_attrib, region_max_area, marker, generation), `Mesh` (vectors plus `std::map` pbc_twin/pbc_node_type). `tangle_mesh.h` mirrors these for library consumers and must stay definition-identical to tangle.cpp. `Triangle::generation` has a documented benign ABA property on slot reuse (:267-273). `EPS` is a mutable global (:176) set by `buildDelaunay` (:517) and read by later stages.

## 2. float256/float128 semantics

- Representation (`float256.h:14-24`): one IEEE double `hi` (sign, exponent, top 52 mantissa bits) plus `lo[3]` uint64 providing 192 further mantissa bits, ~245 bits total. The lo bits always extend magnitude away from zero: arithmetic truncates, it does not round to nearest. `float128` (hi + one uint64, ~117 bits) exists but is unused in tangle.cpp 0.4.30 (comments only, :287-320).
- Arithmetic (`float256.cpp`): add/sub/mul only, built on u256 helpers (cmp/add/sub/shl/shr/clz, 256x256->512 multiply). Two implementation paths exist: GNUC/Clang `__int128` and a portable 32-bit-piece path for MSVC; both are intended to be bit-identical. Pack/unpack truncates at 245 bits; exponent overflow yields Inf, underflow yields signed zero. Addition aligns the smaller operand by right shift (bits beyond 256 lost; shift >= 256 returns the larger operand) and normalizes cancellation via clz. Multiplication keeps the top 256 bits of the 512-bit product (truncation).
- Predicate structure (tangle.cpp): `orient2d_xy` (:275) and `orient2d` (:296) compute the determinant in double and accept it when `|det| > 6.662e-16 * M^2` with M = max absolute coordinate difference (:281, :303); otherwise they recompute in float256 and return `fdet.hi` only. `inCircle` (:330) uses the 3x3 formulation with filter `1.333e-14 * M^4` (:345) and the same float256 fallback returning `.hi`.
- Honesty bounds (upstream comments, :283-293, :305-325, :347-357): sign exact for difference-exponent spans up to ~139 bits (orient2d); deep-approximate floor ~2^-240 relative; exact zeros are exact because equal real products round identically. inCircle is one level deeper: triple products exceed 245 bits and round, so a mis-sign is only possible below ~2^-240 relative. float128 was demonstrably insufficient (upstream `pred_test.cpp`, not part of the vendored snapshot).
- Fallback rates (upstream claims, not re-measured here): the double filter leaves the float256 fallback at <0.1% of calls, ~1-3% of total runtime on segment-heavy models, ~87 ns extra per fallback (:317-321).
- Rust requirement: a bit-exact float256 module (truncating add/sub/mul, identical pack/unpack), the same filter thresholds, and the same `.hi`-only return. Sign decisions must match in every case, including exact zeros and the deep-approximate region. This module is self-contained and a natural first transliteration candidate with unit tests.

## 3. Divergence-risk register

R1. Two number-formatting families. `.node/.ele/.edge/.neigh/.poly` use `appendG17` = `std::to_chars` shortest round-trip (Ryu) plus a hand-rolled integer formatter, buffered in 1 MiB blocks (:4552-4595); `.pbc` and the `-g` dump use ostream `<<` with `setprecision(17)` defaultfloat, i.e. %.17g semantics (:4707, :5824, byte-equivalence claimed at :4547-4549); `.tstamp` uses `setprecision(15)` (:5879). Rust's `Display` for f64 never switches to scientific notation and `{:e}` formats exponents differently, so neither matches out of the box. Requirement: two dedicated formatters (shortest-round-trip with C++ general-format selection and exponent style; exact %.17g/%.15g) golden-tested against the oracle over the corpus value range.

R2. Locale sensitivity. No `imbue` anywhere: ostream number output, `strtod`/`strtol` input parsing (`TokScan` :3391-3405, `parseNums` :3700-3719) and the `snprintf`/`sscanf` kludge (:4204) are all C-locale-dependent. Requirement: locale-independent parse/format matching C-locale behavior; non-C locales documented as out of scope.

R3. strtod grammar. `strtod` accepts hex floats, `inf`/`nan` and leading whitespace; Rust's `f64::from_str` differs (no hex floats). Requirement: a parser matching strtod for the accepted grammar, or a corpus-guarded subset with the difference documented.

R4. std::sort instability on ties. (a) `buildDelaunay` insertion order sorted by (x, y) (:528): exact duplicate coordinates tie, and which duplicate is inserted versus skipped can change triangle vertex indices. (b) `cleanPSLG` x-sweep sorted by x only (:4915): equal-x nodes within tolerance make the merge representative (remap target) depend on tie order, changing segment endpoints. (c) RCM adjacency sorted by connectivity (:5628): ties are unspecified and change the RCM numbering, hence every output file; the FEMM path always reorders (:4530). (d) AGE ring angle sort by atan2 (:4359-4366): symmetric nodes can tie. Requirement: per sort, either prove ties impossible or outcome-irrelevant on the corpus, or reproduce the reference stdlib's exact tie order; make comparators total only where invariance is proven.

R5. Unordered-container iteration. Audited iterations are benign: `vertSegs` (:2717) only inserts into a set (order-independent outcome), the encroachment index explicitly takes the lowest-numbered hit per cell (:2250-2252), and `crossedSet`/`adjMap`/`enclosed` are ordered `std::set`/`std::map`. No output-relevant unordered iteration was found in the audited regions. Requirement: audit the remaining cavity/encroachment paths before relying on this; prefer ordered structures in the port.

R6. Global mutable EPS (:176, set at :517). Later stages (locateTriangle, minAngle, triMetric, insertPointLawson) read the value set by `buildDelaunay`; anything reading it earlier sees a stale or default value, and library calls share the global (not thread-safe). Requirement: thread the identical value explicitly through the pipeline while preserving read-order semantics.

R7. Coordinate shift round trip (:5296-5307, :5731-5733). Vertices are shifted by the bbox center before meshing and shifted back afterwards; `(x - s) + s` is not bit-identical to `x` in general, so output coordinates of input vertices can differ in the last ULP from the input file. Requirement: reproduce the exact operation sequence; no reorganized arithmetic.

R8. FP environment and contraction. MXCSR is pinned to IEEE defaults during meshing on x86 only (:5269-5284); other architectures are unpinned. The upstream build line is `g++ -O3 -std=c++17 -static ... -lm` (header comment); no fast-math. Requirement: verify the reference build's FMA-contraction behavior and disable contraction in Rust wherever the oracle does not contract; keep the corpus gate as the arbiter.

R9. Arc-discretization FP sequences. Chord points are computed by incremental rotation with accumulated rounding (:3595-3605, :4245-4300); chord counts come from `ceil(arcLength/maxSideLength)` with the periodic pair's count taken from the FIRST arc (:4220-4240); AGE uniform max-side length is rounded through a `snprintf("%.1e")` + `sscanf` round trip (:4203-4204), which changes the value. Requirement: reproduce operation order and the %.1e round trip exactly (C locale).

R10. RCM and element order. Start node = minimum connectivity, lowest index wins (:5631-5633); multiply-connected components restart at the unvisited minimum-connectivity node (:5650-5656); elements are ordered by a stable counting sort on vertex-index sum, ties keeping input order (:5690-5710). Requirement: exact reproduction including the tie behavior of R4(c).

R11. File naming and numbering. Output base `base + ".1"` unless -I (:5845); `-g` writes `<base>_pslg.poly` (:5820); `-x` writes `<base>.tstamp` (:5875); -z shifts all indices including .pbc (:4713-4716); the FEMM path forces zero-indexed, suppressed iteration suffix and no LFS column (:4536-4541). Requirement: exact name and index rules.

R12. Exit codes and refusal behavior. `TangleStatus` 0-5 (:84-95, mirrored in `tangle_mesh.h:95-103`) is returned as the process exit code. Hard refusals that write no output: fewer than 3 points (:5291), unenforced segments after 10 split rounds (:5407), empty mesh (:5493), PBC pairing failures (:5439-5461), refinement stopped at its Steiner limit (:3007-3015), AGE ring problems, unpairable periodic boundaries (reader failure = PARSE). Requirement: identical refusal set and codes; negative fixtures in the corpus must assert them.

R13. Determinism. No `rand`/time/random_device anywhere (grep empty); the .pbc ring sorts are stable bubble sorts replicating FEMM (:4740-4760); the generation-counter ABA is benign by design (:267-273). Requirement: keep serial determinism; no hash-map iteration in output paths.

R14. Console text. cerr diagnostics are advisory for byte parity but functionally load-bearing for femm-qt, which captures lines starting with "Error:" (ticket #4, section 2). Requirement: keep the "Error:" prefixes and reason texts stable on the compat path.

R15. openWithRetry timing (:141-159). Backoff 25..400 ms, 8 attempts, ~1.6 s total; a note line is printed when a retry succeeds. Timing-dependent console output only, no output-file effect. Requirement: reproduce the retry policy on the compat path; not byte-gated.

R16. Reader semantics. .poly with 0 nodes reads the companion .node (:3447-3457); base index detected from the first vertex index (:3459, :3477); optional trailing LFS columns via `lineDouble`; arc angle clamped to [1,180] and maxSegAngle defaulted (:3556-3562); same-marker PBC declarations naming other than exactly two segments or two equal-count arcs are refused (:3646-3665). Requirement: byte-exact parse semantics including refusal trigger conditions.

## 4. Marker encoding (open question from ticket #4, resolved)

- Nodes (.fem/.fee/.feh/.fec), tangle.cpp:3961-3966: `marker = (bmark>0 || conductor>0) ? ((conductor<<16) | (bmark>0 ? bmark+1 : 0)) : 0`. Lower 16 bits = the file's 1-based boundary-property index plus 1; upper 16 bits = the 1-based conductor index. Positive.
- Segments and arcs, :3990-3993 and :4017-4020: `marker = -(int)((conductor<<16) | (bmark>0 ? bmark+1 : 0))`. The same packing, negated.
- Consequence for the host bridges (ticket #4, section 3): fkn's plain decode `bc = marker - 2` yields the 0-based boundary index only when conductor == 0 (upper bits zero); csolv's bit unpack `(marker & 0xffff) - 2` and `(marker >> 16) - 1` reads both fields. Both readings agree on conductor-free models; fkn's plain reading of a conductor-carrying node marker folds the conductor bits into bc. The port must emit this exact packing. Ticket #4's grep for `<< 16` missed it; the packing is at :3964, :3991, :4018.
- PBC/AGE grouping derives `bdryIdx = (-marker) - 2` from the negative segment/arc marker (:4161-4163, :4428-4431), which assumes conductor == 0 on periodic and AGE boundaries.

## 5. Consequences for the map

- Ticket #6 (port strategy): transliteration must preserve FP operation order, sort tie behavior and both formatter families; float256 is a self-contained bit-exact module and a natural first rung with predicate unit tests.
- Ticket #7 (C ABI): the marker packing in section 4 is the encoding the C ABI must carry; the `tangle_mesh.h` mirror must match tangle.cpp definition-identically.
- Ticket #8 (parity harness): the corpus must include duplicate-coordinate points, equal-x node clusters within clean tolerance, equal-connectivity RCM ties, conductor-carrying .fee/.feh/.fec models, AGE and PBC models, and the negative/refusal fixtures; golden files must cover both formatter families (.node/.ele via to_chars, .pbc and -g via %.17g, .tstamp via setprecision(15)); locale and FMA-contraction checks belong in CI.
- Open empirical item: the float256 fallback rates and the `pred_test.cpp` cases are upstream claims; `pred_test.cpp` is not in the vendored snapshot and should be recreated during the port.

## Sources

dcm3c/tangle @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2 (vendored in meshew `vendor/tangle`):
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/tangle.cpp
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/float256.h
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/float256.cpp
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/tangle_mesh.h
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/tangle_c.h
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/README.md
