# meshew

Glossary for the meshew port: the Rust reimplementation of the vendored tangle 0.4.30 mesher with byte-identical outputs.

## Language

**Transliteration**:
The stage-0 porting mode: one Rust function per C++ function, names derived from the C++ originals, structure mirroring the source file. The opposite of idiomatization.
_Avoid_: translation, porting (too general)

**Rung**:
One step of the fixed idiomatization ladder that follows stage 0 (error flow, module boundaries, types/ownership, naming). One rung is one PR and lands only when the corpus stays byte-identical.
_Avoid_: phase, sprint

**Parity case**:
One manifest-declared oracle and candidate invocation with identical fixture bytes and options, gated on exit status and the complete output manifest.
_Avoid_: test case (too general)

**Output relation**:
A manifest-declared cross-case property comparing statuses and complete output trees between two cases for each repetition, separately on oracle and candidate sides.
_Avoid_: independent parity cases, implicit invariance

**Option-set matrix**:
The risk-based selection of fixture and switch combinations covering every parsed switch and the R1-R16 divergence interactions. It is not a full cross-product.
_Avoid_: test matrix, coverage grid

**Output manifest**:
The complete sorted set of relative output filenames and their bytes produced by one parity case. Missing, unexpected, and renamed files are divergences.
_Avoid_: golden files, expected outputs

**Generated fixture**:
A deterministic input produced at parity time by a pinned upstream generator and verified against its manifest SHA-256.
_Avoid_: golden fixture

**Synthetic fixture**:
A meshew-owned input or derived replacement created to exercise a documented divergence risk. ADR 0006 requires a deterministic generator, distinct synthetic name, provenance, explicit copyright and redistribution license evidence, hash verification, and an R-number mapping. It is not an exact upstream or legacy artifact.
_Avoid_: fake fixture, upstream fixture

**Legacy fixture**:
A historical battery filename retained only as a behavioral reference under ADR 0006. It is not a sourcing requirement or evidence of exact legacy parity.
_Avoid_: missing test, optional fixture, synthetic counterpart

**Byte identity**:
The property that meshew's output files (.node/.ele/.edge/.neigh/.poly/.pbc), exit codes and refusal behavior match the oracle exactly on every corpus fixture. Permanent and serial.
_Avoid_: numerical equivalence, approximate match

**Oracle**:
The C++ reference of record: the vendored tangle 0.4.30 snapshot @ 8d6adc3, built live from vendor/ in the parity job. Byte identity is always measured against this oracle.
_Avoid_: golden master, reference implementation

**Corpus**:
The fixed set of input fixtures (.poly/.fem/.feh/.fee, negative/refusal cases, the option-set matrix) that every slice and rung must reproduce byte-identically.
_Avoid_: test suite (too general), benchmark set

**Compat surface**:
The three ways host code reaches the mesher: the tangle-compatible CLI, the C ABI mirroring tangle_c.h, and the C++ tangle_mesh_fem shim. Upstream symbol and type names live in this layer only.
_Avoid_: API, interface layer

**Shim**:
The C++ tangle_mesh_fem reconstruction over the C ABI that lets femm-qt compile unmodified against the Rust port. It reconstructs data, never meshing semantics.
_Avoid_: wrapper, binding

**CLI parity**:
The milestone at stage-0 slice A5: the CLI entry is complete and the full corpus gate becomes binding permanently. The compat phase (capi crate and shim) starts only after CLI parity.
_Avoid_: feature parity, full parity

**Re-baselining**:
An explicit decision that replaces the oracle pin, the toolchain, or the parity evidence (new upstream version, new compiler, a container change whose iteration order is observable), requiring fresh parity evidence and a recorded decision. Never routine maintenance. A lookup-only container swap (order unobservable, bytes unchanged) is not a re-baselining but still requires its recorded decision (ADR 0028).
_Avoid_: routine update, drift

**Lookup-only container**:
A hash container whose complete production use is contains/get/insert/remove/entry/len. Never iterated, so its order is unobservable and its results deterministic. The R5 gate enforces this mechanically; the swap policy is ADR 0028.
_Avoid_: order-free container, safe container

**Interchange crate**:
The meshew-io workspace crate: all tangle interchange file formats (readers, writers, file access, both formatter families, the strtod-compatible parser) over neutral, self-contained types. Zero dependencies, no unsafe; the meshing core depends on it.
_Avoid_: io layer (too vague), file-io module (it is a crate)

**Marker**:
The boundary/conductor label carried by interchange points, segments and PBC defs. On the FEM path it is the FEMM-packed value (conductor in the high 16 bits, boundary marker in the low 16, nodes positive, segments and arcs negated); on .poly/.node paths it is the plain file value. The packed interpretation is accessor-only on the raw-value type; the raw bits cross the future C ABI unchanged.
_Avoid_: bc flag, boundary flag, attribute

