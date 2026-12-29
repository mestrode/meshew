// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Lib-seam characterization pins (issue #32).
//!
//! Pins the public library seam of the meshew crate at the post-A5
//! CLI-parity baseline, before any Phase B idiomatization rung lands:
//! the readers, the pipeline entry, the writers, and the status results.
//! The CLI seam is already pinned byte-exactly by the active parity
//! corpus; these tests pin the same behavior through the library API
//! in-process.
//!
//! Expected statuses, complete output file sets, and per-file sizes and
//! SHA-256 values come from the output manifests under
//! tests/output-manifests/seam-pin/. Those values are derived from the
//! live C++ oracle (vendor/tangle @ 8d6adc3, built per
//! tests/parity/manifest.json), never from the Rust port: for each case
//! the oracle was invoked with exactly the recorded arguments in a
//! scratch directory holding the fixture under the recorded input name
//! (LC_ALL=C; oracle run log: tests/output-manifests/seam-pin/README.md).
//! The parity corpus proves the CLI byte-identical to the same oracle, so
//! these pins hold the library seam to the C++ original.
//!
//! Tests without an oracle file counterpart (the option parser and the
//! reader seams) record the ported behavior explicitly and are marked as
//! characterization of the port.

mod seam_common;

use std::collections::BTreeSet;
use std::fs;

use meshew::{
    Mesh, Options, PipelineState, TangleStatus, parseOptions, readFemFile, readNodeFile,
    readPolyFile, runMeshPipeline, tangleMain, writeEdgeFile, writeEleFile, writeNeighFile,
    writeNodeFile, writePbcFile, writePolyFile,
};
use seam_common::OutputManifest;
use seam_common::sha256::sha256_hex;
use seam_common::{ScratchDir, load_output_manifest, repo_root, seam_argv};

/// Maps a manifest status name to the seam status type. Statuses are
/// compared as TangleStatus values, never as numeric exit codes.
fn manifest_status(manifest: &OutputManifest) -> TangleStatus {
    match manifest.expected_status.as_str() {
        "TANGLE_OK" => TangleStatus::TANGLE_OK,
        "TANGLE_ERR_PARSE" => TangleStatus::TANGLE_ERR_PARSE,
        "TANGLE_ERR_MESH" => TangleStatus::TANGLE_ERR_MESH,
        other => panic!("unsupported expected_status in manifest: {other}"),
    }
}

/// Runs one manifest-declared case through the in-process CLI seam and
/// checks the status, the exact output file set, and every file's size
/// and SHA-256 against the manifest. Missing and unexpected files are
/// failures; a refusal case must leave an empty output set.
fn run_pipeline_pin_case(case_id: &str) {
    let manifest = load_output_manifest(case_id);
    let expected_status = manifest_status(&manifest);
    let scratch = ScratchDir::new(&format!("seam-pin-{case_id}"));
    let input_path = scratch.copy_in(&repo_root().join(&manifest.fixture), &manifest.input_name);

    // The manifest records the exact oracle arguments. The single
    // non-option argument is the input; the test rewrites it to the
    // absolute path of its fixture copy, so no working-directory change
    // is needed: tangleMain resolves the outputs next to the input.
    let mut argv = seam_argv(&[]);
    let mut input_args = 0;
    for arg in &manifest.args {
        if arg.starts_with('-') {
            argv.push(arg.clone());
        } else {
            argv.push(input_path.clone());
            input_args += 1;
        }
    }
    assert_eq!(
        input_args, 1,
        "case {case_id} must have exactly one input argument"
    );

    let status = tangleMain(&argv);
    assert_eq!(
        status, expected_status,
        "status diverges from the oracle for {case_id}"
    );

    let outputs = scratch.output_files(&[manifest.input_name.as_str()]);
    let actual: BTreeSet<&str> = outputs.iter().map(|output| output.name.as_str()).collect();
    let expected: BTreeSet<&str> = manifest
        .outputs
        .iter()
        .map(|output| output.name.as_str())
        .collect();
    let missing: Vec<&str> = expected.difference(&actual).copied().collect();
    let unexpected: Vec<&str> = actual.difference(&expected).copied().collect();
    assert!(
        missing.is_empty() && unexpected.is_empty(),
        "output file set diverges from the oracle manifest for {case_id}: missing {missing:?}, unexpected {unexpected:?}"
    );
    if expected_status != TangleStatus::TANGLE_OK {
        assert!(
            outputs.is_empty(),
            "refusal case {case_id} must leave no output files"
        );
    }

    for output in &outputs {
        let expected = manifest.output(&output.name);
        assert_eq!(
            output.size, expected.size,
            "size of {} diverges from the oracle for {case_id}",
            output.name
        );
        assert_eq!(
            output.sha256, expected.sha256,
            "bytes of {} diverge from the oracle for {case_id}",
            output.name
        );
    }
}

