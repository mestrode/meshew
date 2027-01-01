# ADR 0009: R4 naming policy - mechanical rustc conversion, cpp_ semantics prefix, free core names

Status: accepted (amended 2027-01-01, issue #110)

## Context

Rung R4 of the idiomatization ladder (issue #36, ADR 0001) renames every
identifier to Rust conventions without behavior change. The verified debt on
main (de755d9): 616 rustc lint findings (138 camelCase functions, 276
camelCase locals, camelCase struct fields, the lowercase types `float256` and
`u256`, the `TANGLE_*` enum variants), `#![allow(non_snake_case)]` in 20 files
across all three crates and `non_camel_case_types` allowances in float256.rs
and meshew-io mesh.rs. Constants are already SCREAMING_SNAKE_CASE
(`non_upper_case_globals` is clean; verified, not assumed).

Two decisions needed a policy rather than a mechanical conversion: the
`cpp_` prefix on the compat kernels, and how far upstream-derived names are
freed into idiomatic Rust names.

## Decision

1. Mechanical baseline. Every function, method, variable, parameter and
   struct field receives exactly the rustc lint suggestion (snake_case).
   Types and enum variants convert to upper camel case: `float256` ->
   `Float256`, `u256` -> `U256`, `TANGLE_ERR_NO_FILE` -> `TangleErrNoFile`.
   The conversion is applied with string and char literals masked, so every
   user-visible text (usage, reason texts, warnings, summaries) stays
   byte-identical.

2. The `cpp_` prefix stays, on exactly the functions that exist to reproduce
   C++ standard-library semantics where the Rust or std equivalent differs:
   `cpp_sort_by` and `cpp_heap_sort_by` (std::sort introsort with its exact
   tie behavior and heap fallback), `cpp_int_cast` (the GCC x86-64
   cvttsd2si floating-to-int cast), `cpp_clamp`, `cpp_min`/`cpp_max`
   (std::min/std::max argument and NaN semantics), `cpp_lround` (std::lround
   saturation). The prefix marks the semantic contract, not upstream naming.
   The internals of the cpp_sort module mirror libstdc++ implementation
   steps, not C++ API semantics; the module name already marks them, so they
   get plain snake_case names (`introsort_loop`, `unguarded_partition`,
   `move_median_to_first`, ...). Decided once, applied consistently: no new
   prefixed names, no prefixed name dropped.

3. Free core names beyond the mechanical conversion, each with its reason:
   - `iPrefix` -> `starts_with_ignore_ascii_case`: the C++ name abbreviates
     "case-insensitive prefix"; the idiomatic Rust name mirrors the std
     `eq_ignore_ascii_case` family.
   - `buildV2T` -> `build_v2t`: V2T is one domain token (the
     vertex-to-triangle adjacency map, see GLOSSARY); rustc's `build_v2_t`
     would split the token. The followers `v2tDrop`/`v2tAddCurrent` convert
     mechanically to `v2t_drop`/`v2t_add_current`, consistent with the token.
   - `appendDefaultfloat` -> `append_defaultfloat`: the name carries the
     C++ `std::defaultfloat` format family (one of the two formatter
     families, an ADR 0001 invariant), consistent with the existing
     `defaultfloat6` helper; it is not a Rust concept to translate.

4. `TangleStatus` variants rename to upper camel case (`TangleOk`,
   `TangleErrUsage`, `TangleErrNoFile`, `TangleErrParse`, `TangleErrMesh`,
   `TangleErrOption`). Enum variants live in the type namespace in Rust;
   the exit-status vocabulary is the `#[repr(i32)]` discriminant, which is
   unchanged, as are the exit codes the CLI maps it to.

5. Collision rule: where the mechanical suggestion collides with an
   existing binding in the same scope, or shadows a parameter that later
   lines read, the renamed local gets a descriptive name instead. Two cases
   exist. The refine.rs seed-estimation loop binds both `h` (the local
   feature size) and `H` (the background size); `H` becomes `bg` there,
   while the other `H` (the triangle-mean background size in the CDT loop)
   takes the mechanical `h`. In predicates.rs `orient2d_xy` the mechanical
   `ax`/`ay`/`bx`/`by` are the parameter names, which the body reads again
   after the edge-vector locals bind, so those locals take the edge-vector
   names `ab_x`/`ab_y`/`ac_x`/`ac_y` (and `f_ab_x`.. for the float256
   block); `orient2d` and `inCircle` have point parameters and keep the
   mechanical `ax`..`m`. A per-function audit over the original sources
   (old and new name both occurring in one function body) surfaced exactly
   these cases; every other hit was a field access (`opts.min_angle`,
   `s.pbc_type`, `.x`), a closure parameter, or a comment naming the C++
   algorithm, none of which a local rename can capture.

6. Single-letter math locals take the lowercase suggestion (`Ax` -> `ax`,
   `M` -> `m`, `L` -> `l`); shadowing a same-named parameter preserves the
   nearest-preceding-binding semantics, and the corpus plus the seam pins
   verify the result.

## Consequences

- Upstream symbol names now live only in comments that explicitly cite the
  vendor source, and later in the Phase C compat layer (ADR 0002), which is
  out of scope here.
- docs/r4-rename-record.md maps every old name to its new name and module
  and is the review artifact for the call-site adjustments in the seam-pin
  tests; test expectations and SHA-256 manifests are unchanged.
- rustc lints and clippy enforce conformance from now on; all naming
  allowances (`non_snake_case`, `non_camel_case_types`) are removed in this
  rung.
- No deviation from the oracle is introduced; the corpus is the arbiter.


## Amendment (2027-01-01, issue #110): `vert_tri` -> `tri_hint`

Decision 3 (free core names beyond the mechanical conversion) gains one
more entry. The refine state field `vert_tri` (upstream `vertTri`,
mechanically converted in rung R4) becomes `tri_hint`: the mechanical
name describes storage (one triangle index per vertex), not purpose. The
field is a point-location hint seed, not the `V2t` vertex-to-triangle
adjacency (ADR 0011), and a storage-describing name invites exactly that
confusion. The rename rides the issue #110 concern-struct rung, which
groups the field into the refiner's encroach-grid state; the corpus and
the seam pins stay byte-identical.
