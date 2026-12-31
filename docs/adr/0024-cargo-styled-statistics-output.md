# ADR 0024: cargo-styled statistics output with an aligned min/max/mean grid

Status: accepted (amends ADR 0022 and ADR 0023)

## Context

Issue #88: the `-s` block shall read like cargo's console output —
styled via the anstyle/anstream stack cargo itself uses — and the
min/max/mean values of the summary lines shall stand under each other
instead of drifting with the label lengths.

## Decision

- **Grid**: the six summary lines (Areas, Angles, Aspect ratio,
  Radius ratio, Quality coefficient, Edge lengths) share one grid: a
  label column padded to the longest label, a total column (Areas
  only), then min/max/mean columns; every value token (`min=...`) is
  right-aligned, so the numbers line up vertically across lines. The
  grid is contiguous; the angle histogram follows it.
- **Labels shortened**, the formulas live in the docs (ADR 0022/0023,
  GLOSSARY): "Aspect ratio (longest/shortest edge):" -> "Aspect
  ratio:", "Radius ratio (2r/R):" -> "Radius ratio:", "Quality
  coefficient (4*sqrt(3)*A/sum(l^2)):" -> "Quality coefficient:".
- **Per-section gating**: each grid row renders when its section
  exists; the angles-gated expects are gone. An all-degenerate mesh
  shows its zero areas row instead of skipping the grid.
- **Styling** (Rung 2): anstyle palette + anstream auto-stripping.
  `Display` stays the plain block (no ANSI codes, the pin surface);
  `pub fn write_report(report, &mut dyn io::Write)` emits the styled
  block. The CLI wraps stderr, the post-hoc binary stdout
  (`anstream::stderr()` / `stdout()`), so piped, redirected and
  NO_COLOR output stays byte-identical to the plain block — an
  equivalence test pins that.
- **Palette**: bold "Statistics:" header and section labels; the
  degenerate count red when > 0; violation counts red when > 0; the
  quality score colored by band — green >= 80, yellow >= 50, red < 50.
- **Write failures**: the post-hoc binary reports a failed report
  write as its own exit code (4), distinct from the usage (1) and
  read-error (2, 3) codes of the input path; the CLI swallows the
  failure silently — a broken stderr leaves no channel to report
  through.
- Numbers keep their formatting rules (ADR 0022/0023): default
  formatting, four decimals for the acos-derived angles and the score
  sub-terms.

## Consequences

- No oracle surface moves: the corpus never passes -s, the stderr pin
  stays scoped to one run without -s, the capi never sees the block.
  The meshew-owned pins (pinned block test, post-hoc binary test)
  carry the grid layout.
- Colored output appears only on a TTY without NO_COLOR; every
  captured or piped consumer (tests, CI logs, the corpus) sees the
  plain block.
- NO_COLOR and TTY detection are anstream's own tested contract; the
  in-repo tests pin the stripping path (`ColorChoice::Never`) and the
  piped binary output, the only surfaces the pins and the corpus see.
- New workspace dependencies: anstyle (meshew-stats), anstream
  (meshew-stats for its binary, meshew-cli).
