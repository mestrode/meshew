# How femm-qt consumes tangle: compat requirements and fixture sourcing

Research ticket #4 of the meshew wayfinder map (#3). Date: 2026-12-27.

## Pins

- femm-qt: dcm3c/femm-qt main @ 7314bf9077b65bee1932a04d924cc545c377f754. All femm-qt file:line citations below refer to this commit.
- Oracle: meshew vendor/tangle, dcm3c/tangle master @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2, tangle 0.4.30. Citations marked vendor: refer to this snapshot.
- Version drift: femm-qt's tangle/tangle.cpp is version 0.4.28 (tangle/tangle.cpp:11), the vendored oracle is 0.4.30. tangle_mesh.h, float256.cpp and float256.h are byte-identical between the two trees (diff -q empty); tangle.cpp differs. The compat header surface is stable across the two versions.

## 1. Call sites

| # | Location | Invocation | Semantics relied on |
|---|----------|-----------|---------------------|
| 1 | libfemm/script_callbacks.cpp:262-290 (meshWithReason) | in-process tangle_mesh_fem(full, tmesh) at :269 | Swaps the process-global std::cerr buffer, captures the mesher's diagnostics, extracts the text from the first "Error:" line as the user-facing reason |
| 2 | libfemm/script_callbacks.cpp:292-380 (createMeshForDocument) | same call, via meshWithReason | Saves the document first; passes the FULL absolute filename with extension, backslashes replaced by '/' (:303-307); maps return codes 2/3/4 to user text, "Mesher failed (error %d)[: reason]" (:331-333); on success returns tmesh.vertices.size() as the node count (:341) and pushes vertices.x/y, triangles.v[0..2], triangles.region_attrib (:357-372, region_attrib at :367) to the GUI mesh callback |
| 3 | libfemm/script_callbacks.cpp:473 (analyzeDocument) | solver as a separate process; re-meshes on failure | Runs the solver with the extension-stripped base; on solver exit 12/13 re-invokes meshWithReason on the full file (:645) to harvest the mesher's reason for the error message |
| 4 | libfemm/py_editor_common.h:266-273; gui/mainwindow.cpp:1322-1342 | scripting bindings mi_/ei_/hi_/ci_createmesh and the GUI menu | createMeshForDocument called at py_editor_common.h:270; failure thrown as runtime_error carrying the message; node count returned as FEMM 4.2 returned it; GUI shows "Mesh error: ..." |
| 5 | solvers/fkn/main.cpp:61-101 | tangle_mesh_and_load(PathName, Doc) at :92 | Magnetics solver process. First tries mesh reuse from the previous solution (LoadMesh/LoadPrev incl. [AgeRings] re-pairing); on failure falls back to remeshing. PathName is the base WITHOUT extension. Exit codes 10/11/12/13/2 mapped from the return (:94-101). "Cuthill-McKee renumbering is now done by tangle at mesh time" (:133) |
| 6 | solvers/fkn/load_tangle_mesh.cpp:206-214 | tangle_mesh_fem(inputBase + ".fem", tmesh) at :211 | Appends .fem itself; propagates TangleStatus so main can exit-code it |
| 7 | solvers/belasolv/main.cpp:58-65 | tangle_mesh_fem(PathName + ".fee", tmesh) | Exit mapping 11 (no file) / 12 (parse) / 13 (mesh) |
| 8 | solvers/hsolv/main.cpp:29-33 | tangle_mesh_fem(PathName + ".feh", tmesh) | Same mapping |
| 9 | solvers/csolv/main.cpp:29-33 | tangle_mesh_fem(PathName + ".fec", tmesh) | Same mapping |

All four solvers are separate processes; each links tangle_lib and compiles its own load_tangle_mesh.cpp bridge (CMakeLists.txt:382, 399, 407, 415). The csolv and belasolv bridges are byte-identical; hsolv's differs only in doc type and unit scale; fkn's differs (AGE handling, simpler marker decode, mu initialization).

There are no other call sites. No CLI invocation of a tangle binary exists anywhere in femm-qt, and the host never passes command-line switches: all meshing options come from the input file header ([MinAngle], [DoSmartMesh], [Depth], [Precision]; example testing/age_sector.fem:1-8).

## 2. inputBase and error contract (what the compat surface must reproduce)

From vendor tangle.cpp:5929-5990 (0.4.30) and the host comments:

