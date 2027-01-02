# ADR 0030: module nesting convention

Status: accepted (amended 2027-01-02, issue #131)

## Context

After the architecture rungs #106 (pipeline stage modules), #78 (refine.rs
split into the refine/ module group), #108 (constraints phases), #110
(concern structs + topology rename) and #111 (slim core re-exports), the
meshew core crate has about 20 flat stage modules plus exactly one nested
group: refine/ with private children (encroach.rs, quality.rs, lfs.rs) and
a single facade export refine_quality. The follow-up question for every
future split rung is whether more modules should be nested the same way.
This ADR records the convention so future split rungs apply it without
re-litigating the design (issue #115).

The convention's first application is ADR 0029 (issue #77, PR #116):
fem_reader.rs (1,438 lines, meshew-io) became the fem_reader/ module group
of private siblings behind the unchanged meshew_io::fem_reader paths.

## Decision

1. Nest only private subtrees. Children qualify when they exist solely to
   serve one parent stage: no sibling imports them, no independent public
   seam. refine/{encroach,quality,lfs}.rs are the model case.
2. Keep peers flat. The stage modules mirror the pipeline stage table;
   that flatness is information. No pipeline/ grouping of stage modules.
3. Depth cap: 2 levels below crate root (crate::stage::internal). Deeper
   nesting taxes diffability against tangle.cpp and pure-move verification
   (normalized line comparison) without architectural benefit.
4. Mechanics: private mod children, parent re-exports, crate root keeps
   one thin facade entry per stage (post-#111 lib.rs shape). Nesting stays
   invisible in the public API. mod.rs style (current tree) or 2018-style
   (refine.rs + refine/) are both fine; pick one per group and do not
   churn.
5. Every nest lands as a pure-move rung: corpus gate (130 cases / 522
   invocations byte-identical) + normalized line comparison +
   crate::-qualified intra-doc links after moves (lesson from #92).

Scope: the convention applies to every crate in the workspace where
module splits occur (meshew core, meshew-io and meshew-capi).

Candidate assessment (snapshot at 96d9d76; #66/#77 dispositions updated
after they landed on main):

- fem_reader.rs (meshew-io, 1,438 lines, #77): landed as the fem_reader/
  module group (PR #116, ADR 0029), the first application of this
  convention; the #66 dedup landed first (PR #117) as sequenced.
- constraints.rs (791 lines at the snapshot): not yet. Phases are methods
  post-#108. Revisit past about 1,000 lines or when a second private
  concern emerges. ear_clip.rs stays flat deliberately (independent test
  seam).
- delaunay.rs (626), clean.rs (500), pbc.rs (458): below threshold at the
  snapshot. Revisit after #64 profiling.
- writers.rs (meshew-io, 582 lines): no. The eight writers are format
  peers behind the outputs.rs seam; a writers/ directory adds depth
  without hiding anything.
- number_format.rs, strtod.rs, predicates.rs, cpp_sort.rs: frozen
  invariants (R1/R3/R4), no splits.

## Consequences

- Future module-split issues cite this ADR and declare per child:
  nested (private internal) or flat (peer/seam).
- ADR 0029 (the fem_reader module split) is the first applied instance of
  this convention and cites the refine/ pattern of issue #78.
- This ADR is a docs-only rung: no source code changes, no corpus gate
  impact.
- Changing any convention point (including the depth cap) requires an
  amendment to this ADR, never a silent change.

## Amendment (2027-01-02, issue #131): the capi crate is in scope

Issue #131 applies the convention to the meshew-capi crate: ffi.rs
(1,083 lines) becomes the facade of a private module group, the mxcsr,
sinks, result and inner siblings behind the unchanged four extern "C"
entry points. The depth cap (point 3) holds for the introduced nesting:
the group sits exactly two levels below the crate root
(crate::ffi::<child>). The pre-existing inner mod mxcsr (platform
read/write) and MxcsrGuard moved verbatim into the mxcsr sibling and now
sit at crate::ffi::mxcsr::mxcsr (level 3) as a mechanical pure-move
consequence; the cap's rationale (diffability, pure-move verification)
is unaffected. The C ABI surface is
unchanged; the corpus gate, the compat tests and the normalized line
comparison arbitrate the pure movement.
