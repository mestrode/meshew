# Stage-0 reader synthetics

These meshew-owned fixtures are original synthetic inputs, not upstream tangle
files. They make the A3 reader risks reviewable and deterministic. The live A3
harness compares every successful field dump and every refusal status with the
vendored C++ reader.

| Fixture | Coverage |
| --- | --- |
| `lfs.node` | R2/R16: attributes, markers, optional LFS, signed zero |
| `companion.poly`, `companion.node` | R16: zero-node companion lookup, one-based indices, region area |
| `base-min.poly` | R16: base detection uses the minimum vertex id, not the first row |
| `arc-clamp.poly` | R9/R16: absolute angle, both clamp bounds, max-angle default, arc LFS |
| `pbc-valid.poly` | R16: cross-marker declaration and declared sides |
| `pbc-arcs.poly` | R9/R16: equal-count same-marker arc pairing |
| `pbc-refusal.poly` | R16: unequal same-marker arc counts are refused |
| `markers.fem` | R16: boundary-only marker packing and the `.fem` LFS column |
| `markers.fee`, `markers.feh`, `markers.fec` | R16: conductor marker packing, arc chords, holes, regions, forced options |
| `first-arc.fem` | R9/R16: the first periodic arc supplies both chord counts |
| `age-roundtrip.fem` | R9/R16: AGE uniform chords, ring construction, `%.1e` rounding |
| `age-percent1e.fem` | R9: exact binary rounding edge at 5.625 before `%.1e` |
| `age-bad-ring.fem` | R16: a 50-degree AGE does not tile a full circle and is refused |
| `age-radii.fem` | R16: more than two AGE radii are refused |
| `pbc-refusal.fem` | R16: one periodic segment is refused |
| `pbc-count-arcs.fem` | R16: three periodic arcs are refused |
| `bad-endpoint.fem` | R12/R16: out-of-range FEMM segment endpoint is refused |
| `header-int.fem` | R2/R16: istream integer parsing stops before the exponent |
| `header-double-hex.fem` | R2/R16: istream double parsing stops after a leading zero |
| `header-double-invalid.fem` | R2/R16: failed istream conversion stores zero |
| `header-double-overflow.fem` | R2/R16: failed overflowing istream conversion stores DBL_MAX |

The missing-file case is created in an isolated temporary directory by the
differential test and asserts `TANGLE_ERR_NO_FILE`; opened inputs that the
reader refuses assert `TANGLE_ERR_PARSE`.
