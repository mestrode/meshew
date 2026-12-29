# Seam-pin output manifests (issue #32)

This directory holds the output manifests of the lib-seam characterization
pins (crates/meshew/tests/seam_pin.rs). Per the glossary, an output
manifest is the complete sorted set of relative output filenames with
their bytes; here every entry records the file size and SHA-256 instead of
the bytes themselves, so no upstream or femm-qt output bytes are committed
under the project license.

## Format

One manifest file per case, line-based:

- case_id, fixture, fixture_source, input_name: case metadata.
- args: the exact arguments of the oracle invocation (argv[0] excluded).
- expected_status: the oracle exit status as a TangleStatus name.
- output entries: relative name, size in bytes, SHA-256.
- Refusal cases carry expected_status and no output entries: the oracle
  left no output files.

The pin test rewrites the single non-option argument (the input) to the
absolute path of its fixture copy in a scratch directory, so the test
needs no working-directory change; options, output names, sizes, and
hashes are exact.

## Oracle provenance and run log

All expected values are derived from the live C++ oracle, never from the
Rust port:

- Source: vendor/tangle @ 8d6adc341347e023d6cc20e7418e4e98d1ca1da2
  (dcm3c/tangle, MIT), the oracle of record per tests/parity/manifest.json.
- Build: g++ -O3 -std=c++17 -static -o tangle tangle.cpp float256.cpp -lm
- Toolchain: g++ (Debian 12.2.0-14+deb12u1) 12.2.0, Python 3.11.2
- Oracle binary SHA-256:
  8d159af6bc4b308e1cc4eee99676d4baaac3a93c18d45be581d320f2743d446c
- Environment: build server (cx23), Debian 12, LC_ALL=C
- Run date: 2026-12-29 (UTC)

Each case ran in an isolated scratch directory holding only the fixture
under the recorded input_name. The recorded arguments, statuses, and
output hashes are the observed oracle results:

| Case | Arguments | Exit | Outputs |
| --- | --- | --- | --- |
| upstream-baseline-myExample | -pq30 -e -Q myExample | 0 | .1.edge .1.ele .1.node .1.poly |
| femm-qt-baseline-age_sector | age_sector.fem | 0 | .edge .ele .node .pbc |
| femm-qt-baseline-pbc_oneseg | -Q pbc_oneseg.fem | 3 | none |
| synthetic-clean-crossing | -p -C0.000001 -Q clean-crossing.poly | 0 | .1.ele .1.node .1.poly |
| negative-collinear-mesh-refusal | -p -Q collinear.poly | 4 | none |
| writers-upstream-myExample | -pq30enQ myExample | 0 | .1.edge .1.ele .1.neigh .1.node .1.poly |

The writers-upstream-myExample run exists for the direct writer pins: it
adds -n so the oracle also produces a .neigh file. The writer pins call
writeNodeFile, writeEleFile, writeEdgeFile, writeNeighFile, and
writePolyFile on the in-process mesh and compare each file against the
matching entry. The writePbcFile pin compares against age_sector.pbc from
the femm-qt-baseline-age_sector run.

## Fixture provenance

- vendor/tangle/myExample.poly: upstream tangle snapshot (dcm3c/tangle @
  8d6adc3, MIT).
- tests/parity/fixtures/femm-qt/testing/*.fem: exact femm-qt files
  (dcm3c/femm-qt @ 7314bf9077b65bee1932a04d924cc545c377f754, MIT), as
  declared in tests/parity/manifest.json.
- crates/meshew/tests/fixtures/a4/*.poly: meshew-owned synthetic fixtures
  (MIT), as declared in tests/parity/manifest.json.

## Characterization

The option-parser and reader pins (parseOptions, readPolyFile,
readNodeFile, readFemFile) have no oracle file counterpart; they record
the ported behavior explicitly and are marked as characterization of the
port in seam_pin.rs. The reader counts for age_sector.fem are
cross-checked against the oracle console report for the same input, and
the forced FEMM options explain the oracle output naming for that case.
