# ADR 0031: console line events instead of core printing

Status: accepted (issue #124)

## Context

The transliterated core printed its progress and warning lines directly
with eprintln!/eprint! (19 sites across options, pipeline, clean,
constraints, delaunay, pbc, reorder and refine). That puts text
formatting and the destination inside the meshing core: neither the CLI
nor the capi compat layer owns its console behavior, and the vendor C
interface captures console text on failure (tangle_c.cpp
ConsoleCapture), which the Rust capi cannot reproduce without a seam.
Issue #124 restructures console output so the core no longer prints
texts itself. Behavior stays byte-identical in this rung; the known
divergences (non-quiet-gated warnings escaping to the host stderr on
the capi) are deliberately NOT fixed here.

## Decision

1. Semantic events, not text. The core emits LineEvent values
   (meshew_io::console), one variant per logical vendor line, with raw
   payloads only, never preformatted text. Multi-statement vendor
   blocks (the estimator line) are one variant.
2. One sink trait, explicit threading. ConsoleSink (single emit method)
   lives in meshew-io, the zero-dependency crate where
   number_format::defaultfloat6 already lives. The sink travels as an
   explicit &mut dyn ConsoleSink parameter through the core call
   cascade; the Refiner carries it as a struct field. No globals, no
   new crate.
3. Adapters own sinks and rendering. render_line in meshew-io maps an
   event to the exact vendor bytes (defaultfloat6 wherever the vendor
   used std::cerr's default formatting, issue #74). The cli's
   StderrSink and the capi's pass-through HostStderrSink both render
   through it and write to stderr, so no text is duplicated and the
   capi needs no dependency on the cli. The capi's vendor-matching
   capture/null sink is a separate compat rung with an ADR 0002
   amendment.
4. Gates stay at the site. Every if !quiet / if !opts.quiet condition
   is preserved verbatim; only the print call becomes sink.emit(...).
   outputs.rs and the error texts (TangleError/report_error) are out of
   scope in every rung.
5. Verification. Renderer unit tests pin every event text
   byte-exactly; the existing cli process pins, seam pins and the
   parity corpus stay unchanged and green.

Rungs: rung 1 (this ADR) = the io console module + all meshew-core
sites + the cli stderr sink + the capi pass-through sink. Rung 2 (own
issue) = the meshew-io print sites (readers/writers/file_io). Compat
rung (own issue) = the capi ConsoleCapture mirroring.

## Amendment (issue #126, rung 2)

Rung 2 converted the three in-scope meshew-io print sites: the
poly_reader.rs arc-angle clamp, the file_io.rs lock-retry note and the
writers.rs cannot-open note now emit the LineEvent variants
ArcAngleClamped, OpenRetrySucceeded and CannotOpenOutput over the same
ConsoleSink trait, with render_line arms and byte-exact pins. The sink
threads through the io call cascade (open_with_retry, open_output and
every write_* function, read_node_file/read_poly_file, read_fem_file,
intake::read_input); outputs.rs signatures thread it as well, but its
own print sites and texts stay unchanged, as do the error texts
(TangleError/report_error). The meshew-stats post-hoc binary gained its
own pass-through stderr sink, because reader notes reached its stderr
via the old io eprintln! and must stay byte-identical. The capi keeps
the rung-1 pass-through sink; the known capi divergences remain for the
compat rung.


## Amendment (issue #128, compat rung)

The compat rung mirrors the vendor ConsoleCapture on the capi
triangulate path. A CaptureSink in meshew-capi collects every event
line (render_line plus newline) into one buffer for the whole
tangle_triangulate call, replacing the pass-through sink at the two
emission sites (parse_options, run_mesh_pipeline). The buffer is
discarded on success (the vendor clears its capture) and on every
ApiError path (the vendor catch(ApiError) discards it too); on a
pipeline failure the failure message assembles from the buffer plus
the reason line, with the upstream fallback when nothing was
captured. The femm path keeps the pass-through HostStderrSink because
tangle_mesh_fem does not capture. Decision point 4 of this ADR is
amended at exactly one site: the quality-limit reason
(refine/quality.rs) now travels as the LineEvent variant
QualityLimitReached { max_steiner, left } instead of a direct
report_error print, because the vendor prints that reason inside the
refinement step and the capture must pick it up. The TangleError
reason text stays owned at the emitting site, and a unit test pins it
byte-identical to the rendered event. The other report_error sites
(cli boundary, poly_reader companion-node) stay direct prints on
paths where the vendor also prints without capture. ADR 0002 carries
the message-assembly amendment.