/// Declares one #[test] per manifest case, so a failure in one case never
/// leaves the remaining cases unexecuted.
macro_rules! pipeline_pin_case {
    ($(#[$doc:meta])* $test:ident, $case_id:literal) => {
        $(#[$doc])*
        #[test]
        fn $test() {
            run_pipeline_pin_case($case_id);
        }
    };
}

pipeline_pin_case! {
    /// Oracle-derived: upstream baseline (vendor/tangle/myExample.poly
    /// meshed with -pq30 -e -Q).
    seam_pin_pipeline_upstream_baseline_my_example,
    "upstream-baseline-myExample"
}

pipeline_pin_case! {
    /// Oracle-derived: femm-qt baseline (age_sector.fem, AGE ring
    /// renumbering and PBC outputs, no switches).
    seam_pin_pipeline_femm_qt_baseline_age_sector,
    "femm-qt-baseline-age_sector"
}

pipeline_pin_case! {
    /// Oracle-derived refusal: femm-qt pbc_oneseg.fem with -Q rejects an
    /// anti-periodic boundary on a single segment and leaves no outputs.
    seam_pin_pipeline_femm_qt_refusal_pbc_oneseg,
    "femm-qt-baseline-pbc_oneseg"
}

pipeline_pin_case! {
    /// Oracle-derived: synthetic clean-crossing with -p -C0.000001 -Q.
    seam_pin_pipeline_synthetic_clean_crossing,
    "synthetic-clean-crossing"
}

pipeline_pin_case! {
    /// Oracle-derived refusal: negative collinear.poly with -p -Q fails
    /// meshing and leaves no outputs.
    seam_pin_pipeline_negative_collinear_refusal,
    "negative-collinear-mesh-refusal"
}

/// Known-answer tests for the std-only SHA-256 of the test support: the
/// empty input, "abc", and a 56-byte input that pads into two blocks.
#[test]
fn sha256_known_answers_cover_empty_single_and_multi_block_inputs() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let two_blocks = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(two_blocks.len(), 56);
    assert_eq!(
        sha256_hex(two_blocks),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

/// Meshes the upstream baseline fixture in-process with the option string
/// of the writer oracle run, mirroring tangleMain's call sequence up to
/// (and excluding) the writers.
fn meshed_upstream_my_example() -> (Mesh, Options, i32) {
    let fixture = repo_root().join("vendor/tangle/myExample.poly");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    assert!(
        readPolyFile(
            fixture.to_string_lossy().as_ref(),
            &mut mesh,
            &mut n_attribs
        ),
        "readPolyFile must accept the upstream baseline fixture"
    );
    let opts = parseOptions("pq30enQ");
    let mut state = PipelineState::default();
    assert_eq!(
        runMeshPipeline(&mut mesh, &opts, &mut state),
        TangleStatus::TANGLE_OK
    );
    (mesh, opts, n_attribs)
}

/// Checks one file produced in the scratch directory against the named
/// entry of an oracle-derived output manifest.
fn assert_matches_manifest_entry(
    dir: &ScratchDir,
    actual_name: &str,
    manifest_case: &str,
    expected_name: &str,
) {
    let manifest = load_output_manifest(manifest_case);
    let expected = manifest.output(expected_name);
    let bytes = fs::read(dir.join(actual_name)).expect("read writer output");
    assert_eq!(
        bytes.len() as u64,
        expected.size,
        "{actual_name} size diverges from the oracle entry {expected_name} of {manifest_case}"
    );
    assert_eq!(
        sha256_hex(&bytes),
        expected.sha256,
        "{actual_name} bytes diverge from the oracle entry {expected_name} of {manifest_case}"
    );
}

/// Direct writer pin: writeNodeFile must reproduce the oracle's
/// myExample.1.node bytes.
#[test]
fn seam_pin_writer_node_file() {
    let (mesh, opts, n_attribs) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-node");
    // tangleMain passes "nMarkers > 0 || opts.pslg"; the .poly path leaves
    // nMarkers at 0, so has_markers is opts.pslg here.
    writeNodeFile(
        &dir.join("out.node"),
        &mesh.vertices,
        n_attribs,
        opts.pslg,
        &opts,
    );
    assert_matches_manifest_entry(
        &dir,
        "out.node",
        "writers-upstream-myExample",
        "myExample.1.node",
    );
}

/// Direct writer pin: writeEleFile must reproduce the oracle's
/// myExample.1.ele bytes.
#[test]
fn seam_pin_writer_ele_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-ele");
    writeEleFile(&dir.join("out.ele"), &mesh, opts.regions, &opts);
    assert_matches_manifest_entry(
        &dir,
        "out.ele",
        "writers-upstream-myExample",
        "myExample.1.ele",
    );
}

/// Direct writer pin: writeEdgeFile must reproduce the oracle's
/// myExample.1.edge bytes.
#[test]
fn seam_pin_writer_edge_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-edge");
    writeEdgeFile(&dir.join("out.edge"), &mesh, &opts);
    assert_matches_manifest_entry(
        &dir,
        "out.edge",
        "writers-upstream-myExample",
        "myExample.1.edge",
    );
}

/// Direct writer pin: writeNeighFile must reproduce the oracle's
/// myExample.1.neigh bytes.
#[test]
fn seam_pin_writer_neigh_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-neigh");
    writeNeighFile(&dir.join("out.neigh"), &mesh, &opts);
    assert_matches_manifest_entry(
        &dir,
        "out.neigh",
        "writers-upstream-myExample",
        "myExample.1.neigh",
    );
}

