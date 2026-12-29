# Parity coverage map

This map is the active R1-R16 evidence register required by ADR 0006. It describes behavioral coverage, not historical filename completeness. No exact legacy parity or complete historical-battery claim is made.

Statuses mean:

- Covered: existing unit, differential, golden, or active parity evidence addresses the risk.
- Partial: useful evidence exists, but a specific behavior remains untested in the active CLI corpus.
- Indirect: code audit and broad differential tests apply, but no focused fixture isolates the named interaction.
- Deferred: an accepted ADR assigns the work to a later compat phase.
- Accepted limitation: the current parity contract explicitly excludes the behavior.

## Evidence baseline

The active manifest contains 92 fixtures, 130 parity cases, and one output relation. Fixtures by provenance origin are 27 upstream, 10 femm-qt, 9 generated, and 46 synthetic. The 46 synthetic-origin fixtures comprise 36 in the `synthetic` group and 10 in the `negative` group. Seventy-five active cases use synthetic-origin fixtures.

The first synthetic-coverage slice adds three original meshew-owned fixtures and five cases:

| Fixture | SHA-256 | Cases and assertions |
| --- | --- | --- |
| `clean-sort-ties.poly` | `7479aca6d72cf36f72fb30076f10fbb7aa1875bc7b576d365dcc1e90bbd99f9c` | Default hygiene, bare `-C`, and explicit `-C0.000001`; successful meshing, complete output parity, repeated determinism, and oracle-selected merge representatives 3 and 5. |
| `age-pbc-base.fem` | `2077cb893a7463e3e3007d0a9fb2dc9b694d1a99efd42f5790e659d06306c73e` | Combined anti-periodic PBC and AGE behavior; complete pair, ring, and output-tree parity. |
| `age-pbc-duplicate.fem` | `fd1b14548b1f546c39663a6efb54c0ec1839d91f67653191ea68b37c1cb21e9c` | The base model plus one duplicate point; complete output parity and the `age-pbc-duplicate-cleanup-invariance` relation against the base case. |

All three are generated deterministically by `tests/parity/generators/generate_coverage_slice.py`. The relation compares statuses and complete output trees for oracle-base versus oracle-duplicate and candidate-base versus candidate-duplicate.

## R1-R16 register

