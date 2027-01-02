# ADR 0002: Compat layer contract - C ABI mirror and tangle_mesh_fem shim

Status: accepted

## Context

meshew's compat surface lets femm-qt consume the Rust port with unmodified host sources: same headers, same signatures, same observable behavior, only the build changes. This ADR fixes that contract. Inputs: the femm-qt consumption research (issue #4, docs/research/2026-12-27-femm-qt-tangle-usage.md on branch research/femm-qt-usage), the tangle inventory and divergence-risk register (issue #5, docs/research/2026-12-27-tangle-inventory.md on branch research/tangle-inventory), and ADR 0001 (capi unsafe exception, CLI-first sequencing). Decided in the grilling session of issue #7.

## Decision

### C ABI: exact mirror of tangle_c.h 0.4.30

- capi/include/tangle_c.h is a byte-identical copy of vendor/tangle/tangle_c.h. Function set (tangle_triangulate, tangle_free_result), struct layouts, the struct_size versioning rule (fields only ever appended at the end), zero-based indexing, ownership rules (input caller-owned and read-only, result library-owned and released only by tangle_free_result), the options string including the refused-switch behavior, and the message buffer semantics are mirrored exactly.
- Calls are serialized by a global lock, as upstream does; the mesher is not thread-safe internally (R6).
- Upstream's own tangle_c_test.c and test_tangle_c.py compile and run unmodified against the Rust capi. They are compat tests and are not ported.

### File-based extension: tangle_femm_c.h

tangle_c.h is in-memory only and femm-qt never calls it; the FEMM path needs a file-based entry. It lives in a separate header so the mirror stays byte-identical.

- capi/include/tangle_femm_c.h declares int tangle_femm_mesh(const char* filename, TangleFemmResult* out) and void tangle_femm_free_result(TangleFemmResult* out).
- TangleFemmResult follows the tangle_c.h conventions: struct_size first, flat arrays with counts, zero-based indices, library-owned arrays released only by the free function, and a message buffer with TangleResult.message semantics (error text on failure, empty on success).
- Return codes are the upstream TangleStatus values: 0/2/3/4 as tangle_mesh_fem yields them, 1 for a bad call, 6 for internal errors.
- Arrays carried, exactly the fields host code reads (research #4, section 3): point xy plus markers, triangle vertices plus region_attrib, segment endpoints plus markers, edge pairs, pbc_pairs (node_a, node_b, type), and AGE defs as parallel fixed-layout arrays (name, format, innerAngle, outerAngle, ri, ro, totalArcLength, cx, cy, n) plus one flattened ring-index array with a per-def offset, because ring lengths vary per def.
- Input resolution reproduces tangle_mesh_fem exactly: a full filename with extension is honored, a bare base probes .fem then .fee/.feh/.fec by attribute query, and the openWithRetry policy (R15) applies. This logic lives in the core reader path, shared with the CLI; the C function inherits it.

### C++ shim: tangle_mesh.h + tangle_mesh_fem.cpp

- capi/include/tangle_mesh.h is declaration-identical to upstream tangle_mesh.h; capi/src/tangle_mesh_fem.cpp implements tangle_mesh_fem over the C ABI. femm-qt's four load_tangle_mesh.cpp bridges and script_callbacks.cpp compile unmodified; the only host-side change is the build.
- The shim reconstructs the Mesh C++ object from the C arrays: host-read fields populated, all other fields (holes, regions, pbc_twin, pbc_node_type, pbc_defs, edge_boundary) left empty and documented as not guaranteed. outMesh is cleared on entry and empty after any failure.
- On failure the shim re-emits the returned message verbatim to std::cerr, preserving the "Error:" lines meshWithReason captures and reformats. Success-path console notes (for example the openWithRetry note when a retry succeeds) are not reproduced; console text is advisory except the failure "Error:" lines (R14).
- The Mesh methods rebuildAdjacency, locateTriangle and hasEdge stay declared but are undefined in the shim: no host code calls them, and a link error is the honest signal. Implementing them would duplicate core predicate and EPS semantics outside the corpus gate.
- Marker packing and ordering are produced by the core, never reconstructed by the shim: nodes (conductor<<16)|(bmark+1) positive, segments and arcs negated (research #5, section 4), RCM ordering, 1-based region_attrib.

### Platforms and build integration

- C++17. Windows is MinGW-only, matching femm-qt's tangle build; MSVC is out of scope. Linux, macOS and FreeBSD follow the host's build scripts.
- docs/compat-femm-qt.md carries the exact CMake and link instructions: the shim .cpp plus the meshew staticlib replace the tangle_lib source list (tangle.cpp, float256.cpp). No changes to the femm-qt repository.

### Versioning and stability

- The struct_size append-only rule is kept on both result structs.
- No ABI stability promise across meshew releases; the upstream header is marked EXPERIMENTAL and so is ours. femm-qt pins an exact meshew release.
- The stable contract is behavioral: byte-identical outputs, status codes, marker packing, ordering. The compat target is the vendored 0.4.30 where it differs from femm-qt's current 0.4.28; deltas are documented.

### Sequencing

The design is fixed now; implementation follows after CLI parity per ADR 0001, in its own tickets. The Rust side stays confined to the capi crate's documented unsafe ffi module group (the facade plus its private siblings, ADR 0030).

## Considered options

- Shim reads the .fem file itself and calls the in-memory tangle_triangulate: rejected, reader semantics (R16) must exist exactly once, in the core, shared by the CLI and the compat path.
- Adding the file-based function to tangle_c.h: rejected, the mirror stays byte-identical so upstream's tests compile unmodified and the diff against vendor/ stays empty.
- Implementing the Mesh methods in the shim: rejected, no consumer exists, and locateTriangle would drag predicate and EPS semantics out of the corpus gate.
- Reproducing success-path console notes: rejected, advisory only; the failure "Error:" lines are the load-bearing part.
- MSVC support: rejected, femm-qt has no MSVC path for tangle.
- Carrying all Mesh fields over the C ABI: rejected, fields no host code reads are left empty and documented as not guaranteed; carrying them would widen the ABI for no consumer.

## Consequences

- femm-qt compiles unmodified against meshew; only its build changes. Host-visible behavior is preserved except the documented success-path console notes.
- Host code must not start reading the not-guaranteed Mesh fields without a new decision; the shim leaves them empty, not wrong.
- Inputs to the next tickets: the parity corpus must cover conductor-carrying models, AGE and PBC (issue #8); CI runs upstream's C tests against the capi, and the Windows build-and-smoke job compiles capi and shim (issue #9).


## Amendment (issue #128, capi console capture)

The triangulate failure message now mirrors the vendor ConsoleCapture
semantics (vendor/tangle/tangle_c.cpp): console lines emitted during
the call (warnings, and the quality-limit reason the pipeline reports
at its failure site) collect in a CaptureSink buffer. On a pipeline
failure the message is the captured lines plus the reason line,
unless the error is pre-reported (TangleError::reported_at_source),
in which case the capture already carries the reason text and the
message is the buffer alone; when nothing was captured the upstream
fallback "Error: meshing failed.\n" applies. Success discards the
buffer (empty message, host silent), and every ApiError path (usage,
option, stod, input validation, buildMesh, exportMesh) discards it
unread, mirroring catch(ApiError). The femm path is unchanged:
tangle_mesh_fem does not capture, so its pass-through stderr sink
stays byte-identical. This supersedes, for the triangulate path, the
earlier decision that success-path console notes are not reproduced:
they are now captured and discarded exactly like the vendor does, and
on a pipeline failure they prefix the message.