/// Direct writer pin: writePolyFile must reproduce the oracle's
/// myExample.1.poly bytes.
#[test]
fn seam_pin_writer_poly_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-poly");
    writePolyFile(&dir.join("out.poly"), &mesh, &opts);
    assert_matches_manifest_entry(
        &dir,
        "out.poly",
        "writers-upstream-myExample",
        "myExample.1.poly",
    );
}

/// Direct writer pin: writePbcFile must reproduce the oracle's
/// age_sector.pbc bytes from the femm-qt baseline run.
#[test]
fn seam_pin_writer_pbc_file() {
    let fixture = repo_root().join("tests/parity/fixtures/femm-qt/testing/age_sector.fem");
    let mut mesh = Mesh::default();
    // The femm-qt baseline case passes no switches, exactly like the
    // oracle invocation; readFemFile then forces the FEMM option matrix.
    let mut opts = parseOptions("");
    let Mesh {
        vertices,
        segments,
        holes,
        regions,
        age_defs,
        ..
    } = &mut mesh;
    assert!(
        readFemFile(
            fixture.to_string_lossy().as_ref(),
            vertices,
            segments,
            holes,
            regions,
            &mut opts,
            age_defs
        ),
        "readFemFile must accept the femm-qt baseline fixture"
    );
    let mut state = PipelineState::default();
    assert_eq!(
        runMeshPipeline(&mut mesh, &opts, &mut state),
        TangleStatus::TANGLE_OK
    );
    let dir = ScratchDir::new("seam-pin-writer-pbc");
    writePbcFile(&dir.join("out.pbc"), &mesh, &opts);
    assert_matches_manifest_entry(
        &dir,
        "out.pbc",
        "femm-qt-baseline-age_sector",
        "age_sector.pbc",
    );
}