**AGE**:
The air-gap-element definition (upstream `AGEDef`, "air gap element definitions"): a FEMM boundary property of the periodic/anti-periodic AGE formats on two concentric arc rings around one center. The FEM reader collects the arcs per property, tunes them to one uniform chord count, discretizes them and emits the two ordered node rings with radii and angle span; AGE chord segments must stay uniformly spaced (no-split). Upstream rejects any span that cannot tile a full circle as a ring (`ageRingProblem`); in Rust this validation lives as the inherent method `AGEDef::ring_problem` in `mesh.rs` (ADR 0032), called by the FEM reader, the writers and the core pre-Delaunay validation stage (`validate_age_defs`, ADR 0021 amendment).
_Avoid_: air gap (ambiguous), sliding band

**LFS**:
The local feature size constraint (upstream `lfs`, -1 = none) carried on interchange points and segments. The FEM reader sets it from point data, per-segment `max_side_length` and the smart-mesh average; the mesher clamps the effective triangle area with it (sqrt(3)/4 * lfs^2).
_Avoid_: mesh density, element size

**MXCSR guard**:
The capi ffi boundary that pins the x86-64 Default MXCSR word 0x1f80 at the outermost FFI entry, before any Rust floating-point operation, and restores the exact host word on every return and error path (ADR 0005). Guarded capi results are invariant under the tested nondefault states.
_Avoid_: FP mode wrapper, MXCSR hack

**PSLG cleaning**:
The pipeline stage behind the -C switch (upstream `cleanPSLG`, Rust `clean_pslg`): merge near-duplicate nodes within the cleaning tolerance (default: bounding-box diagonal * 1e-6), split intersecting segments, remove duplicate segments. The tolerance is the -C value.
_Avoid_: washing, sanitization, mesh repair

**PSLG dump**:
The -g switch's standalone .poly written from a FEMM input before meshing (upstream `dump_poly`, Rust `write_pslg_dump_file` in the interchange crate): vertices, segments, holes and regions with the chosen first index.
_Avoid_: poly export, conversion

**Stamp file**:
The -x switch's .tstamp (upstream `opts.stamp`, Rust `write_stamp_file` in the interchange crate): all mesh nodes plus the edges that are not input segments, zero-indexed.
_Avoid_: timestamp, stamp output

**V2T**:
The vertex-to-triangle adjacency map (upstream `buildV2T`): for each vertex, the incident triangles. One module in the meshew core (ADR 0011): the `V2t` type with `build`, `drop`, `add_current`, `has_edge` and per-vertex read access; dead triangles are never listed. The carrier is `Vec<Vec<i32>>` per the R3 container policy (ADR 0008).
_Avoid_: vertex map (too general), v2_t

**Triangle hint**:
The refiner's one-triangle-per-vertex lookup (upstream `vertTri`, Rust `tri_hint` in the refine module's encroach-grid state, issue #110): for each vertex, a recently noted incident triangle, used to seed point location and segment-split hints. Not V2t: one hint index per vertex with no completeness guarantee, while V2t lists all incident triangles per vertex.
_Avoid_: vert_tri, vertex map

**Input intake**:
The one seam behind every input format (ADR 0018, `meshew_io::intake`): `resolve_input` owns the filename resolution (extension split, .poly probe before the FEMM probes, default extension by the pslg switch), `read_input` owns the open pre-check and the three-way reader dispatch, fills the interchange Mesh in place and returns the `InputFormat` it read. The CLI driver and the reader test harness are thin adapters over it.
_Avoid_: input handling, file loading, reader dispatch

**Output set**:
The one seam behind every output file (ADR 0020, `meshew_io::outputs`): `write_outputs` owns which of the seven output files exist under which options, the out_base naming (suppress_iter), the derived flags like has_markers, and the console lines that report them; `write_pslg_dump` owns the -g standalone PSLG path. The CLI driver is a thin adapter over it; the per-writer seam pins stay deliberately independent tripwires.
_Avoid_: output handling, writer dispatch, file writing policy

**Node reordering**:
The -R switch's pipeline tail stage (upstream's reverse Cuthill-McKee pass, Rust `reorder_rcm` in the meshew core, ADR 0021): renumbers mesh nodes for a small solver bandwidth and profile, sorts the elements by their node-index sum, and reports bandwidth and profile on the console. One module in the meshew core; the harness drives the seam directly.
_Avoid_: node renumbering, sorting

**Jettison**:
The -j switch's pipeline tail stage (upstream's jettison pass, Rust `jettison_unused` in the meshew core, ADR 0021): drops vertices that are on no triangle and compacts every index list; a segment or periodic pair that lost an endpoint is dropped, not kept with index -1. An AGE ring node on no element refuses the mesh (byte-stable error text).
_Avoid_: pruning, vertex compaction, cleanup

**Coordinate shift**:
The pipeline's leading coordinate round trip (Rust `apply_shift`/`undo_shift` in the meshew core, ADR 0021 amendment): the bounding-box midpoint shift applied to vertices, holes and regions before meshing, added back to the vertices before output; bit-exact on the vertices it carries.
_Avoid_: centering, normalization, coordinate transform

