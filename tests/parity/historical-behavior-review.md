# Historical .poly/.fem behavior review

Date: 2026-12-28
Issue: #14 (historical behavior review)
ADR: 0006 (risk-mapped synthetic coverage)

## Scope and method

Issue #14 requires a behavioral review of the historical `.poly` and `.fem`
battery names without requiring one synthetic file per name and without claiming
exact legacy parity or complete historical-battery coverage. This review
investigates each name in its public FEMM 5.0 / tangle context and in this
repository, and records a disposition per name.

Evidence classes are kept separate throughout:

- Source-backed: a claim pinned to a public source at a specific commit or
  version.
- Locally reproduced: a behavior observed in this session with the pinned
  oracle (see Sources) or already proven by an active parity case.
- Open assumption: inferred from a name or context only; not source-backed and
  not reproduced.

## Sources

- dcm3c/tangle at commit `8d6adc341347e023d6cc20e7418e4e98d1ca1da2` (version
  0.4.30, 2026-12-19), mirrored unmodified under `vendor/tangle`:
  https://github.com/dcm3c/tangle — README (author David Meeker; Triangle
  format compatibility plus LFS, PBC, AGE, arc, and native FEMM reading),
  `sanity_check.sh` (the upstream battery and its documented behaviors and
  residuals), `polyformat.txt`, and the pinned generator scripts.
- dcm3c/femm-qt at commit `7314bf9077b65bee1932a04d924cc545c377f754`
  (FEMM 5.0 cross-platform, releases 5.0.20261204/5.0.20261206):
  https://github.com/dcm3c/femm-qt — `examples/` and `testing/` trees,
  `LICENSES/MIT.txt`. The six femm-qt fixtures in the active manifest are
  already pinned to this commit with MIT provenance.
- Public tangle distribution page: https://www.femm.info/wiki/Tangle and the
  extended .poly format documentation at https://www.femm.info/wiki/PolyFormat
  (both referenced by the pinned README).
- GitHub code search over dcm3c/femm-qt (2026-12-28): the historical names
  `adjpbc`, `test_orig`, `TinyTriAngleTest`, `airfoil_exterior`, and
  `double_hex` return no hits; `2horseAGE` appears only in
  `testing/make_age_fixtures.py` and `testing/CPythonPrintTest.py`;
  `Antunes` only as a GUI filename example in
  `libfemm/script_callbacks.cpp`; `bigModel` only in tangle.cpp performance
  comments.
- The 17 historical files are absent from the public dcm3c/tangle tree at the
  pinned commit (verified against the full git tree listing); upstream
  `sanity_check.sh` skips missing battery files by design.

Locally reproduced observations below use the oracle built from
`vendor/tangle` at the pinned commit (binary SHA-256
`8d159af6bc4b308e1cc4eee99676d4baaac3a93c18d45be581d320f2743d446c`) with
`LC_ALL=C`, in fresh working directories.

## Per-name review

### .poly battery names

| Name | Source-backed behavior | Active evidence | Disposition |
| --- | --- | --- | --- |
| `adjpbc` | None beyond the battery list; not located publicly. | PBC class: `pbc-valid`, `pbc-arcs`, `pbc-success`, `wedge_pbc`, `heat_per`/`heat_anti`, and the PBC refusal fixtures. | Behavior class covered; name remains a reference only. Open assumption: an adjacent/anti-periodic PBC exercise. |
| `vf` | None; not located publicly. | None specific. | Unverifiable name; documented as such. No claim, no fixture. |
| `test_orig` | Upstream residual, verbatim: "Known residual NOT caught here: test_orig at -pq33aA (FEMM path) still caps the Steiner budget" (`sanity_check.sh` header at the pinned commit). | R12 spike (`tests/parity/spike-r12-steiner-cap.md`) found no synthetic replica on the CLI path at `q<=33.8`; the area/region configuration of `-pq33aA` was probed with uniform area limits and stayed at ~25 percent cap usage. | The only source-documented, output-relevant, CLI-reachable Steiner-cap residual. The input is unavailable without redistribution terms and no meshew-owned replica is known; the residual is recorded inside the R12 accepted limitation. No coverage claim. |
| `ex/A` | None beyond the battery list. The sibling `ex/box` is source-documented as deliberately omitted because its single-segment outer box encloses no area, which tangle reports as an error rather than writing empty output (`sanity_check.sh`). | Empty-enclosure refusal class: `collinear`, `base-min`, and the "encloses no area" refusal reproduced locally in the R12 spike. | Behavior class covered. |
| `ex/airfoil_exterior`, `ex/airfoil_interior` | None; not located publicly. | Multi-region and hole behavior: `regions`, `hole-region`, `bubbles`, `dslim1`, region attribute cases. | Behavior class covered; names remain references only. |
| `ex/double_hex`, `ex/double_hex3` | None; not located publicly. | Hex mesh-size header parsing: `header-double-hex`; grid and PBC classes: `grid2`-`grid4`, `pbc-valid`, `pbc-arcs`. | Behavior class covered; names remain references only. |
| `ex/la` | None; not located publicly. | None specific. | Unverifiable name; documented as such. |

