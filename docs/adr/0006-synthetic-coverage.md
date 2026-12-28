# ADR 0006: Synthetic coverage for unavailable legacy fixtures

Status: accepted

Date: 2026-12-28

## Context

The 17 exact historical battery files are unavailable from the pinned sources. Recently located external copies have no available redistribution terms. Treating filename sourcing as the coverage goal does not improve the active corpus and can imply equivalence that synthetic inputs do not establish.

ADR 0003 already permits meshew-owned synthetic fixtures mapped to divergence risks. The maintainer has now chosen risk-based synthetic coverage as the required path. Both `.poly` and `.fem` behavior remain in scope.

## Decision

1. Stop sourcing the 17 exact legacy files. Preserve their names only as historical behavior references. Do not claim exact legacy parity or complete historical-battery coverage.
2. Use risk-based synthetic coverage as the corpus expansion policy. Do not create one nominal synthetic counterpart per missing file.
3. Maintain `tests/parity/coverage.md` as the R1-R16 coverage map. Every risk shall be marked covered, partial, indirect, deferred, or accepted limitation, with evidence and a next action.
4. Every new synthetic fixture shall have:
   - a deterministic meshew-owned generator;
   - a distinct synthetic filename;
   - original or derived-source provenance, including modifications;
   - explicit copyright and redistribution license evidence;
   - SHA-256 and expected generated-output SHA-256 where generated at parity time;
   - R-number and legacy-behavior mappings where applicable;
   - oracle-derived exit, refusal, and output expectations;
   - no network dependency at parity time; and
   - no changes under `vendor/`.
5. Prefer original geometry. Derived fixtures are allowed only when the source license permits redistribution and all required notices are preserved. External files without redistribution terms shall not be committed or downloaded by CI.
6. Cross-fixture properties, such as duplicate-cleanup invariance, require an explicit output relation or focused test. Independent oracle/candidate cases do not prove them. A runner relation compares oracle-left versus oracle-right and candidate-left versus candidate-right for every repetition, including statuses and complete output trees. Filtered runs report skipped relations explicitly.
7. The first slice adds `clean-sort-ties.poly`, `age-pbc-base.fem`, and `age-pbc-duplicate.fem`, with an explicit base-versus-duplicate cleanup-invariance relation.
8. Amend the declared coverage limitation in ADR 0003, the legacy-fixture policy in `docs/implementation-steps.md`, the glossary, and `coverage_limitation` in `tests/parity/manifest.json`.
9. Issue #14 is repurposed rather than reported as completed exact sourcing. It remains open until the coverage map and first slice are complete, R5 and R12 have explicit dispositions, the C1/C2 deferrals remain recorded, and both `.poly` and `.fem` historical behavior scenarios have been reviewed.

## Remaining dispositions

- R5: the unordered-container audit is complete (see `tests/parity/audit-r5-unordered-containers.md`); no output-relevant unordered iteration exists, so no encroachment-cell fixture is required.
- R12: the spike found no CLI-reachable Steiner-cap refusal at `q<=33.8` (see `tests/parity/spike-r12-steiner-cap.md`); the limitation is explicitly accepted. The pipeline-level `min_angle=61` unit test remains the covering evidence for the refusal path.
- The `.poly`/`.fem` historical behavior review is complete (see `tests/parity/historical-behavior-review.md`): the 17 unavailable names remain behavioral references, every source-documented behavior maps to active evidence or to the R12 accepted limitation (including the upstream `test_orig` Steiner-budget residual), and no nominal synthetic counterpart is required.
- R8 belongs to C1 under ADR 0005. R14 and R15 belong to C1/C2 and require compat harnesses, not just fixtures.
- R2 remains an accepted non-C-locale limitation under ADR 0003.

## Considered options

- Continue sourcing exact files: rejected because authoritative bytes are unavailable or redistribution terms are missing.
- Create 17 same-name synthetic substitutes: rejected because it implies false historical equivalence.
- Download external fixtures during CI: rejected because it adds network dependence and unresolved redistribution rights.
- Claim full historical parity from synthetic coverage: rejected because the corpus proves only its declared behaviors.

## Consequences

- Corpus growth is driven by documented risks and interactions.
- Parity claims remain limited to active manifest coverage and the declarations in `tests/parity/coverage.md`.
- Exact legacy filenames no longer block implementation.
- Deferred compat and FP-environment limitations remain visible instead of being hidden by synthetic coverage.
- Issue #14 tracks behavioral coverage and explicit gap dispositions, not file sourcing.

## References

- ADR 0002: Compat layer contract
- ADR 0003: Byte-parity harness and corpus design
- ADR 0005: MXCSR compatibility boundary
- Issue #5: tangle 0.4.30 inventory and byte-identity risk map
- Issue #14: risk-mapped synthetic coverage
