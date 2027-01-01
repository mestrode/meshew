# Result-file format inventory: .ans / .res / .anh / .anc

Research artifact for the wayfinder map (mestrode/meshew #99), ticket #100.
Never merged; the branch is the deliverable.

Primary sources: mestrode/femm-qt @ a39dae3 (branch meshew). All citations are
file:line against that commit. All cited code is MIT,
"Copyright (C) 2026 David Meeker and contributors". femm-qt is dual GPL/MIT;
only the MIT side is relevant for the meshew-io port.

## 1. What a result file is

A result file is the solver's answer document for one problem. The GUI opens it
directly (gui/mainwindow.cpp:1113, 1121); the postprocessor readers in libfemm
consume it. Four types share one skeleton:

- .ans  magnetics   (solver fkn,    reader libfemm/results_doc.cpp)
- .res  electrostatics (belasolv,   libfemm/elec_results_doc.cpp)
- .anh  heat flow   (hsolv,         libfemm/heat_results_doc.cpp)
- .anc  current flow (csolv,         libfemm/curr_results_doc.cpp)

The extension is declared per document class in libfemm/*_document.h
(resultsExtension(), e.g. mag_document.h:22).

Skeleton, in file order:

1. The problem definition, echoed line-by-line from the .fem/.fee/.feh/.fec
   input file (fkn DC: with circuit-value substitutions, see section 3;
   all other writers: plain echo).
2. Magnetics DC only, when DeltaT > 0: one injected line "[DeltaT] = %.17g"
   (prob1big.cpp:1300).
3. The "[Solution]" marker line.
4. The solution blocks, per type (section 5).
5. Magnetics DC only: optional trailing "[AgeRings]" section
   (prob1big.cpp:1407-1431).

All four writers build the file the same way: open the problem file, echo it,
append. Representative: solvers/fkn/prob1big.cpp:1210 (WriteStatic2D),
prob2big.cpp:933 (WriteHarmonic2D), solvers/belasolv/prob1big.cpp:300
(WriteResults), solvers/hsolv/prob1big.cpp:458, solvers/csolv/prob1big.cpp:295.

## 2. Part 1: the problem-definition echo

The echoed part is the complete problem definition in the same format the
meshew-io fem_reader already parses for .fem/.fee/.feh/.fec intake
(crates/meshew-io/src/fem_reader.rs; section vocabulary at :1298-1396).
Nothing is re-serialized: bytes pass through fputs unchanged, except the
magnetics DC circuit substitutions below.

Echo edge case (all writers): if the problem file's last line has no trailing
newline, the writer appends one before the marker, so the marker never glues
onto the echo (prob1big.cpp:1289-1296; same guard in prob2big.cpp:960-974,
belasolv :328-335, hsolv, csolv). A pre-fix solver glued the marker and the
postprocessor then saw zero nodes (results_doc.cpp:1939-1944 documents the
refusal this produced).

## 3. Magnetics DC echo substitutions

Only WriteStatic2D rewrites lines while echoing (prob1big.cpp:1246-1299):

- "<begincircuit>" resets the current circuit to none.
- "<circuitname>" matches the name against circproplist and selects
  thisCircuit = circproplist[j].FluxCirc.
- "    <TotalAmps_re> = ..." is replaced by "    <TotalAmps_re> = %.15g"
  with L.b[NumNodes + thisCircuit] (the solved circuit current), when a flux
  circuit is selected.
- "    <TotalAmps_im> = ..." is replaced by "    <TotalAmps_im> = 0".
- Every other line is echoed verbatim.

Purpose: a flux-prescribed circuit's echo carries the current that actually
was needed, so later re-use cribs it as an initial condition. The AC writer
does no substitutions.

## 4. Header keys the readers interpret

Within the echo, each reader picks out its keys and ignores everything else
(unknown keys are silently skipped; no error). Per type:

- .ans (results_doc.cpp:1541-1592): [frequency], [depth], [deltat],
  [lengthunits], [problemtype], [coordinates], [extzo], [extro], [extri],
  [prevsoln], [prevtype].
- .res (elec_results_doc.cpp:127-190): [format], [depth], [lengthunits],
  [problemtype], [coordinates], [comment], [extzo], [extro], [extri].
- .anh (heat_results_doc.cpp:147-210): same set as .res.
- .anc (curr_results_doc.cpp:131-172): [format], [frequency], [depth],
  [lengthunits], [problemtype], [coordinates], [comment], [extzo], [extro],
  [extri].

Property blocks per type (same <begin*>/<end*> envelope, type-specific keys):

- .ans point: <I_re>, <I_im>, <A_re>, <A_im>; block: <Mu_x>, <Mu_y>, <H_c>,
  <J_re>, <J_im>, <Sigma>, <d_lam>, <LamType>, <LamFill>, <Phi_h>, <Phi_hx>,
  <Phi_hy>, <NStrands>, <WireD>, <BHPoints> (count, then one "B H" line per
  point); circuit: <TotalAmps_re>, <TotalAmps_im>, <CircuitType>
  (results_doc.cpp:1595-1692).
- .res point: <vp>, <qp>; boundary: <bdrytype>, <vs>, <qs>, <c0>, <c1>;
  block: <ex>, <ey>, <qv>; conductor: <vc>, <qc>, <conductortype>
  (elec_results_doc.cpp:192-321).
- .anh point: <tp>, <qp>; boundary: <bdrytype>, <Tset>, <qs>, <beta>, <h>,
  <Tinf>; block: <Kx>, <Ky>, <Kt>, <qv>, <TKPoints> (count, then "T kappa"
  lines); conductor: <vc>, <qc>, <conductortype> (heat_results_doc.cpp:212-337).
- .anc point: <vpr>, <vpi>, <qpr>, <qpi>; boundary: <bdrytype>, <vsr>, <vsi>,
  <qsr>, <qsi>, <c0r>, <c0i>, <c1r>, <c1i>; block: <ox>, <oy>, <ex>, <ey>,
  <ltx>, <lty> (raw; the reader derives complex K = sigma + j*omega*e0*eps
  at load, curr_results_doc.cpp:311-328); conductor: <vcr>, <vci>, <qcr>,
  <qci>, <conductortype> (curr_results_doc.cpp:174-223).

Geometry sections (identical vocabulary across all four types; the fem_reader
already owns these):

- [numpoints]: one line per point "x y propIdx InGroup"
  (results_doc.cpp:1696-1711).
- [numsegments]: "n0 n1 maxSideLength propIdx hidden InGroup"
  (results_doc.cpp:1712-1724).
- [numarcsegments]: "n0 n1 arcLength maxSideLength propIdx hidden InGroup
  mySideLength" (results_doc.cpp:1725-1737).
- [numholes]: count line, holes skipped (results_doc.cpp:1738-1742).
- [numblocklabels]: "x y blockIdx meshSize circIdx magDir inGroup turns
  extFlags [magDirFctn]" (results_doc.cpp:1743-1773).

## 5. [Solution] layouts

### 5.1 .ans, magnetics DC (WriteStatic2D)

Writer: prob1big.cpp:1303-1431. Reader: results_doc.cpp:1775-1934.
Record fields are tab-separated; the AGE parameter and quad-point lines use
single spaces. This is the only writer using the fastio to_chars float format
(section 6).

1. numNodes (int line).
2. One line per node: "x y A bc [Aprev]". x and y are divided by
   unitconv[LengthUnits] (solver-internal cm -> document units; table at
   prob1big.cpp:1216). bc is an int. Aprev is appended only for incremental
   or transient runs (Aprev != NULL).
3. numEls (int line).
4. One line per element: "p0 p1 p2 lbl e0 e1 e2 Jprev" (8 fields, always
   written in full). lbl is the 0-based block label index; e0..e2 are
   edge-boundary indices (-1 on interior edges); Jprev is the previous
   solution's current density in MA/m^2 (the reader scales by 1e6,
   results_doc.cpp:1836-1848).
5. numBlockLabels (int line), then one line per block label:
   "1 0" when the label is in no circuit, else "0 value" (voltage-driven,
   Case 0) or "1 value" (current, Case 1; for a flux circuit the value is
   J times the solved circuit current), values %.17g (prob1big.cpp:1340-1377).
   Note the count: the magnetics circuit block is per block label, not per
   circuit.
6. numPBCs (int line), then one line per PBC: "x y t" (ints).
7. numAGEs (int line), then per air gap element:
   - a quoted name line ("BdryName"),
   - a parameter line "BdryFormat InnerAngle OuterAngle ri ro
     totalArcLength agc_re agc_im totalArcElements InnerShift OuterShift"
     (%.17g, space-separated),
   - totalArcElements+1 quad-point lines "n0 w0 n1 w1 n2 w2 n3 w3"
     (alternating int, %.17g; space-separated).
8. Optional trailing "[AgeRings]" section: per AGE, a count line then count
   lines "inner outer" (node indices, ints). Written only when every AGE
   carries ring lists (prob1big.cpp:1407-1431). Angle-invariant raw ring
   node lists that let a transient step re-pair the gap at a new rotor angle
   instead of remeshing; the postprocessor never reads them (it stops after
   the AGE block, results_doc.cpp:1934), only the solver's LoadPrev does
   (femmedoccore.cpp:558-580).

### 5.2 .ans, magnetics AC (WriteHarmonic2D)

Writer: prob2big.cpp:975-1085. Same block order as DC, but %.17g everywhere
and no [AgeRings]:

- node line: "x y A_re A_im bc [Aprev]" (%.17g; Aprev only when incremental).
- element line: "p0 p1 p2 lbl e0 e1 e2 [Jprev]" (Jprev only when incremental).
- circuit block per block label: "1 0 0" / "0 re im" / "1 re im" (%.17g).
- PBC and AGE blocks identical to DC.

### 5.3 .res, electrostatics (belasolv WriteResults)

Writer: belasolv/prob1big.cpp:342-361. Reader: elec_results_doc.cpp:419-452.
All values %.17g, fields tab-separated:

1. numNodes; per node "x y V Q" (Q is an int, written %i; the reader parses
   it with fio_int). x, y in document units (solver-internal meters divided
   by units[LengthUnits], the doc-units-to-meters table, hsolv-style,
   belasolv uses the same table).
2. numEls; per element "p0 p1 p2 lbl" (4 int fields).
3. numCircProps; per circuit "V q" (%.17g %.17g). Note the count: per
   circuit, not per block label.

No PBC, AGE, or ring blocks.

### 5.4 .anh, heat flow (hsolv)

Writer: hsolv/prob1big.cpp:500-520. Reader: heat_results_doc.cpp:433-466.
Identical shape to .res: nodes "x y T Q", elements "p0 p1 p2 lbl",
circuits "V q" per circuit (units table at hsolv/prob1big.cpp:30).

### 5.5 .anc, current flow (csolv WriteResults)

Writer: csolv/prob1big.cpp:337-357. Reader: curr_results_doc.cpp:330-360.
Complex-valued variant of .res:

- node: "x y V_re V_im Q" (%.17g %.17g %.17g %.17g %i).
- element: "p0 p1 p2 lbl".
- circuits: numCircProps, per circuit "V_re V_im q_re q_im" (%.17g x4).

No PBC, AGE, or ring blocks.

## 6. The fastio float format

common/fastio.h (MIT, David Meeker 2026) is shared by solvers and readers.
On the write side fio_append_g is std::to_chars(char*, char*, double) in its
default form: the SHORTEST digit string that strtod parses back to the exact
same double (bit-exact round-trip). It is faster than snprintf("%.17g") and
~30-40% smaller on disk, but the bytes differ from %.17g ("0.1" vs
"0.10000000000000001") (fastio.h:4-23).

Rust note: f64's Display ("{}") is specified as the shortest string that
round-trips, i.e. the same contract as to_chars default form. A Rust
transliteration of fio_append_g is format!("{}", v).

Which writer uses which float format:

- magnetics DC: to_chars shortest (node/element records; the circuit, PBC
  and AGE lines still use fprintf %.17g).
- magnetics AC, .res, .anh, .anc: %.17g everywhere.

Both formats round-trip f64 exactly on parse (%.17g carries 17 significant
digits, enough for an exact f64 round-trip), and the readers parse with a
strtod cursor that accepts any valid decimal. So parse fidelity is unaffected
by the mix; only byte-identity of a re-serialization depends on picking the
right variant per writer.

## 7. Reader tolerance and error semantics

All four readers:

- Header loop runs to the [Solution] marker; unknown keys and lines are
  silently ignored.
- No [Solution] marker -> the file is refused (.res/.anh/.anc explicitly,
  elec_results_doc.cpp:417-421; magnetics indirectly via the empty-mesh
  refusal).
- Empty mesh (no nodes or no elements) -> refused (results_doc.cpp:1939-1946,
  comment covers all four).
- Short or malformed records are tolerated: the cursor parse stops quietly
  at the first missing field and the record keeps its defaults, the same
  behavior sscanf had (results_doc.cpp:1786-1790).
- Element lbl is 0-based in the file and mapped to labellist[lbl].BlockType.
- Node x/y are used in document units as-is; the magnetics reader multiplies
  AGE ri/ro by the doc-units-to-meters factor at load
  (results_doc.cpp:1892-1896).

Magnetics-specific load semantics (femm-qt divergences from original FEMM,
documented in the reader):

- At Frequency == 0 the imaginary parts of point currents (<I_im>), point
  potentials (<A_im>), block sources (<J_im>) and circuit currents
  (<TotalAmps_im>) are discarded at load (results_doc.cpp:1602-1621,
  1637-1644, 1682-1690).
- The element record's Jprev is the EIGHTH field (after e0 e1 e2); reading it
  as the fifth corrupts incremental Lorentz integrals (results_doc.cpp:1826-1848).
- A transient stores Aprev in the same slot as the incremental path; the
  record layout is identical, only the meaning differs
  (results_doc.cpp:1778-1781).

## 8. Facts the design tickets should start from

1. The pre-[Solution] part is byte-for-byte the problem-definition format
   the fem_reader already parses for all four problem types. A result-file
   reader can reuse that vocabulary; a byte-identical writer can reuse the
   raw echo.
2. Two float formats are in the wild for solution values (%.17g and
   to_chars-shortest; the split is per writer, see section 6). Parse-side
   fidelity is format-independent; a byte-fidelity decision must pick the
   variant per writer it wants to reproduce.
3. The magnetics circuit block is per block label (count = numBlockLabels);
   the sibling types are per circuit (count = numCircProps). Asymmetry to
   preserve in the data model.
4. Magnetics carries three extra trailing blocks (PBC, AGE, [AgeRings]) that
   the other types do not.
5. femm-qt contains no example .ans/.res/.anh/.anc files (verified: find over
   the repo returns none). Pin files for round-trip gates must be generated
   by running the solvers (relevant to the pin-file task ticket).
6. The solver-side fkn reader (femmedoccore.cpp LoadPrev/LoadMesh) is a
   second, independent consumer of the [Solution] part; it is the one that
   reads PBC and [AgeRings]. A meshew-io writer's compatibility contract is
   "accepted by the libfemm readers AND by LoadPrev".
7. Line endings are \n; record fields are tab-separated except the AGE
   parameter and quad-point lines (single spaces).
