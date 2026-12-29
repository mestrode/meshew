# ADR 0010: parse_options in the meshew core (amends ADR 0007)

Status: accepted

## Context

ADR 0007 moved the CLI surface (parseOptions, printUsage, tangleMain,
platformMain) from the meshew lib to the meshew-cli crate, and states that
the femm-qt compat layer (Phase C) builds on meshew-io types plus the core.
Phase C1 (issue #42) needs the switch-to-Options mapping: upstream
tangle_c.cpp calls parseOptions (tangle.cpp) after its own checkSwitches, so
the C ABI entry shares the option parser with the CLI. Two properties forced
a decision:

- The capi must not abort the host process where std::stod would throw (a
  huge q-number overflows); upstream tangle_triangulate catches the exception
  and returns TANGLE_ERR_INTERNAL, so the shared parser must report the
  failure instead of terminating.
- Depending on meshew-cli from meshew-capi would break ADR 0007's stated
  Phase C dependency direction (meshew-io types plus the core).

Maintainer decision of 2026-12-29: the CLI and the compat layer should both
use the lib (core).

## Decision

- meshew::parse_options(switch_str) -> Result<Options, OptionsNumberError>
  lives in the meshew core (crates/meshew/src/options.rs), mirroring
  upstream parseOptions in tangle.cpp, which main() and tangle_c.cpp share.
  The number conversion classifies the std::stod failure kinds
  (invalid_argument, out_of_range) instead of terminating.
- meshew-cli keeps its public parse_options(switch_str) -> Options wrapper
  with the exact C++ terminate-and-abort behavior of upstream main() (an
  uncaught exception); the CLI binary behavior is byte-identical.
- meshew-capi maps OptionsNumberError to TANGLE_ERR_INTERNAL with the
  message "Error: internal error: stod\n", exactly as the C++ call site
  behaves (catch(const std::exception&) with what() == "stod").
- This amends ADR 0007's placement of parseOptions; the rest of the CLI
  surface (printUsage, tangleMain, platformMain) stays in meshew-cli.

## Considered options

- meshew-capi depends on the meshew-cli lib: rejected, breaks the stated
  Phase C dependency direction and still requires the Result refactor.
- meshew-capi implements its own switch parser: rejected, duplicates the
  switch-to-Options semantics the port keeps in exactly one place.

## Consequences

- The seam-pin comments citing the R2 placement are updated to cite this
  ADR.
- The corpus and the CLI seam pins gate the move; no behavior changes.
