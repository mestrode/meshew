// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! CLI-seam and writer characterization pins (issue #32), located in the
//! meshew-cli crate per ADR 0007: every pin here drives the CLI surface
//! (tangle_main, parse_options), which moved out of the meshew lib in the R2
//! workspace split; the parse_options wrapper kept its signature when the
//! shared mapping moved into the core in C1 (ADR 0010). The reader pins
//! stay in crates/meshew/tests/seam_pin.rs.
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
//! these pins hold the CLI and writer seams to the C++ original.
//!
//! The option-parser pin has no oracle file counterpart and records the
//! ported behavior explicitly (characterization of the port).

mod seam_common;

use std::collections::BTreeSet;
use std::fs;

use meshew::run_mesh_pipeline;
use meshew_cli::{parse_options, tangle_main};
use meshew_io::console::NullSink;
use meshew_io::fem_reader::read_fem_file;
use meshew_io::mesh::{AGEDef, Mesh, Options, TangleStatus};
use meshew_io::outputs::write_outputs;
use meshew_io::poly_reader::read_poly_file;
use meshew_io::writers::{
    write_edge_file, write_ele_file, write_neigh_file, write_node_file, write_pbc_file,
    write_poly_file,
};
use seam_common::OutputManifest;
use seam_common::sha256::sha256_hex;
use seam_common::{ScratchDir, load_output_manifest, repo_root, seam_argv};

