# meshew

Glossary for the meshew port: the Rust reimplementation of the vendored tangle 0.4.30 mesher with byte-identical outputs.

## Language

**Transliteration**:
The stage-0 porting mode: one Rust function per C++ function, names derived from the C++ originals, structure mirroring the source file. The opposite of idiomatization.
_Avoid_: translation, porting (too general)

**Rung**:
One step of the fixed idiomatization ladder that follows stage 0 (error flow, module boundaries, types/ownership, naming). One rung is one PR and lands only when the corpus stays byte-identical.
_Avoid_: phase, sprint

**Byte identity**:
The property that meshew's output files (.node/.ele/.edge/.neigh/.poly/.pbc), exit codes and refusal behavior match the oracle exactly on every corpus fixture. Permanent and serial.
_Avoid_: numerical equivalence, approximate match

**Oracle**:
The C++ reference of record: the vendored tangle 0.4.30 snapshot @ 8d6adc3, built live from vendor/ in the parity job. Byte identity is always measured against this oracle.
_Avoid_: golden master, reference implementation

**Corpus**:
The fixed set of input fixtures (.poly/.fem/.feh/.fee, negative/refusal cases, the option-set matrix) that every slice and rung must reproduce byte-identically.
_Avoid_: test suite (too general), benchmark set

**Compat surface**:
The three ways host code reaches the mesher: the tangle-compatible CLI, the C ABI mirroring tangle_c.h, and the C++ tangle_mesh_fem shim. Upstream symbol and type names live in this layer only.
_Avoid_: API, interface layer

**Shim**:
The C++ tangle_mesh_fem reconstruction over the C ABI that lets femm-qt compile unmodified against the Rust port. It reconstructs data, never meshing semantics.
_Avoid_: wrapper, binding
