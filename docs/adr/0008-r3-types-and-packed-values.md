# ADR 0008: R3 types and ownership - id representation, packed-value types, FFI transparency

Status: accepted

## Context

Rung R3 of the idiomatization ladder (issue #35, ADR 0001) covers types, ids,
bounds and container/ownership idioms without behavior change. The survey on
main (0c22571) found: roughly 950 `as usize`/`as i32` casts across the core and
io crates (refine.rs, constraints.rs, delaunay.rs, pipeline.rs, fem_reader.rs,
insertion.rs, clean.rs lead), i32 ids with -1 sentinels (roughly 210 `< 0` and
`>= 0` comparisons), `Vec<Vec<i32>>` adjacency carriers, lookup-only
`HashSet`/`HashMap` next to ordered `BTreeMap`/`BTreeSet`, and three packed
encodings: the FEMM marker packing (fem_reader.rs `packedMarker` and
`boundaryIndex`, vendor anchor tangle.cpp:3964-4018), the packed edge key
`((mn as i64) << 32) | (mx as u32 as i64)` (geometry.rs, vendor anchor
tangle.cpp:439), and the segment cell key `((ix as u64) << 32) | iy`
(refine.rs, vendor anchor tangle.cpp:2271/2306). The float256/strtod/
number_format bit mechanics are numerics, not packed domain values, and stay
out of scope.

The maintainer instruction for this rung: replace each packed encoding with a
dedicated `#[repr(transparent)]` newtype over the current integer, no storage
growth, exact packing formulas including wrapping semantics and the sign
convention, and a guaranteed FFI bit pattern for the future capi (ADR 0002).

## Decision

### Packed-value types

Three newtypes, each `#[repr(transparent)]` over the integer it packs, same
size and alignment, shift/mask accessors with no allocation:

1. `Marker` (meshew-io, over i32): the marker value carried by interchange
   points, segments and PBC defs. The type carries the raw value and offers
   the packed interpretation as accessors, never as an always-packed
   invariant: markers are packed only on the FEM path, .poly/.node markers
   are plain values. `from_raw`/`as_raw` round-trip the exact bits;
   `from_parts(bmark, conductor)` is the vendor node packing
   (`conductor.wrapping_shl(16) | (bmark > 0 ? bmark.wrapping_add(1) : 0)`,
   zero when both parts are non-positive); `from_parts_negated` applies the
   segment/arc sign convention (nodes positive, segments and arcs negated,
   `wrapping_neg`). Accessors: `conductor()` (high half, arithmetic shift),
   `boundary_marker()` (the low half inverted, exact on the packing's 16-bit
   domain) and `boundary_index()` (the vendor `(-marker) - 2` boundary-property
   lookup, wrapping; callers range-check like the vendor when a conductor
   occupies the high half). `Display` prints the raw value so warning texts
   stay byte-identical.
2. `EdgeKey` (meshew-io, over i64): the packed undirected-edge key. The
   verified inventory: the explicit packed form exists at exactly one
   production site, `Mesh::rebuildAdjacency`; every other edge-keyed container
   uses the pair form (see below). `from_pair(a, b)` normalizes the endpoint
   order like the pair form and packs; `min()`/`max()` unpack the halves.
3. `SegCellKey` (meshew core, refine.rs, over u64): the segment-grid cell key.
   `from_parts(ix, iy)` packs; `ix()`/`iy()` unpack with the exact u64
   logical-shift semantics shared by the port and the vendor's
   `unsigned long long`. `Refiner::segCell` becomes `Vec<SegCellKey>` and
   `SegLevel::hhead` becomes `HashMap<SegCellKey, i32>`.

### FFI transparency

The future capi (ADR 0002) exposes markers as plain `int` with the exact
packed bit pattern, and femm-qt unpacks conductor and bmark itself
(`bc = (marker & 0xffff) - 2`, `InConductor = (marker >> 16) - 1` in its
load_tangle_mesh.cpp bridges), so the type never re-encodes at a boundary.
`#[repr(transparent)]` plus `from_raw`/`as_raw` make the C ABI conversion a
bit reinterpretation; the newtype adds no storage over the i32 it wraps. The
same argument carries the packed edge key and cell key: both mirror forms the
host side (femm-qt edge lookup, vendor hashing) already consumes.

### Id representation policy (deliberately kept)

i32 ids with -1 sentinels stay. The ids mirror the C++ int vocabulary, and
the sentinel comparisons (dead-triangle `v[0] < 0`, absent neighbor `-1`,
no-hint `-1`, not-stored `-1`) encode C++ control flow. `Option` or id
newtypes would rewrite roughly 210 comparison sites for zero behavioral gain
and real divergence risk; the corpus permits internal transformation (ADR
0001 permission rule) but the rung's mandate is to reduce risk, not to trade
it for churn. `geometry::locateTriangle`'s `hint: i32` stays: its signature is
public and pinned, and -1/out-of-range clamping to 0 mirrors the C++ int
hint.

### Bounds and cast policy (deliberately kept)

The roughly 950 casts are the transliteration residue of C++ int arithmetic
and stay: i32 loop counters and lengths that wrap and truncate like int,
index casts where the C++ indexes with int, narrowing casts at C++
assignment seams, and the `cppIntCast` numerics. Wholesale usize-loop
rewriting would be a large behavior-neutral diff that destroys the
vendor-mirror diffability stage 0 relies on, and no cast category hides a
bug the corpus exposes. The cast inventory is recorded here as the R3
disposition; it is not a backlog for R4 (naming).

### Container and ownership idioms (deliberately kept, audited)

The R5 audit (tests/parity/audit-r5-unordered-containers.md) settled the
container policy and R3 keeps it exactly: every unordered container is
lookup-only, every iterated container is ordered, and the port mirrors the
vendor's unordered_set/unordered_map vs set/map choices site by site.
`BTreeMap`/`BTreeSet` stay where ordering carries output (permanent ADR 0001
invariant), `HashSet`/`HashMap` stay for membership and keyed lookup, and the
`Vec<Vec<i32>>` adjacency carriers (v2t, segAdj) stay as mirrors of the
vendor's vector<vector<int>>. The known `Point`/`Segment` clone workarounds
(borrow-conflict copies in the core, refine.rs among them) are
behavior-neutral transliteration residue; they are recorded as candidates for
a possible later optimization pass, not type debt.

### Pair-form edge keys (deliberately kept)

The `(i32, i32)` pair form (pub `edgeKey`, mirroring the vendor's
`pair<int,int>` edgeKey at tangle.cpp:380) stays for the EdgeSet/edgeToSeg
mirrors: the vendor stores pairs and hashes them through the same packed
formula (PairHash, tangle.cpp:162), which Rust's derived tuple Hash
replaces. Only the explicit packed i64 encoding moves behind `EdgeKey`.

### Interchange-surface change

`Point.marker`, `Segment.marker`, `PBCDef.marker_a` and `PBCDef.marker_b`
change from i32 to `Marker` (the one authorized public type change of this
rung). `Triangle.marker` stays i32: triangle markers are region-attribute
labels and are never FEMM-packed. `PBCNodePair` carries no marker field.
The #32 seam-pin expected values and SHA-256 manifests stay unchanged; pin
call sites adapt mechanically (`as_raw`/`from_raw`).

## Considered options

- Id newtypes or Option-based ids: rejected, see the id representation policy.
- Migrating the pair-form edge-key containers to `EdgeKey`: rejected, the
  pair is the vendor's own concept and the R5 audit table records the
  containers in that form; unifying would be churn without removing a packed
  encoding.
- Fixing the clone workarounds in this rung: rejected, behavior-neutral
  borrow restructuring is not a type decision and would balloon the diff;
  the corpus is the only arbiter but reviewability is a rung constraint.
- Packing accessors that re-normalize or validate: rejected, accessors are
  exact inverses on the packing's domain; validation would invent behavior
  the vendor does not have.

## Consequences

- The three packing formulas, their wrapping semantics and the sign
  convention live in one documented place each.
- The future capi converts markers by reinterpreting the i32 bits; nothing
  between the reader and the ABI re-encodes.
- No behavior change; the corpus, the seam pins and both formatter families
  gate this rung like every other.