**Triangle compaction**:
The pipeline's post-refinement stage (Rust `compact_triangles` in the meshew core, ADR 0021 amendment): drops the dead triangles constraint enforcement left behind and squeezes the live ones to the front, remapping neighbor references. Not Jettison: it removes triangles, not unused vertices.
_Avoid_: triangle pruning, dead-triangle cleanup, garbage collection

**Report assembly**:
The one seam that turns a mesh plus its provenance context into a finished statistics report (issue #120, ADR 0022 amendment): `meshew_stats::assemble` behind `ReportContext` owns the count-provenance policy (exact, n/a, or reconstructed steiner/jettisoned counts) and the violations gate, so the CLI -s block and the post-hoc binary stay thin adapters that only choose the stream and handle write failures. Distinct from Mesh statistics (the report content) and Post-hoc assessment (one of its contexts).
_Avoid_: report building, stats formatting

**Console line event**: One semantic progress or warning line the meshing core or the interchange readers/writers (meshew-io: poly_reader, file_io, writers) emit as a LineEvent over the ConsoleSink trait instead of printing it themselves (issue #124 rung 1, issue #126 rung 2, ADR 0031): raw payloads only, never preformatted text; the quiet gate stays at the emitting site, and the adapters own the sinks plus the byte-exact rendering (render_line in meshew-io, defaultfloat6 where the vendor used std::cerr default formatting). The capi triangulate path captures the events into a buffer instead of printing them (issue #128, ConsoleCapture parity): discarded on success and on ApiError paths, prefixing the failure message on a pipeline failure. The outputs.rs Stamp/Wrote lines and the error texts (TangleError/report_error) are not events and stay direct prints by design, with one amendment: the quality-limit reason travels as the QualityLimitReached event because the vendor prints it inside the refinement step and the capture must pick it up (issue #128).
One semantic progress or warning line the meshing core or the interchange readers/writers (meshew-io: poly_reader, file_io, writers) emit as a LineEvent over the ConsoleSink trait instead of printing it themselves (issue #124 rung 1, issue #126 rung 2, ADR 0031): raw payloads only, never preformatted text; the quiet gate stays at the emitting site, and the adapters own the sinks plus the byte-exact rendering (render_line in meshew-io, defaultfloat6 where the vendor used std::cerr default formatting). The outputs.rs Stamp/Wrote lines and the error texts (TangleError/report_error) are not events and stay direct prints by design.
_Avoid_: log record, tracing event, print statement

**Mesh statistics**:
The -s switch's quality report over a finished mesh (meshew-stats crate, ADR 0022): counts, areas, angles with a nine-bin histogram through 180 degrees (issue #95, ADR 0027), shape metrics and edge lengths, plus constraint violations recounted through the core's own quality detector. One report type with optional sections, computed from the interchange Mesh and assembled through the Report assembly seam (issue #120); the CLI prints it after meshing, the post-hoc binary (Rung 2) produces it from result files. The summary lines print as a right-aligned min/max/mean grid; on a color terminal the block renders cargo-styled (anstyle/anstream), byte-identical to the plain block when piped or NO_COLOR (ADR 0024).
_Avoid_: quality report, mesh metrics

**Post-hoc assessment**:
Evaluating an existing mesh from its result files without meshing (issue #82): the meshew-stats binary reads the .node and its derived .ele sibling into the interchange Mesh and feeds the same report path as -s. Steiner and jettisoned counts are not reconstructible from the file pair alone (n/a); an optional original-input argument reconstructs them by bit-exact coordinate matching, labeled (reconstructed) and unreliable after a -C clean run; unused vertices always are exact.
_Avoid_: re-analysis, offline statistics

**Size gradation**:
Per interior edge, the ratio of the larger to the smaller longest edge of the two adjacent triangles (issue #86, ADR 0023); the report shows max/mean ratio and pairs above 2, and the quality score's gradation term grants full credit up to 2x growth, decaying linearly to 0 at 4x.
_Avoid_: size jump, growth ratio, element size transition

**Vertex valence**:
The number of unique edges meeting at a vertex, reported with irregular counts (interior != 6, boundary != 4); diagnostics only, never scored, because the average valence is fixed by Euler's formula and geometric corners necessarily deviate.
_Avoid_: node degree, vertex order

**Quality score**:
The composite 0..=100 number of the statistics block (issue #86, ADR 0023): 100 * (0.5*mean(q) + 0.3*p1(q) + 0.2*gradation), with q the quality coefficient over all live triangles (degenerates as 0), p1 its first percentile (the strict minimum below 100 triangles), and the gradation term over interior adjacent pairs; a heuristic summary, not a physical error bound, printed with its sub-terms so it stays explainable.
_Avoid_: mesh grade, quality index

**Weak spots**:
The conditional hint section of the statistics block (issue #90, ADR 0025): located constraint violators, degenerate triangles and gradation pairs above 2, each with a document-coordinate location (triangle centroid, vertex mean, or shared-edge midpoint) so the user can find and fix them; capped at ten entries per list with `... and N more` summaries, and absent on a clean mesh.
_Avoid_: defect list, error locations