### .fem battery names

| Name | Source-backed behavior | Active evidence | Disposition |
| --- | --- | --- | --- |
| `Antunes` | Only a GUI filename example in femm-qt (`libfemm/script_callbacks.cpp`); the model is not located publicly. | Native FEMM motor-model reading: `femm-qt-baseline-examples/my_SPM_motor_AGB.fem`, `lrk.fem`, `roters1b.fem`. | Behavior class covered; the name is a reference only. Open assumption: a user motor model. |
| `my_SPM_motor` | The variant `my_SPM_motor_AGB.fem` is public in femm-qt under MIT (pinned commit, `examples/`); the original name is not located. | Active case `femm-qt-baseline-examples/my_SPM_motor_AGB.fem`; locally reproduced with the pinned oracle: exit 0, 10406 nodes, 17841 triangle lines. | Covered via the public MIT variant; no separate fixture. |
| `bigModel` | Performance benchmark only, in tangle.cpp comments at the pinned commit (cavity rebuild ~40 s of a 63 s run; 3360 hard segments; ~140k triangles; edge-incidence hash ~600 ms; reorder 65->23 ms). | Large-model validity: `upstream-baseline-bigGrid2` (locally reproduced in the R12 sweep: 199172 Steiner points at `q=33.8`, exit 0). | No behavioral parity requirement; performance belongs to the performance axis, not the parity contract. |
| `TinyTriAngleTest` | None; not located publicly. | Tiny-feature and skip behavior: `two_circles`, `thin_gap_1um`, `nearline`, `arc-clamp`, `first-arc`. | Unverifiable name; nearest behavior class covered. No claim beyond that. |
| `2horseAGE` | "2horseAGE is the PBC+AGE exerciser (5 anti-periodic pairs + air gap element)" (`sanity_check.sh` at the pinned commit). The upstream generator `make_age_fixtures.py` builds the same scenario class as meshew-owned geometry "in the style of 2horseAGE". | `synthetic-age-pbc-base` (combined PBC+AGE; locally reproduced: exit 0, 5 PBC pairs, matching the documented pair count), `age_sector` (femm-qt and generated), `age-roundtrip`, `age-percent1e`, and the AGE refusal fixtures. | Covered. |
| `2horseAGE_dup` | "2horseAGE_dup == 2horseAGE: node/ele/pbc byte-identical after merging the duplicate point" (`sanity_check.sh`). | `synthetic-age-pbc-duplicate` plus the `age-pbc-duplicate-cleanup-invariance` relation; locally reproduced: identical node and pair counts for base and duplicate; plus `duplicate-refusal` and `clean-sort-ties`. | Covered. |
| `kelvin_half`, `kelvin_half_auxfirst` | Axis pairing (all y=0 nodes paired) and order-independence ("same .ele and .pbc whichever boundary property comes first", `sanity_check.sh`). | Meshew-owned synthetic derivatives `kelvin_half.fem`/`kelvin_half_auxfirst.fem` (declared in `coverage_limitation.synthetic_derivatives`), generated `kelvin_half.poly`, `kelvin_touch` (touching circles), `kelvin_arcround` (last-digit arc-angle pair). Locally reproduced: `kelvin_touch.fem` exit 0 (3742 nodes), `kelvin_arcround.fem` exit 0 (3430 nodes). | Covered. |

## Cross-cutting observations

- Every negative fixture of the upstream battery (`pbc_mismatch`,
  `badseg_idx`, `badarc_idx`, `age_twocopy`, `age_span100`,
  `pbc_foursegs`, `pbc_oneseg`) is active in the corpus under the upstream
  and negative groups.
- The other-physics battery (`heat_rad`, `heat_per`, `heat_anti`,
  `strips`) is fully active.
- Every battery file that is public at the pinned tangle commit (24 upstream
  fixtures) is active. The 17 historical names are exactly the private battery
  files that upstream ships without; `sanity_check.sh` skips them by design.
- Of those 17, the only source-documented, output-relevant behavior without
  active evidence is the `test_orig` Steiner-budget residual, recorded under
  R12. All other documented behaviors of the 17 names map to active cases or
  documented refusal classes.

## Dispositions

- `tests/parity/coverage.md`: the historical behavior review is complete and
  this document is its record; the R12 accepted limitation explicitly includes
  the upstream `test_orig` residual.
- `coverage_limitation.active_gaps` in `tests/parity/manifest.json`: updated
  to name the completed review and the `test_orig` residual.
- ADR 0006 remaining dispositions and ADR 0003: amended to record the completed
  review.
- No new fixtures, cases, or relations: every source-documented behavior is
  either already covered by active evidence or recorded as an accepted
  limitation. No name obtains a nominal synthetic counterpart.

## Non-claims

- No exact legacy parity and no complete historical-battery coverage is claimed.
- No external file without redistribution terms was committed or fetched by CI;
  `vendor/` is unchanged.
- `vf`, `ex/la`, and `TinyTriAngleTest` remain unverifiable names; no
  behavior is attributed to them beyond open assumptions.
