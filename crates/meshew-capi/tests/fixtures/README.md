# meshew-capi test fixtures

These meshew-owned fixtures are original synthetic inputs, not upstream tangle
files. They make the C1 MXCSR gate (ADR 0005, issue #42) reviewable and
deterministic: the permanent matrix in `src/ffi.rs` runs every pinned state
over them and compares the complete dump for invariance against the guarded
Default result, plus exact host-word restoration on every return and error
path.

| Fixture | Coverage |
| --- | --- |
| `wedge-reader.fem` | R8/R9/R16: a sharp wedge whose two reader-discretized arcs generate intermediate points through the sin/cos rotation; the control test proves the arc points differ under round-down without the guard, so the dump invariance is the guard's work (the ADR 0005 prototype's finding on its external `wedge-reader` fixture). |
| `reader-sticky-flags.fem` | R8/R16: two half-circle arcs whose chord discretization raises the MXCSR sticky exception flags in the unguarded reader (asserted by the control test), so exact restoration is a real property of the guard. |

Both fixtures mesh successfully (rc 0) through the FEMM path, so the matrix
also covers the success export; the error paths are covered by a parse
refusal fixture and a missing base (see `src/ffi.rs`).