/// Characterization of the ported option parser (no oracle file
/// counterpart; the switch matrix is corpus-covered end to end).
#[test]
fn seam_pin_parse_options_fields() {
    let opts = parseOptions("pq30eQ");
    assert!(opts.pslg);
    assert!(opts.quality);
    assert_eq!(opts.min_angle, 30.0);
    assert!(opts.edges);
    assert!(opts.quiet);
    assert!(!opts.neighbors);
    assert_eq!(opts.first_index, 1);

    let defaults: Options = Options::default();
    let quiet = parseOptions("Q");
    assert!(!quiet.pslg);
    assert!(!quiet.quality);
    assert_eq!(quiet.min_angle, defaults.min_angle);
    assert_eq!(quiet.max_area, defaults.max_area);
    assert_eq!(quiet.clean_tol, defaults.clean_tol);
    assert_eq!(quiet.first_index, defaults.first_index);
    assert!(quiet.quiet);

    let zero_indexed = parseOptions("zQ");
    assert!(zero_indexed.zero_indexed);
    assert!(zero_indexed.quiet);
    assert!(!zero_indexed.pslg);
}

/// Characterization of the .poly reader seam on the upstream baseline
/// fixture (no oracle file counterpart; the declared header counts of
/// vendor/tangle/myExample.poly are 24 points, 24 segments).
#[test]
fn seam_pin_read_poly_file() {
    let fixture = repo_root().join("vendor/tangle/myExample.poly");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    assert!(
        readPolyFile(
            fixture.to_string_lossy().as_ref(),
            &mut mesh,
            &mut n_attribs
        ),
        "readPolyFile must accept the upstream baseline fixture"
    );
    assert_eq!(mesh.vertices.len(), 24);
    assert_eq!(mesh.segments.len(), 24);
    assert_eq!(n_attribs, 0);
}

/// Characterization of the .node reader seam on the active-manifest
/// synthetic fixture companion.node (no oracle file counterpart; the
/// fixture declares 2 points, 1 attribute, and 1 marker, with optional
/// LFS values).
#[test]
fn seam_pin_read_node_file() {
    let fixture = repo_root().join("crates/meshew/tests/fixtures/readers/companion.node");
    let mut points = Vec::new();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    assert!(
        readNodeFile(
            fixture.to_string_lossy().as_ref(),
            &mut points,
            &mut n_attribs,
            &mut n_markers
        ),
        "readNodeFile must accept the active-manifest companion fixture"
    );
    assert_eq!(n_attribs, 1);
    assert_eq!(n_markers, 1);
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].id, 1);
    assert_eq!(points[0].x.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[0].y.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[0].attribs, vec![5.0]);
    assert_eq!(points[0].marker, 10);
    assert_eq!(points[0].lfs.to_bits(), 0.1f64.to_bits());
    assert_eq!(points[1].id, 2);
    assert_eq!(points[1].x.to_bits(), 1.0f64.to_bits());
    assert_eq!(points[1].y.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[1].attribs, vec![6.0]);
    assert_eq!(points[1].marker, 11);
    assert_eq!(points[1].lfs.to_bits(), 0.2f64.to_bits());
}

/// Characterization of the FEMM reader seam on the active-manifest
/// femm-qt baseline fixture (no oracle file counterpart). The counts are
/// cross-checked against the oracle's console report for the same input
/// ("Input: 364 vertices, 364 segments, 2 regions"); the forced options
/// explain the oracle's output naming (no .1 infix, no .poly file).
#[test]
fn seam_pin_read_fem_file() {
    let fixture = repo_root().join("tests/parity/fixtures/femm-qt/testing/age_sector.fem");
    let mut mesh = Mesh::default();
    let mut opts = parseOptions("");
    let Mesh {
        vertices,
        segments,
        holes,
        regions,
        age_defs,
        ..
    } = &mut mesh;
    assert!(
        readFemFile(
            fixture.to_string_lossy().as_ref(),
            vertices,
            segments,
            holes,
            regions,
            &mut opts,
            age_defs
        ),
        "readFemFile must accept the femm-qt baseline fixture"
    );
    assert_eq!(vertices.len(), 364);
    assert_eq!(segments.len(), 364);
    assert!(holes.is_empty());
    assert_eq!(regions.len(), 2);
    assert!(!age_defs.is_empty());
    // The oracle writes age_sector.node (no .1 infix) and no .poly file
    // for this input; both are consequences of the forced options below.
    assert!(opts.suppress_iter);
    assert!(opts.no_poly_out);
}
