# R5 audit: unordered containers and nondeterministic iteration sources

Date: 2026-12-28
Issue: #14 (R5 disposition)
ADR: 0006 (risk-mapped synthetic coverage)

## Question

R5 asks whether unordered-container iteration can influence mesh outputs, output
trees, errors, statuses, or relation comparisons. The audit covers the production
Rust sources (`crates/meshew/src`, `crates/meshew-cli/src`), the in-repo tests,
and the parity harness (`tests/parity/run_parity.py`,
`tests/parity/test_run_parity.py`). Per ADR 0006, an encroachment-cell fixture is
required only if the audit finds an output-relevant choice.

## Method

Every `HashMap`, `HashSet`, `BTreeMap`, and `BTreeSet` occurrence in the
production sources was located and every use site classified as lookup-only
(insert/remove/contains/get/entry) or iterating. Iterating uses were traced to
their output path (mesh data written to files, console text, exit status,
comparison results). The vendor C++ oracle was consulted for the corresponding
container and role at each site; `vendor/` was not modified.

## Production findings

Every unordered container in production code is membership- or lookup-only and
is never iterated. Ordered containers carry every iteration that feeds outputs.

| File | Function or site | Container | Iteration path | Output relevance |
| --- | --- | --- | --- | --- |
| constraints.rs | segment-recovery `segSet` | `HashSet<(i32,i32)>` | insert, contains | None: membership only (vendor tangle.cpp:1007 `EdgeSet` = `std::unordered_set`, same role) |
| constraints.rs | `crossedSet`, `usedEdges`, `onPoly`, `enclosed`, `adjMap`, `edgeMap2` | `BTreeSet`/`BTreeMap` | iterated | Deterministic: ordered containers mirror the vendor's `std::set`/`std::map` (tangle.cpp:1090, 1174, 1284) |
| delaunay.rs | cavity retriangulation `badSet` | `HashSet<i32>` | contains | None: membership only (vendor tangle.cpp:776 `std::unordered_set`) |
| delaunay.rs | point-index retriangulation `pidxEdges` | `HashMap<i32,(i32,i32)>` | insert, remove | None: pairing by key (vendor tangle.cpp:829 `std::unordered_map`) |
| geometry.rs | `rebuildAdjacency` `edgeToTriEdge` | `HashMap<i64,i32>` | insert, remove | None: pairing by key (vendor tangle.cpp:431 `std::unordered_map`) |
| insertion.rs | `constrainedEdges` parameter | `&HashSet<(i32,i32)>` | contains | None: membership only |
| pipeline.rs | segment recovery `segEdges` | `HashSet<(i32,i32)>` | insert, remove, contains | None: membership only |
| refine.rs | `SegLevel::hhead` | `HashMap<u64,i32>` | get, entry-or-insert | None: sparse-level bucket lookup, never iterated |
| refine.rs | `Refiner::constrainedEdges` | `HashSet<(i32,i32)>` | insert, remove, contains | None: membership only (vendor tangle.cpp:2195 `EdgeSet`) |
| refine.rs | `Refiner::acuteApices` | `HashSet<i32>` | insert, contains | None: membership only (vendor tangle.cpp:2192 `std::unordered_set`); the per-vertex `shellApex` is a `Vec` |
| refine.rs | `Refiner::edgeToSeg` | `HashMap<(i32,i32),i32>` | insert, remove, get | None: keyed lookup |
| refine.rs | Steiner estimator `segSet` | `HashSet<(i32,i32)>` | insert, contains | None: membership only (vendor tangle.cpp:2128 `EdgeSet`) |
| refine.rs | apex scan `vertSegs` | `BTreeMap<i32,Vec<i32>>` | iterated | Deterministic: ordered by vertex id |
| regions.rs | `carveHoles` and `assignRegions` `segEdges` | `HashSet<(i32,i32)>` | insert, contains | None: membership only; flood fills use FIFO `VecDeque` |
| writers.rs | `writeEdgeFile` `segMarker`, `edgeCount` | `HashMap` | insert, get | None: keyed lookup while writing edges in `mesh.edges` order |
| cli.rs | `-x` stamp `segEdges`, `stampEdges` | `BTreeSet` | iterated | Deterministic: ordered; the `.tstamp` output is byte-stable |
| fem_reader.rs | `ageInfoMap`, `perArcs`, `pbcFemSegs`, `pbcFemArcs` | `BTreeMap`/`BTreeSet` | iterated via `.values()` | Deterministic: ordered by id |
| pbc.rs, mesh.rs | `pbc_twin`, `pbc_node_type`, boundary bookkeeping | `BTreeMap`/`BTreeSet` | iterated | Deterministic: ordered (vendor `std::map`) |
| clean.rs | `seen` | `BTreeSet` | iterated | Deterministic: ordered |

