# ADR 0028: lookup-only ordered-to-unordered container swaps

Status: accepted (amends ADR 0008)

## Context

ADR 0008 recorded the R3 container policy: every unordered container is
lookup-only, every iterated container is ordered, and the port mirrors the
vendor's unordered_set/unordered_map vs set/map choices site by site.
Issue #64 item 1 priced the swap lever and gated it behind Phase E
profiling and an explicit decision. The maintainer took that decision on
2027-01-01 (PR #98) for the subset of sites that are provably lookup-only:
production behavior never observes container order there, so the swap is
byte-neutral and the ADR 0001 gate never breaks. No oracle, toolchain, or
parity evidence is replaced, so this is not a re-baselining. The site list
and the harness sort live in the R5 audit amendment
(tests/parity/audit-r5-unordered-containers.md, 2027-01-01); the
mechanical gate (ADR 0015) now denies iterating uses of the swapped
public field names in every production file.

## Decision

- The vendor-mirror sentence of ADR 0008 is amended: the port mirrors the
  vendor's container choice at every site where iteration order is
  observable. At sites that are lookup-only (contains/get/insert/remove/
  entry/len, never iterated), HashMap/HashSet are the deliberate choice
  regardless of the vendor's container: order is unobservable there and
  lookups are O(1).
- The ADR 0001 invariant is unchanged and binding: ordered containers
  carry every iteration that feeds output (crossed_set, enclosed,
  adj_map, vert_segs, stamp_edges, pbc_boundaries, the fem_reader
  AGE/PBC maps, the stats maps).
- The swap set is closed and enumerated in the R5 audit amendment.
  Extending it requires the issue #64 disposition (profiling evidence
  first) and an amendment to this ADR, never a silent change.

## Consequences

- ADR 0008's container section reads as amended; the R3 rung's historical
  record stays untouched.
- stamp_edges stays ordered deliberately: item 1's named scope is partial
  because its iteration order surfaces in the .tstamp output.
- The recorded decision the glossary's re-baselining entry demands for
  container changes is this ADR.