- Full filename honored: a name ending .fem/.fee/.feh/.fec is used as-is, no strip-and-reguess (vendor tangle.cpp:5937-5945). The host relies on this at script_callbacks.cpp:303-307 and in every solver main.
- Bare base: probes .fem, then .fee, .feh, .fec by existence query (vendor tangle.cpp:5946-5953). The probe is an attribute query, not an open, so a lock-held file still resolves (vendor tangle.cpp:125-131). No match: cerr "Could not find .fem file for: <base>" and TANGLE_ERR_NO_FILE (2).
- outMesh is cleared on entry; any non-zero return means an empty mesh, never a stale one (vendor tangle.cpp:5931-5935; tangle/tangle_mesh.h:105-107).
- readFemFile failure returns TANGLE_ERR_PARSE (3); the runMeshPipeline return code is propagated (4 = meshing failure) (vendor tangle.cpp:5960-5976).
- Library mode sets opts.quiet = true (vendor tangle.cpp:5966). TANGLE_AS_LIBRARY compiles out the CLI main/wmain (vendor tangle.cpp:5739 and 5923; femm-qt CMakeLists.txt:346).
- Open retry: openWithRetry rides out transient exclusive locks (OneDrive, antivirus): backoff 25..400 ms, 8 attempts, about 1.6 s total; with mustExist a genuinely missing file fails immediately (vendor tangle.cpp:133-160). The host's error text for code 3 describes this retry behavior (script_callbacks.cpp:323-327).
- Error reasons are printed to std::cerr as lines starting with "Error:"; the host captures and reformats them (script_callbacks.cpp:262-290). Console text is therefore functionally load-bearing for the host's user-facing messages, even though it is not byte-gated for parity.
- TangleStatus is 0..5 (tangle/tangle_mesh.h:95-103); the host uses 0/2/3/4.

## 3. Mesh fields actually read downstream

| Field | Read by | Encoding relied on |
|-------|---------|--------------------|
| vertices[].x / .y | all bridges and the GUI | Scaled by per-solver unit tables: fkn c[] = {2.54, 0.1, 1, 100, 0.00254, 1e-4} (fkn/load_tangle_mesh.cpp:32-33), csolv mm {25.4, 1, 10, 1000, 0.0254, 0.001}, hsolv meters |
| vertices[].marker | all bridges | Node BC/conductor. fkn decodes plain: bc = marker > 1 ? marker - 2 : -1 (fkn/load_tangle_mesh.cpp:38-40). csolv/belasolv/hsolv decode bit-packed: bc = (marker & 0xffff) - 2, InConductor = (marker >> 16) - 1 (csolv/load_tangle_mesh.cpp:41-48). See the open question below |
| vertices[].id / .attribs / .lfs | none | Not read by any host code |
| triangles[].v[0..2] | all bridges and the GUI | 0-based indices into vertices |
| triangles[].region_attrib | all bridges and the GUI | 1-based block-label index (k+1). Bridges compute lbl = region_attrib - 1 with default-label fallback and a -2 "no material" sentinel (fkn/load_tangle_mesh.cpp:127-135; csolv/load_tangle_mesh.cpp:78-86); the GUI re-encodes it for greying, rebuilding the block-label order without <No Mesh> holes (script_callbacks.cpp:357-372) |
| triangles[].neighbors / .region_max_area / .marker / .generation | none | Not read |
| segments[].v0 / .v1 / .marker | all bridges | Edge BC assignment; only negative markers are BCs (fkn/load_tangle_mesh.cpp:182; csolv/load_tangle_mesh.cpp:131). fkn decodes bc = -(marker + 2); csolv decodes the negative bit-packed form and also assigns conductors to the endpoint nodes |
| segments[].lfs / .pbc_type / .no_split / .pbc_side / .pbc_partner | none | Not read by host bridges |
| edges[] (pair<int,int>) | all bridges | Iterated to match mesh edges against segment markers for BC assignment (fkn/load_tangle_mesh.cpp:185-203). edge_boundary is not read |
| pbc_pairs[].node_a / .node_b / .type | all bridges | Copied to the solver CCommonPoint x/y/t (fkn/load_tangle_mesh.cpp:54-60) |
| age_defs[] | fkn bridge | name, format, innerAngle, outerAngle, ri, ro, totalArcLength, cx, cy, n, innerNodes, outerNodes (fkn/load_tangle_mesh.cpp:63-110). Ring node indices must be valid into vertices and both ring sizes must equal n; the host checks and refuses otherwise (:88-96). The rings are persisted to the .ans [AgeRings] section and re-paired at a new rotor angle on transient mesh reuse (femmedoccore.cpp:558-617, BuildAgeRing at :1489; contract documented in femmedoccore.h:97-103) |
| holes, regions, pbc_twin, pbc_node_type, pbc_defs, edge_boundary, Mesh methods rebuildAdjacency / locateTriangle / hasEdge | none | Grep over solvers/, libfemm/, gui/ returns no reader outside tangle/ itself (tangle/tangle_mesh.h:72-89) |

Ordering is load-bearing: RCM renumbering is done by tangle at mesh time (all four solver mains, e.g. fkn/main.cpp:133), the solvers derive bandwidth and matrix sizes from the meshed numbering, and fkn's transient fallback relies on tangle being deterministic for identical geometry (fkn/main.cpp:61-68).