No production use of `RandomState`, `DefaultHasher`, directory iteration, time,
or randomness reaches any output; `std::env::args_os` is the only environment
input and only carries CLI arguments. `VecDeque` queues are FIFO and
deterministic. No `BinaryHeap` or `LinkedList` exists in the sources.

## Mechanical enforcement

Since issue #59 (ADR 0015) the reopen condition above is machine-checked:
tests/parity/check_unordered_containers.py fails on any iterating use of a
HashMap/HashSet identifier and on wall-clock or randomness sources in the
production sources, and the parity corpus runs every active case twice
(`default_repeat` in tests/parity/manifest.json). Reopen R5 by extending the
gate deliberately, never by introducing an iterated unordered container
silently.

## Oracle correspondence

The port preserves the oracle's determinism contract site by site: the vendor
uses `std::unordered_set`/`std::unordered_map` exactly where the Rust port uses
`HashSet`/`HashMap`, in the same lookup-only roles, and `std::set`/`std::map`
where the port uses `BTreeSet`/`BTreeMap` for iterated bookkeeping. No site
swaps an ordered, iterated vendor container for an unordered Rust one.

## Test and harness findings

- `crates/meshew/tests/unit_a4.rs` builds one `HashSet` for membership
  assertions in a unit test; lookup-only and test-only.
- `cli_a5.rs` and `golden_a4.rs` compare file sets through `BTreeSet`;
  deterministic.
- `run_parity.py`: sets are used for validation bookkeeping (covered switches,
  used fixtures, changed inputs). Every set-derived diagnostic is sorted before
  emission (`sorted(unused)`, `sorted(missing_switches)`, and the sorted key
  differences in `compare_trees`). The `changed_names` union feeds dict
  comprehensions that are consumed only by key-based `compare_trees` calls, so
  neither statuses, failure text, nor comparison results depend on set order.
  Output-tree snapshots walk the filesystem via `sorted(root.rglob("*"))`.
  `summary.json` and `run-metadata.json` contain only case-ordered or keyed
  data. No gating artifact depends on `PYTHONHASHSEED`.
- `test_run_parity.py` iterates no sets.

## Conclusion

The audit found no output-relevant unordered-container choice: no unordered
container in production code is ever iterated, and every iteration that feeds
mesh outputs, output trees, errors, statuses, or relation comparisons runs over
ordered containers or index-ordered vectors. Per ADR 0006, no encroachment-cell
fixture and no regression test are required, and none is added. The R5 risk is
addressed by this completed audit together with the existing A4 stage and
pipeline differentials that exercise the cavity, encroachment, and refinement
paths. Reopen R5 only if an iterated unordered container is introduced.

## Amendment 2027-01-01: lookup-only ordered-to-unordered swaps (issue #64 item 1)

Two rungs on branch issue64 moved production sites that are lookup-only
(contains/get/insert/remove/entry/len) from BTreeMap/BTreeSet to
HashMap/HashSet, per the priced lever recorded in issue #64:

- mesh.rs: pbc_twin, pbc_node_type (public struct fields; production use
  is get/contains_key/insert/clear only)
- pbc.rs: from_v0, degree, visited, pbc_edge_seg, cross_markers, seen
- constraints.rs: used_edges, on_poly, edge_map2
- clean.rs: seen
- writers.rs: seg_edges
- fem_reader.rs: age_arc_indices
- capi convert.rs: seg_marker, edge_count

The table rows above predate the swap; the lookup-only classification of
these sites is unchanged, only the container type moved. The audit's
headline finding still holds and is now stronger: every unordered
container in production code is membership- or lookup-only and is never
iterated.

The only iteration of pbc_twin/pbc_node_type in the repository lived in
the A3 harness dump (tests/a3_common/mod.rs). The harness now collects
the entries and sorts by node id before writing, reproducing the previous
BTreeMap byte order exactly; no pinned dump changes.

Oracle correspondence amendment: the vendor uses std::map/std::set at the
swapped sites; meshew now deliberately uses HashMap/HashSet there. The
swap is byte-neutral because the containers are lookup-only, so vendor
iteration order is never observable at these sites. The mechanical gate
was extended accordingly: check_unordered_containers.py now also denies
iterating uses of the swapped public field names (pbc_twin,
pbc_node_type) in every production file, closing the same-file scope gap
for cross-file field receivers. Mesh derives Debug; nothing formats a
Mesh value, and Debug output of the swapped fields is not a stability
surface.

Corpus evidence: 130 cases / 522 invocations, default_repeat 2, ALL
ACTIVE CASES MATCH, oracle 8d159af6, re-verified after each rung.
The recorded decision for these swaps is ADR 0028 (amends ADR 0008).