| Risk | Status | Current evidence | Gap and next action |
| --- | --- | --- | --- |
| R1. Number-formatting families | Covered | A2 golden and live differential vectors, `number_format.rs`, `writers_a5.rs`, active `.tstamp`, `-g`, `.pbc`, node, element, edge, neighbor, and poly cases. | No new fixture required. |
| R2. Locale sensitivity | Accepted limitation | C-locale parsing and formatting are tested. Non-C locales are excluded by ADR 0003. | Retain the explicit limitation. A synthetic file cannot establish non-C-locale parity. |
| R3. `strtod` grammar | Covered | `strtod.rs`, active `strtod-grammar.fem`, `strtod-special.fem`, header grammar cases, and CLI optional-suffix cases. | No new fixture required. |
| R4. Sort instability on ties | Covered | `duplicate-refusal.poly`, near-duplicate `clean-duplicates.poly`, `rcm-ties.poly`, sort/heap differential tests, tied AGE-ring writer differentials, and the new clean-sort and PBC+AGE cases. | The first slice isolates successful exact-duplicate and equal-x cleanup with distinct merge representatives. The PBC+AGE relation covers duplicate-cleanup invariance. Reopen if a new output-relevant tie is found. |
| R5. Unordered-container iteration | Covered | The completed unordered-container audit (`tests/parity/audit-r5-unordered-containers.md`) shows every HashMap/HashSet in production code is membership- or lookup-only and never iterated; ordered BTreeMap/BTreeSet containers and index-ordered vectors carry every iteration that feeds outputs, mirroring the oracle's `std::set`/`std::map` usage. A4 stage and pipeline differentials exercise the cavity, encroachment, and refinement paths. | No fixture required: no output-relevant unordered iteration exists. Reopen only if an iterated unordered container is introduced. Mechanically enforced since issue #59 (ADR 0015): tests/parity/check_unordered_containers.py fails CI on any iterating HashMap/HashSet use or wall-clock/randomness source in production code, and the corpus runs every active case twice (manifest default_repeat). |
| R6. Global mutable EPS | Covered | Rust threads EPS through `PipelineState`. A4 unit, golden, stage, and pipeline differentials compare the value and dependent behavior; the clean-sort cases exercise explicit and default cleanup tolerances. | No new fixture required. |
| R7. Coordinate shift round trip | Covered | Active `shift-roundtrip.poly` with three repetitions, plus unit and golden pipeline cases. | No new fixture required. |
| R8. FP environment and contraction | Covered | The permanent C1 MXCSR matrix in `crates/meshew-capi/src/ffi.rs` runs the pinned states `0x1f80`, `0x9f80`, `0x1fc0`, `0x9fc0`, `0x3f80`, `0x5f80`, `0x7f80`, `0xbfc0` over the `wedge-reader.fem` and `reader-sticky-flags.fem` fixtures (plus a parse refusal and a missing base for the error paths), comparing the complete dump for invariance against the guarded Default result and asserting exact host-word restoration on every return and error path, including preexisting sticky flags. Control tests prove the fixtures are rounding-sensitive and flag-raising without the guard. Default-state CLI parity is unchanged. | No new fixture required. |
| R9. Arc-discretization FP sequences | Covered | Active arc clamp, first-arc chord count, AGE round trip, `%.1e` edge, PBC arcs, Kelvin derivatives, thin-gap cases, and the combined PBC+AGE pair. | No new fixture required. |
| R10. RCM and element order | Covered | Active `rcm-ties.poly`, CLI `-R`, FEMM forced reordering, and stable element-order differentials. | No new fixture required. |
| R11. File naming and numbering | Covered | Active default and focused naming, zero/one-based indices, bare-base probe order, full-filename handling, `-g`, `-x`, output-open cases, and the PBC+AGE outputs. | No new fixture required. |
| R12. Exit codes and refusals | Accepted limitation | The corpus has broad parse, mesh, PBC, AGE, and CLI refusals. A direct pipeline test reaches the Steiner limit with `min_angle=61`. | The CLI clamps `-q` to 33.8, so the unit case is not CLI-reachable. The R12 spike found no deterministic geometry that triggers the Steiner-cap refusal through the CLI at `q<=33.8`; the CLI-reachable refusal is an explicit accepted limitation (`tests/parity/spike-r12-steiner-cap.md`). The upstream `sanity_check.sh` documents that `test_orig` at `-pq33aA` still caps the Steiner budget; that input is unavailable without redistribution terms and no synthetic replica is known, so the residual stays inside this accepted limitation (`tests/parity/historical-behavior-review.md`). Broad refusal coverage remains as listed; no Steiner-cap coverage claim is made. |
| R13. Determinism | Covered | Active repeated serial cases, repeated A4 differential runs, repeated CLI calls, repeated clean-sort default hygiene, and the PBC+AGE cross-fixture relation. | No new fixture required. |
| R14. Console text | Partial | CLI console output is advisory. The C1 compat harnesses pin the capi message-buffer texts (no-file, parse, reader refusal, mesh failure, usage) byte-for-byte in `crates/meshew-capi/tests/compat_behavior.rs`. The Rust capi does not capture the process console where the C++ interface does; the deviation is documented in the ffi module, and the message buffer carries the failure reason text exactly. The C2 shim re-emits the failure message verbatim to std::cerr: the round-trip driver (`crates/meshew-capi/tests/shim/roundtrip.cpp`, capi-compat job and Windows smoke) captures std::cerr with femm-qt's own meshWithReason buffer-swap pattern and asserts the captured text is byte-identical to the C message, with the Error: lines preserved and the success path silent for the verified fixture (the general advisory-note deviation stays documented in the capi ffi module). The shim's defensive inconsistent-arrays path (a C ABI contract violation, unreachable with the current core) emits the shim-invented text `Error: internal error: inconsistent result arrays.`; it is not a parity text and is registered here so the byte-for-byte claim stays limited to core-produced messages. | The remaining deviation (the Rust core may print advisory notes to the host stderr where the C++ interface captured the console) stays documented in the ffi module. No further action assigned. |
| R15. `openWithRetry` timing | Partial | The C1 controlled lock harness (`crates/meshew-capi/tests/compat_behavior.rs`) makes the input unopenable while it still exists (a Unix domain socket as the stand-in for a host-locked file) and verifies the full 8-attempt backoff (about 1.6 s) before the `Cannot open` failure, plus the retry-succeeds path once the file appears. The C2 shim round-trip (`crates/meshew-capi/tests/shim/roundtrip.cpp`) repeats the meshing round-trip through `tangle_mesh_fem` in the capi-compat job and the Windows smoke job; the retry policy itself lives in the core reader path behind the C ABI and is unchanged by the shim. | Windows lock semantics remain smoke-covered only. |
| R16. Reader semantics | Covered | Active success and refusal fixtures cover `.node`, `.poly`, `.fem`, `.fee`, `.feh`, and `.fec`, including companions, base indices, LFS, arcs, markers, PBC, AGE, headers, and the combined PBC+AGE reader/cleanup interaction. | No new fixture required. |

## Historical behavior review

The following names are references for behavioral review only. They are not a sourcing checklist and do not have nominal synthetic counterparts.

- `.poly`: `adjpbc`, `vf`, `test_orig`, `ex/A`, `ex/airfoil_exterior`, `ex/airfoil_interior`, `ex/double_hex`, `ex/double_hex3`, `ex/la`.
- `.fem`: `Antunes`, `my_SPM_motor`, `bigModel`, `TinyTriAngleTest`, `2horseAGE`, `2horseAGE_dup`, `kelvin_half`, `kelvin_half_auxfirst`.

The `.poly`/`.fem` historical behavior review is complete and recorded in `tests/parity/historical-behavior-review.md`: every source-documented behavior of the 17 names maps to active evidence or to the R12 accepted limitation, which explicitly includes the upstream-documented `test_orig` Steiner-budget residual at `-pq33aA`. The R5 audit and the R12 disposition are complete. R8, R14, and R15 remain explicitly assigned to C1/C2. External FEMM downloads without redistribution terms remain excluded from the repository, manifest, and CI.
