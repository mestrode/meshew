# ADR 0014: Options carries no first_index

Status: accepted

## Context

`Options.first_index` was a transliteration of the upstream tangle
Options field: written by the -z switch (options.rs) and the FEM reader
(fem_reader.rs), read nowhere in production, in the Rust port and in
vendor tangle.cpp alike. The second Phase D architecture review (issue
#58, docs/implementation-steps.md) flagged it as dead interface
surface: every caller and test had to know a knob that does nothing,
while the writers derive the output offset from `zero_indexed` alone.
It was first recorded as the side observation of issue #52.

## Decision

- The field, its `Default` entry and the two production writes are
  deleted (issue #58). `zero_indexed` is the only index-origin
  control; the -z switch and the FEM reader keep setting it.
- Explicit evidence reduction (maintainer decision of 2026-12-29,
  ADR 0012 precedent): the differential option dumps carried
  `option first_index` on both sides; the line is dropped on both
  sides. a3_common, reader_oracle.cpp and mesh_dump.h stop printing
  it, a4_common and pipeline_oracle.cpp stop parsing it,
  writer_oracle.cpp stops setting it, and the committed golden dumps
  drop the line. The active corpus gate remains the arbiter.
- Upstream keeps the field; it is not re-ported. Future architecture
  reviews should not suggest restoring it.

## Consequences

- The public lib surface shrinks by one Options field; the compat
  surface (CLI, meshew-capi, C++ shim) never read it and stays
  byte-identical.
- No behavior change; the corpus and quality gates stay binding.
