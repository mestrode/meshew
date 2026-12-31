# ADR 0027: angle histogram with obtuse bins

Status: accepted (amends ADR 0022)

## Context

ADR 0022 fixed the angle histogram at six bins ending in [60,90]
degrees, with the last bin as the catch-all. Right angles, mildly
obtuse angles and near-degenerate slivers up to 180 degrees all count
together there, so the block cannot say how obtuse the mesh is; only
the Angles max token separates it. The quality-criteria discussion
(issue #95, 2026-12-31) held the maximum angle to be the more harmful
failure mode — large angles hurt the stiffness conditioning and the
gradient accuracy more than small ones — and asked the histogram to
separate them.

## Decision

- The histogram grows from six to nine bins:
  [0,10), [10,20), [20,30), [30,45), [45,60), [60,90), [90,120),
  [120,150), [150,180] degrees.
- Every edge carries a decision threshold: 10 the disaster zone, 20
  the tangle default (-q20), 30 the FEMM target, 45/60 good and
  equilateral, 90 the obtuse boundary, 120 the max-angle rule of
  thumb, 150 the sliver mark (a 150-degree triangle forces a minimum
  angle below 15 degrees, but the max angle hurts conditioning
  independently).
- [a,b) semantics throughout; the last bin stays the catch-all and
  includes 180, which is unreachable in practice because degenerate
  triangles contribute no angles.
- An exact right angle moves from the old [60,90] catch-all to
  [90,120): acos(0) is the f64 pi/2 and 180*pi/2/pi cancels to exactly
  90.0, so the [a,b) boundary decides.
- At most one angle per triangle exceeds 90 degrees, so the three
  obtuse bins count triangles directly.
- The ADR 0024 palette extends to the bins: red counts in [0,10) and
  [150,180], yellow in [10,20) and [120,150), each only above zero;
  the good bins never style. The stripped-styled equivalence contract
  is unchanged.
- No score change (the quality coefficient already covers shape), no
  weak-spots change, no oracle path: the parity corpus never passes
  -s and never compares stderr.

## Consequences

- ANGLE_BIN_EDGES becomes [f64; 10] and AngleHistogram carries nine
  counts; add walks the edges generically instead of a hardcoded bin
  count.
- The Display pins (block format, palette, post-hoc roundtrip) move
  with the new line; the scalene fixture's right angle now pins
  [90,120), and a new sliver fixture (base height 0.13, base angles in
  (14, 15) degrees, apex in (150, 152)) pins the two bins the old
  catch-all hid, with bin membership proven by tangent bounds instead
  of exact boundary values.
- The array length is part of the public AngleHistogram type; the
  crate is publish = false, so no consumer exists.
