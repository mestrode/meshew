# R12 spike: CLI-reachable Steiner-cap refusal at q<=33.8

Date: 2026-12-28
Issue: #14 (R12 disposition)
ADR: 0006 (risk-mapped synthetic coverage)

## Question

The R12 register entry records that the direct pipeline test reaches the Steiner
limit with `min_angle=61`, but the CLI clamps `-q` to 33.8, so that case is not
CLI-reachable. The spike question: does a small, deterministic, meshew-owned
geometry exist that triggers the Steiner-cap refusal through the CLI at
`q<=33.8`, or is the refusal explicitly accepted as out of CLI reach?

## Method

- Oracle: `vendor/tangle` at commit `8d6adc341347e023d6cc20e7418e4e98d1ca1da2`,
  built with the manifest command (`g++ -O3 -std=c++17 -static`), binary
  SHA-256 `8d159af6bc4b308e1cc4eee99676d4baaac3a93c18d45be581d320f2743d446c`.
- Candidate: `meshew` release build, binary SHA-256
  `307f51ac45260a04ed0e966f778f82764ef196402f0ea5686728edc626482ee4`.
- Both binaries match the hashes recorded in PR #27.
- Every run used a fresh working directory, `LC_ALL=C`, `LANG=C`, and a
  per-run timeout. No fixture, case, or relation from this spike entered the
  manifest.

## Oracle characterization

Refusal anatomy (vendor source, `refineQuality`):

- The cap is `maxSteiner = min(2.0e9, max(10000, 5.0 * (estBackground +
  estSeeds + estSegLfs + estGaps)))`; the floor of 10000 applies whenever the
  estimate stays under 2000 triangles.
- The refinement loop stops at the cap; the refusal fires only when
  `steinerCount >= maxSteiner`, the queue is non-empty, and at least one live
  triangle still violates the angle or area bound.
- On refusal the oracle prints `Error: quality refinement stopped at its limit
  of ...`, the caller returns `TANGLE_ERR_MESH` (exit code 4), and no output
  file is written.

CLI clamp (observed on both oracle and candidate):

```
$ tangle -pq61 square
Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit;
clamping to 33.8.
...`exit 0, outputs written`
```

The CLI never forwards `min_angle > 33.8` into refinement, so the
`min_angle=61` pipeline refusal cannot be reached through the CLI. A CLI-level
refusal therefore requires a geometry that diverges on its own at
`q<=33.8`.

Parser note: `-a` (and `-q`, `-C`) value scanning accepts digits and a decimal
point only. `-a1e-5` parses as area limit 1 plus `-e`; exponent notation is
not part of the CLI grammar. Area-limit probes below use plain decimals.

## Battery A: spike geometries at -pq33.8

Original meshew-owned geometries: unit square; square with a free center
point; equilateral domain; 1x0.01 strip; sliver triangle (0,0)-(1,0)-(1,0.01);
nested squares with a 0.01 gap (inner square a hole); square with a 5-degree
V-notch; a two-segment non-closing figure (invalid); unit square with 20
deterministic LCG points.

| Geometry | Exit | Steiner used | Cap | Note |
| --- | --- | --- | --- | --- |
| square | 0 | 0 | 10000 | diagonal split already meets 33.8 |
| square-center | 0 | 0 | 10000 | |
| equi | 0 | 0 | 10000 | |
| strip 1x0.01 | 0 | 0 (190 splits) | 10000 | est 12 + 400 thin gaps |
| sliver | 0 | 0 (1 skipped) | 10000 | apex skip; est 6 + 804 thin gaps |
| annulus gap 0.01 | 0 | 0 (537 splits) | 10000 | est 48 + 1349 thin gaps |
| wedge 5-degree notch | 0 | 36 | 10000 | est 30 |
| nearcross (invalid PSLG) | 4 | 0 | - | "encloses no area", not a Steiner refusal |
| LCG cloud | 0 | 123 | 10000 | est 497 |

## Battery B: vendor corpus at -pq33.8

All valid vendor `.poly` fixtures meshed successfully at the clamp maximum.
`badarc_idx` and `badseg_idx` refuse at parse (exit 3); `pbc_mismatch`
refuses at PBC pairing (exit 4). None reached the Steiner cap.

