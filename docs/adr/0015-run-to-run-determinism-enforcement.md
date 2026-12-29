# ADR 0015: Run-to-run determinism enforcement

Status: accepted

## Context

meshew's outputs must be deterministic: the same input, the same binary, and the same pinned toolchain must produce byte-identical outputs on every run. The R5 audit (tests/parity/audit-r5-unordered-containers.md, issue #14) verified by inspection that every HashMap/HashSet in production code is membership- or lookup-only, that all output-feeding iteration runs over ordered containers, and that no wall-clock or randomness source reaches any output. Rust's default hasher is seeded per process, so a single future iterating use of an unordered container would silently make outputs vary from run to run.

Two gaps remained after the audit:

1. The reopen condition ("reopen R5 only if an iterated unordered container is introduced") relied on review discipline; nothing mechanical rejected such a change.
2. Repeat determinism was exercised by two synthetic cases only (synthetic-shift-roundtrip-determinism, repeat 3; synthetic-clean-sort-ties-default, repeat 2). The remaining active cases ran once, so a nondeterminism regression outside those two fixtures would pass the corpus.

## Decision

- The corpus gates run-to-run determinism on every active case. tests/parity/manifest.json declares a top-level `default_repeat: 2`; run_parity.py falls back to it for every case without an explicit `repeat`, and per-case entries keep overriding. The runner's existing repetition semantics compare both oracle and candidate output trees against the first repetition, and every repetition is a separate process, so cross-process hash-seed variation is covered.
- The R5 audit invariant is enforced mechanically. tests/parity/check_unordered_containers.py scans the production sources (crates/*/src) and fails on iterating uses of HashMap/HashSet identifiers and on wall-clock or randomness sources (RandomState, DefaultHasher, SystemTime, Instant, rand::, getrandom, thread::spawn). std::time::Duration and std::thread::sleep stay allowed: they read no clock and introduce no scheduling order. The gate is fail-closed, runs in the CI parity job, and its regressions live in tests/parity/test_check_unordered_containers.py.
- Budget evidence (ADR 0003 requires measured data for budget changes): the full active corpus measured 130 cases, 266 invocations, 72.9 s on the cx23 build server on 2026-12-29. The doubled corpus stays near two and a half minutes, far inside the 20-minute CI parity budget.

## Consequences

- A PR that introduces an iterating unordered container or a wall-clock/randomness read in production code fails CI until R5 is reopened deliberately and the gate is extended.
- The corpus runtime roughly doubles; the measured headroom absorbs it.
- Per-case `repeat` remains the override mechanism for higher-repeat cases.
- The gate is name-based and conservative: it can over-report (for example a same-named non-hash binding in the same file). Findings are resolved by renaming or by reopening R5, never by silently weakening the gate.