/// Maps a manifest status name to the seam status type. Statuses are
/// compared as TangleStatus values, never as numeric exit codes.
fn manifest_status(manifest: &OutputManifest) -> TangleStatus {
    match manifest.expected_status.as_str() {
        "TANGLE_OK" => TangleStatus::TangleOk,
        "TANGLE_ERR_PARSE" => TangleStatus::TangleErrParse,
        "TANGLE_ERR_MESH" => TangleStatus::TangleErrMesh,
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
    // is needed: tangle_main resolves the outputs next to the input.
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

    let status = tangle_main(&argv);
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
    if expected_status != TangleStatus::TangleOk {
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
/// of the writer oracle run, mirroring tangle_main's call sequence up to
/// (and excluding) the writers.
fn meshed_upstream_my_example() -> (Mesh, Options, i32) {
    let fixture = repo_root().join("vendor/tangle/myExample.poly");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    read_poly_file(
        fixture.to_string_lossy().as_ref(),
        &mut mesh,
        &mut n_attribs,
        &mut NullSink,
    )
    .expect("read_poly_file must accept the upstream baseline fixture");
    let opts = parse_options("pq30enQ");
    run_mesh_pipeline(&mut mesh, &opts, &mut NullSink).expect("run_mesh_pipeline must succeed");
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

/// Direct writer pin: write_node_file must reproduce the oracle's
/// myExample.1.node bytes.
#[test]
fn seam_pin_writer_node_file() {
    let (mesh, opts, n_attribs) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-node");
    // The outputs module passes "n_markers > 0 || opts.pslg"; the .poly
    // path leaves n_markers at 0, so has_markers is opts.pslg here. This
    // pin re-derives the flag deliberately: a divergence between the
    // module and the pin must fail the tests, not follow silently.
    write_node_file(
        &dir.join("out.node"),
        &mesh.vertices,
        n_attribs,
        opts.pslg,
        &opts,
        &mut NullSink,
    );
    assert_matches_manifest_entry(
        &dir,
        "out.node",
        "writers-upstream-myExample",
        "myExample.1.node",
    );
}

/// Direct writer pin: write_ele_file must reproduce the oracle's
/// myExample.1.ele bytes.
#[test]
fn seam_pin_writer_ele_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-ele");
    write_ele_file(
        &dir.join("out.ele"),
        &mesh,
        opts.regions,
        &opts,
        &mut NullSink,
    );
    assert_matches_manifest_entry(
        &dir,
        "out.ele",
        "writers-upstream-myExample",
        "myExample.1.ele",
    );
}

/// Direct writer pin: write_edge_file must reproduce the oracle's
/// myExample.1.edge bytes.
#[test]
fn seam_pin_writer_edge_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-edge");
    write_edge_file(&dir.join("out.edge"), &mesh, &opts, &mut NullSink);
    assert_matches_manifest_entry(
        &dir,
        "out.edge",
        "writers-upstream-myExample",
        "myExample.1.edge",
    );
}

/// Direct writer pin: write_neigh_file must reproduce the oracle's
/// myExample.1.neigh bytes.
#[test]
fn seam_pin_writer_neigh_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-neigh");
    write_neigh_file(&dir.join("out.neigh"), &mesh, &opts, &mut NullSink);
    assert_matches_manifest_entry(
        &dir,
        "out.neigh",
        "writers-upstream-myExample",
        "myExample.1.neigh",
    );
}

/// Direct writer pin: write_poly_file must reproduce the oracle's
/// myExample.1.poly bytes.
#[test]
fn seam_pin_writer_poly_file() {
    let (mesh, opts, _) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-writer-poly");
    write_poly_file(&dir.join("out.poly"), &mesh, &opts, &mut NullSink);
    assert_matches_manifest_entry(
        &dir,
        "out.poly",
        "writers-upstream-myExample",
        "myExample.1.poly",
    );
}

/// Direct writer pin: write_pbc_file must reproduce the oracle's
/// age_sector.pbc bytes from the femm-qt baseline run.
#[test]
fn seam_pin_writer_pbc_file() {
    let fixture = repo_root().join("tests/parity/fixtures/femm-qt/testing/age_sector.fem");
    let mut mesh = Mesh::default();
    // The femm-qt baseline case passes no switches, exactly like the
    // oracle invocation; read_fem_file then forces the FEMM option matrix.
    let mut opts = parse_options("");
    read_fem_file(
        fixture.to_string_lossy().as_ref(),
        &mut mesh,
        &mut opts,
        &mut NullSink,
    )
    .expect("read_fem_file must accept the femm-qt baseline fixture");
    run_mesh_pipeline(&mut mesh, &opts, &mut NullSink).expect("run_mesh_pipeline must succeed");
    let dir = ScratchDir::new("seam-pin-writer-pbc");
    write_pbc_file(&dir.join("out.pbc"), &mesh, &opts, &mut NullSink);
    assert_matches_manifest_entry(
        &dir,
        "out.pbc",
        "femm-qt-baseline-age_sector",
        "age_sector.pbc",
    );
}

/// Module pin: write_outputs must produce the oracle's complete output
/// file set for the upstream baseline options, with every file
/// byte-identical to the manifest. The per-writer pins above stay
/// deliberately independent of the module's derivations; this pin holds
/// the module's own policy (ADR 0020).
#[test]
fn seam_pin_outputs_module_upstream_my_example() {
    let (mesh, opts, n_attribs) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-outputs-module");
    let base = dir.join("myExample");
    // The .poly path leaves n_markers at 0; has_markers is opts.pslg.
    let outputs = write_outputs(&base, &mesh, &opts, n_attribs, 0, &mut NullSink);

    assert_eq!(outputs.node, format!("{base}.1.node"));
    assert_eq!(outputs.ele, format!("{base}.1.ele"));
    assert_eq!(outputs.edge, Some(format!("{base}.1.edge")));
    assert_eq!(outputs.neigh, Some(format!("{base}.1.neigh")));
    assert_eq!(outputs.poly, Some(format!("{base}.1.poly")));
    assert_eq!(outputs.pbc, None);
    assert_eq!(outputs.tstamp, None);

    for name in [
        "myExample.1.node",
        "myExample.1.ele",
        "myExample.1.edge",
        "myExample.1.neigh",
        "myExample.1.poly",
    ] {
        assert_matches_manifest_entry(&dir, name, "writers-upstream-myExample", name);
    }
}

/// Characterization of the output-set policy (no oracle file
/// counterpart; the corpus gates the CLI behavior byte-identically): the
/// naming rules and the option gates of write_outputs, mirroring
/// seam_pin_parse_options_fields for the option parser.
#[test]
fn seam_pin_outputs_module_option_matrix() {
    let (mesh, _, n_attribs) = meshed_upstream_my_example();
    let dir = ScratchDir::new("seam-pin-outputs-matrix");

    // Quiet defaults: only the mandatory .node and .ele outputs exist,
    // named with the .1 iteration suffix.
    let opts = parse_options("Q");
    let base = dir.join("plain");
    let outputs = write_outputs(&base, &mesh, &opts, n_attribs, 0, &mut NullSink);
    assert_eq!(outputs.node, format!("{base}.1.node"));
    assert_eq!(outputs.ele, format!("{base}.1.ele"));
    assert_eq!(outputs.edge, None);
    assert_eq!(outputs.neigh, None);
    assert_eq!(outputs.poly, None);
    assert_eq!(outputs.pbc, None);
    assert_eq!(outputs.tstamp, None);

    // suppress_iter drops the .1 suffix; -P suppresses the .poly output
    // even with the pslg switch.
    let opts = parse_options("pIPQ");
    let base = dir.join("noiter");
    let outputs = write_outputs(&base, &mesh, &opts, n_attribs, 0, &mut NullSink);
    assert_eq!(outputs.node, format!("{base}.node"));
    assert_eq!(outputs.ele, format!("{base}.ele"));
    assert_eq!(outputs.poly, None);

    // The stamp output is named from the bare base, not out_base.
    let opts = parse_options("xQ");
    let base = dir.join("stamp");
    let outputs = write_outputs(&base, &mesh, &opts, n_attribs, 0, &mut NullSink);
    assert_eq!(outputs.tstamp, Some(format!("{base}.tstamp")));

    // A mesh with PBC pairs produces the .pbc output; the FEMM option
    // matrix forces suppress_iter, so the bare base names it.
    let fixture = repo_root().join("tests/parity/fixtures/femm-qt/testing/age_sector.fem");
    let mut femm_mesh = Mesh::default();
    let mut femm_opts = parse_options("Q");
    read_fem_file(
        fixture.to_string_lossy().as_ref(),
        &mut femm_mesh,
        &mut femm_opts,
        &mut NullSink,
    )
    .expect("read_fem_file must accept the femm-qt baseline fixture");
    run_mesh_pipeline(&mut femm_mesh, &femm_opts, &mut NullSink)
        .expect("run_mesh_pipeline must succeed");
    let base = dir.join("femm");
    let outputs = write_outputs(&base, &femm_mesh, &femm_opts, 0, 0, &mut NullSink);
    assert_eq!(outputs.pbc, Some(format!("{base}.pbc")));

    // The write side of the transliterated asymmetry: an AGE-only mesh
    // (age_defs non-empty, no PBC pairs) still gets the .pbc file, while
    // the console line omits it (pinned at process level in
    // cli_process.rs, unreachable in-process).
    let mut age_mesh = Mesh::default();
    age_mesh.age_defs.push(AGEDef {
        name: "age-only".to_string(),
        ..AGEDef::default()
    });
    let opts = parse_options("Q");
    let base = dir.join("ageonly");
    let outputs = write_outputs(&base, &age_mesh, &opts, 0, 0, &mut NullSink);
    assert_eq!(outputs.pbc, Some(format!("{base}.1.pbc")));
}

/// Characterization of the ported option parser (no oracle file
/// counterpart; the switch matrix is corpus-covered end to end).
#[test]
fn seam_pin_parse_options_fields() {
    let opts = parse_options("pq30eQ");
    assert!(opts.pslg);
    assert!(opts.quality);
    assert_eq!(opts.min_angle, 30.0);
    assert!(opts.edges);
    assert!(opts.quiet);
    assert!(!opts.neighbors);

    let defaults: Options = Options::default();
    let quiet = parse_options("Q");
    assert!(!quiet.pslg);
    assert!(!quiet.quality);
    assert_eq!(quiet.min_angle, defaults.min_angle);
    assert_eq!(quiet.max_area, defaults.max_area);
    assert_eq!(quiet.clean_tol, defaults.clean_tol);
    assert!(quiet.quiet);

    let zero_indexed = parse_options("zQ");
    assert!(zero_indexed.zero_indexed);
    assert!(zero_indexed.quiet);
    assert!(!zero_indexed.pslg);
}