Open question for ticket #5 (inventory): the exact marker encoding readFemFile emits per physics. fkn's bridge assumes a plain (bc+2) node marker and -(bc+2) segment marker; csolv's bridge assumes 16-bit-packed conductor/bc fields; no <<16 packing exists anywhere in vendor tangle.cpp (grep for 0xffff, << 16, >> 16). Both bridges work against femm-qt's 0.4.28 today, so the emitted encoding must satisfy both readings on the models each solver actually sees. The port must pin the real encoding per input kind before the C ABI is fixed.

## 4. Build integration

- C++17, required (CMakeLists.txt:11-12).
- tangle_lib: STATIC library from tangle/tangle.cpp + tangle/float256.cpp (CMakeLists.txt:341-344); PUBLIC include directory tangle/ (:345); PRIVATE define TANGLE_AS_LIBRARY (:346) removing the CLI entry point; private warning flags -Wall -Wno-unused-variable -Wno-sign-compare -Wno-write-strings (:347-349). No femm_common dependency.
- Solvers: add_solver() links tangle_lib + femm_common (CMakeLists.txt:352-364) and compiles each solver's load_tangle_mesh.cpp (:382, 399, 407, 415).
- libfemm (GUI and headless engine) links tangle_lib PUBLIC (libfemm/CMakeLists.txt:47): in-process meshing via script_callbacks.cpp.
- Windows: win_build.bat builds with Qt 6 MinGW and MinGW gcc/g++ through CMake + Ninja (win_build.bat:3, 30-48, 74-75). No MSVC toolchain path exists for tangle; the MSVC mentions in CMakeLists.txt:51, 583 and libfemm/CMakeLists.txt:74 are comments about other components. Linux, macOS and FreeBSD build through the CMake scripts (linux_build.sh, macos_build.sh, freebsd_build.sh). No .github/workflows directory exists in this snapshot.
- Path handling: UTF-8 everywhere; the Windows wide-API shims in common/utf8_io.h mirror tangle's own fsPath (common/utf8_io.h:15-18); the host passes absolute paths with '/' separators (script_callbacks.cpp:305-307). libfemm/point_location.h:40-45 documents the mesher's point-location tolerance as EPS_SCALE-scaled 1e-10 in tangle.cpp; host postprocessing assumes that scale.

## 5. Fixture inventory and provenance

