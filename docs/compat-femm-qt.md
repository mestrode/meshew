# Building femm-qt against meshew (compat-femm-qt)

How a femm-qt build consumes the meshew port instead of its bundled tangle
sources. The contract is ADR 0002: the femm-qt repository does not change,
only its build does; the host sources (the four solvers'
`load_tangle_mesh.cpp` bridges and libfemm's `script_callbacks.cpp`) compile
and link unmodified against the shim plus the meshew staticlib.

Status: implemented. The Linux recipe is verified end to end by the
`shim-compat` CI job and the behavioral round-trip
`crates/meshew-capi/tests/shim/roundtrip.cpp` (issue #43). On Windows the
`windows-smoke` job compiles the shim and runs the round-trip against the
staticlib with the same native libs (smoke step 3); a full femm-qt CMake
build on MinGW is not CI-covered (the smoke job carries no Qt), the CMake
path below is platform-aware and documented for it.

## What replaces what

femm-qt builds its `tangle_lib` from `tangle/tangle.cpp` and
`tangle/float256.cpp` (top-level `CMakeLists.txt`, "Tangle mesher").
Against meshew, both are replaced by:

- the shim `crates/meshew-capi/src/tangle_mesh_fem.cpp`: implements
  `tangle_mesh_fem` (declared in `tangle_mesh.h`) over the C ABI by calling
  `tangle_femm_mesh` (tangle_femm_c.h) and reconstructing the Mesh C++
  object from the C arrays;
- the meshew staticlib (`target/release/libmeshew_capi.a`, named
  `meshew_capi.lib` on the windows-gnu target): the Rust core
  behind the C ABI, including the file-based FEMM entry and the MXCSR guard
  (ADR 0005; the shim adds no MXCSR code of its own).

The headers femm-qt's host sources include come from the meshew checkout:
`crates/meshew-capi/include/tangle_mesh.h` is a byte-identical copy of the
upstream header (a permanent test compares them), so the unmodified host
sources see the same declarations as before.

## Prerequisites

- A meshew checkout at the exact git ref femm-qt pins (the tag numbering
  scheme for published pins is a separate, pending decision; until then pin
  a commit).
- Rust toolchain per meshew's `rust-toolchain.toml`, then:

      cargo build -p meshew-capi --release

  which produces `target/release/libmeshew_capi.a` (`meshew_capi.lib` on
  the windows-gnu target).
- C++17 and CMake >= 3.20 (femm-qt's own requirements). Windows is MinGW-w64
  only, matching femm-qt's tangle build; MSVC is out of scope (ADR 0002).

## The CMake change

In femm-qt's top-level `CMakeLists.txt`, replace the `tangle_lib` block:

    # --- Tangle mesher (MIT, self-contained: tangle + float256) ---
    add_library(tangle_lib STATIC
        "${TANGLE_DIR}/tangle.cpp"
        "${TANGLE_DIR}/float256.cpp"
    )
    target_include_directories(tangle_lib PUBLIC "${TANGLE_DIR}")
    target_compile_definitions(tangle_lib PRIVATE TANGLE_AS_LIBRARY)

with:

    set(MESHEW_DIR "" CACHE PATH "Root of the meshew checkout")
    set(MESHEW_NATIVE_LIBS "" CACHE STRING
        "Native libs from rustc --print native-static-libs, semicolon-separated; MinGW needs them")
    # The staticlib artifact name is target-dependent: libmeshew_capi.a on the
    # Unix targets, meshew_capi.lib on windows-gnu (MinGW).
    if(WIN32)
        set(MESHEW_CAPI_LIB "${MESHEW_DIR}/target/release/meshew_capi.lib")
    else()
        set(MESHEW_CAPI_LIB "${MESHEW_DIR}/target/release/libmeshew_capi.a")
    endif()
    add_library(tangle_lib STATIC
        "${MESHEW_DIR}/crates/meshew-capi/src/tangle_mesh_fem.cpp"
    )
    target_include_directories(tangle_lib PUBLIC "${MESHEW_DIR}/crates/meshew-capi/include")
    target_link_libraries(tangle_lib PUBLIC
        "${MESHEW_CAPI_LIB}"
        $<$<PLATFORM_ID:Linux>:pthread>
        $<$<PLATFORM_ID:Linux>:dl>
        $<$<PLATFORM_ID:Linux>:m>
        ${MESHEW_NATIVE_LIBS})
    target_compile_definitions(tangle_lib PRIVATE TANGLE_AS_LIBRARY)

and configure with the path to the meshew checkout:

    cmake -S . -B build -DMESHEW_DIR=/path/to/meshew

Nothing else in the femm-qt build changes: `tangle_lib` keeps its name, its
PUBLIC include export (now the meshew headers) and its consumers (the four
solvers, libfemm, femm_ipc). `TANGLE_AS_LIBRARY` stays; the shim has no CLI
entry point to compile out, and the define is inert for it.

The exact edit above is carried as a patch pinned to the femm-qt ref the CI
verifies: `crates/meshew-capi/tests/shim/femm-qt-tangle-lib.patch` against
dcm3c/femm-qt @ 7314bf9077b65bee1932a04d924cc545c377f754.

## Linking on Windows (MinGW)

The Rust staticlib depends on a small set of native libraries that rustc
reports when asked. Print them during the meshew build:

    RUSTFLAGS="--print native-static-libs" cargo build -p meshew-capi --release

and pass everything after "native-static-libs:" to the CMake configure
as `MESHEW_NATIVE_LIBS`, semicolon-separated (names without a leading "-"
as `-l<name>`, tokens with a leading "-" as-is):

    cmake -S . -B build -DMESHEW_DIR=/path/to/meshew \
        -DMESHEW_NATIVE_LIBS="-l<name>;-l<name>;..."

The same resolution, artifact probe included, is scripted in
`crates/meshew-capi/tests/shim/capi-link-flags.sh`, which is what meshew's
`windows-smoke` CI job uses to link both the C API test and the shim
round-trip against the staticlib.

## What the shim guarantees

- `tangle_mesh_fem` clears `outMesh` on entry; after any non-zero return the
  mesh is empty, never stale.
- Populated (the fields femm-qt host code reads, research #4 section 3):
  `vertices` (x, y, marker, id = index), `triangles` (v, region_attrib),
  `segments` (v0, v1, marker), `edges`, `pbc_pairs`, `age_defs` with
  their `innerNodes`/`outerNodes` rings.
- Left empty and NOT guaranteed (ADR 0002): `holes`, `regions`,
  `pbc_twin`, `pbc_node_type`, `pbc_defs`, `edge_boundary`. Host code
  must not start reading them without a new decision.
- Marker packing (nodes `(conductor<<16)|(bmark+1)` positive, segments and
  arcs negated), RCM ordering and the 1-based region attribute are produced by
  the core and carried over unchanged; the shim never reconstructs them.
- Return codes: 0 success, 2 file not found, 3 parse error, 4 meshing failed
  (the upstream TangleStatus values), plus 1 for a bad call and 6 for
  internal errors from the C ABI.
- On failure the message returned by the C ABI is re-emitted verbatim to
  std::cerr, preserving the "Error:" lines femm-qt's `meshWithReason`
  captures and reformats. Success-path console notes (for example the
  openWithRetry note) are not reproduced.
- `rebuildAdjacency`, `locateTriangle` and `hasEdge` stay declared but
  undefined: no host code calls them, and the link error is the honest
  signal.