| Fixture | Steiner used | Cap | Fixture | Steiner used | Cap |
| --- | --- | --- | --- | --- | --- |
| CircleOnBoundary | 4214 | 55976 | motor1 | 2216 | 27079 |
| bigGrid2 | 199172 | 12915034 | motor2 | 1613 | 29364 |
| bubbles | 2332 | 21480 | myExample | 513 | 21221 |
| corridor_spur | 929 | 10000 | nearline | 360 | 10000 |
| dslim1 | 5245 | 289451 | rmb | 21620 | 676585 |
| grid2 | 1439 | 139909 | roters1b | 9611 | 249203 |
| grid3 | 1439 | 139909 | seg_in_hole | 8 | 10000 |
| grid4 | 1421 | 139909 | two_circles | 420 | 10000 |
| kelvin_half | 229 | 10000 | wedge_pbc | 43 | 10000 |
| kelvin_touch | 227 | 10000 | lrk | 33864 | 596318 |

The closest approach to the 10000 floor was `corridor_spur` at 929 Steiner
points (9.3 percent of the floor cap).

## Battery C: adversarial constructions and area limits

| Run | Exit | Steiner used | Cap | Estimator line |
| --- | --- | --- | --- | --- |
| pinwheel (6 thin wedges) | 0 | 143 | 10000 | est 328 |
| two circles, 1e-4 gap | 0 | 0 (80 skipped) | 10000 | est 480 + 12235 thin gaps |
| PBC seam corridor (1e-4) | 4 | 46981 | 199990 | est 78 + 39920 thin gaps; PBC pairing refusal after refinement, not the Steiner cap |
| square -pq33.8 -a0.0001 | 0 | 12211 | 75995 | est 15199 |
| square -pq33.8 -a0.00001 | 0 | 126964 | 499999 | est 99999 |
| square -pq33.8 -a0.000001 | 0 | 1274796 | 4999999 | est 999999 |
| cloud -pq33.8 -a0.0001 | 0 | 3778 | 40408 | est 6732 + 1349 thin gaps |
| sliver -pq33.8 -a0.000001 | 0 | 4645 | 46520 | est 8499 + 804 thin gaps |
| strip -pq33.8 -a0.000001 | 0 | 12452 | 50000 | est 10000 |
| annulus -pq33.8 -a0.00001 | 0 | 10951 | 86999 | est 16999 + 400 thin gaps |

The area-limit class settles at a stable cap usage of about 25 percent across
three orders of magnitude of `-a`.

## Why each construction class stays under the cap

- Corridors and thin gaps: the estimator's thin-gap pass counts about
  `4 * length / width` triangles for a corridor that needs about
  `2 * length / width`; with the five-fold headroom the cap sits roughly ten
  times above the requirement. Observed: PBC seam corridor 46981 of 199990;
  corridor_spur 929 of 10000.
- Area limits: the estimate `0.433 / amax` triangles against roughly
  `0.5 / amax` required Steiner points gives a four-fold margin; observed
  usage stayed near 25 percent of the cap at every probed scale.
- Grading seeds: the per-seed estimate grows quadratically in `ln(H/h)`
  while the actual ring count grows linearly.
- Sharp input angles: triangles whose smallest-angle vertex has both edges
  constrained are skipped, apex-descended shell vertices are skipped, and the
  requeue cap stops split cascades; the sliver and small-gap circle cases
  completed entirely through skips.
- Pure angle refinement at 33.8: converged on every geometry tried; nothing
  approached the cap on angle violations alone.

## Conclusion

No small, deterministic, meshew-owned geometry was found that triggers the
Steiner-cap refusal through the CLI at `q<=33.8`. The clamp removes the
`min_angle>33.8` class, and the estimator's headroom dominates every
constructible small-feature class at or below the clamp. The CLI-reachable
Steiner-cap refusal is therefore recorded as an explicit accepted limitation
of the CLI parity contract. The pipeline-level `min_angle=61` unit test
(`crates/meshew/tests/unit_a4.rs`) remains the covering evidence for the
refusal path itself.

This spike adds no fixture, case, or relation, and makes no coverage claim for
the Steiner-cap refusal. Revisit only if the `-q` clamp, the skip rules, or
the Steiner estimator change.