Battery per upstream sanity_check.sh (vendor:tangle/sanity_check.sh): a .poly list (myExample, rmb, motor1, motor2, roters1b, CircleOnBoundary, bubbles, dslim1, bigGrid2, grid2-4, lrk, two_circles, wedge_pbc, adjpbc, nearline, vf, test_orig, kelvin_half, kelvin_touch, corridor_spur, ex/*), a .fem list (Antunes, lrk, my_SPM_motor, roters1b, bigModel, TinyTriAngleTest, 2horseAGE, 2horseAGE_dup, kelvin_half, kelvin_half_auxfirst, age_sector, age_stray, kelvin_arcround, kelvin_touch), other physics (heat_rad/heat_per/heat_anti.feh, strips.fee), negative .poly cases (pbc_mismatch:4, badseg_idx:3, badarc_idx:3), negative .fem cases (age_twocopy:3, age_span100:3, pbc_foursegs:3, pbc_oneseg:3), and a generated thin_gap_1um.fem via make_thin_gap.py.

| Battery name | In femm-qt @ 7314bf9 | Provenance | Notes |
|--------------|----------------------|------------|-------|
| age_sector, age_twocopy, age_span100, pbc_foursegs, pbc_oneseg | testing/*.fem | Generated by testing/make_age_fixtures.py, byte-identical to the upstream vendor make_age_fixtures.py (diff empty) | Refusal cases driven by testing/BoundaryRefusalTest.py through both mi_createmesh() and mi_analyze(); age_sector also drives testing/AgeHarmonicTest.py |
| kelvin_arcround, kelvin_touch | testing/*.fem | Outputs of the upstream make_kelvin_variants.py; the generator is not copied into femm-qt, the fixtures are committed | kelvin_touch also exists as .poly upstream |
| lrk | examples/lrk.fem | femm-qt example (FEMM 4.2-era model) | In the battery |
| roters1b | examples/roters1b.fem, testing/roters1b.fem, plus binding copies | femm-qt example | In the battery |
| my_SPM_motor | only the my_SPM_motor_AGB.fem variant (examples/, octavefemm/examples/) | femm-qt example variant | Exact battery name missing |
| 2horseAGE, 2horseAGE_dup | not present; examples/2horse.fem is a different model (harmonic example, MinAngle 20, Depth 100) | none | Must be sourced; upstream sanity_check.sh compares the two outputs byte-for-byte |
| Antunes, bigModel, TinyTriAngleTest, test_orig | not present in femm-qt nor in the vendored snapshot | Classic FEMM 4.2 models; no generator in either tree | Sourcing action for ticket #8 |
| kelvin_half, kelvin_half_auxfirst, age_stray | not present as committed files | Upstream generators exist: make_kelvin_poly.py, make_kelvin_variants.py, make_age_stray.py | Regenerate in the parity harness |
| thin_gap | generator make_thin_gap.py exists upstream only; no femm-qt copy, no generated output | Upstream generator | Regenerate in the parity harness |
| heat_rad/heat_per/heat_anti.feh, strips.fee | present upstream (vendored), not in femm-qt | Upstream-authored | Already vendored |
| pbc_mismatch, badseg_idx, badarc_idx, corridor_spur (.poly) | upstream vendored; corridor_spur referenced by femm-qt testing/CorridorSpurTest.py | Upstream-authored | Already vendored |

The vendored 0.4.30 snapshot contains no .fem files at all, so the .fem battery currently only runs where the files exist (femm-qt testing/examples for the names above). sanity_check.sh skips missing files silently (SKIP counter); a parity corpus must assert presence, not skip.

## 6. Host assumptions constraining the C ABI (input to ticket #7)

- Threading: meshing is called from a single thread. meshWithReason swaps the process-global std::cerr stream buffer (script_callbacks.cpp:262-290) and the callback registry is static globals; no thread pool or concurrent meshing exists in libfemm, gui or the solvers. The C ABI must either be serialized by the shim or documented single-threaded; reentrancy is not exercised.
- Ownership and allocator: today Mesh is a C++ object passed by reference within one process; outMesh is cleared on entry and empty after any failure (vendor tangle.cpp:5931-5935; tangle/tangle_mesh.h:105-107); the solver bridges calloc their own arrays and copy out (fkn/load_tangle_mesh.cpp:33-46). No allocation crosses a boundary today; the C ABI must define clear-on-entry, empty-on-failure, and free rules for every returned array.
- Error surface: status codes 0/2/3/4 with distinct meanings plus std::cerr "Error:" reason lines the host captures and reformats; solver exit codes 10-13 are built on them. A shim that swallows the stderr text changes user-facing behavior.
- Input resolution: full filename with extension honored; bare-base probe order .fem, .fee, .feh, .fec; existence probes as attribute queries; open retry of about 1.6 s for lock-held files; UTF-8 paths with Windows wide APIs.
- Determinism and ordering: RCM'd node/element ordering, stable 1-based region_attrib encoding, AGE ring node indices valid into vertices and persistent across .ans reuse, deterministic remeshing for the transient fallback.
- Compiler surface: C++17, static library, MinGW on Windows; the shim header must compile under the same warning flags.

## 7. Consequences for the map

- Ticket #7 (C ABI and shim): contract inputs in sections 2, 3 and 6; the compat C++ shim must reconstruct the tangle_mesh.h types (identical between 0.4.28 and 0.4.30) over the C ABI.
- Ticket #8 (parity harness): fixture table in section 5. Seven battery .fem names can be sourced from femm-qt now with the provenance above, four are generatable upstream, and Antunes, bigModel, TinyTriAngleTest, test_orig plus 2horseAGE/2horseAGE_dup still need a source. The corpus must fail on missing fixtures.
- Ticket #5 (inventory): the open marker-encoding question (section 3) and the 0.4.28 to 0.4.30 tangle.cpp delta are its inputs.

## Sources

femm-qt @ 7314bf9077b65bee1932a04d924cc545c377f754:
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/libfemm/script_callbacks.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/libfemm/py_editor_common.h
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/gui/mainwindow.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/fkn/main.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/fkn/load_tangle_mesh.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/csolv/load_tangle_mesh.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/csolv/main.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/belasolv/main.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/hsolv/main.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/solvers/fkn/femmedoccore.cpp
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/tangle/tangle_mesh.h
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/CMakeLists.txt
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/libfemm/CMakeLists.txt
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/win_build.bat
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/common/utf8_io.h
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/libfemm/point_location.h
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/testing/make_age_fixtures.py
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/testing/BoundaryRefusalTest.py
- https://github.com/dcm3c/femm-qt/blob/7314bf9077b65bee1932a04d924cc545c377f754/testing/AgeHarmonicTest.py

dcm3c/tangle @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2 (vendored in meshew vendor/tangle):
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/tangle.cpp
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/tangle_mesh.h
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/sanity_check.sh
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/make_age_fixtures.py
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/make_kelvin_variants.py
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/make_age_stray.py
- https://github.com/dcm3c/tangle/blob/8d6adc341347e023d6cc20e7418e4e98d1ca1da2/make_thin_gap.py
