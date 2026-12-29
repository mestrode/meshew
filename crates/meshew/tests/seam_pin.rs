// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Lib-seam characterization pin (issue #32).
//!
//! Pins the public library seam of the meshew crate at the post-A5 CLI-parity
//! baseline, before any Phase B idiomatization rung lands. The CLI seam is
//! already pinned byte-exactly by the active parity corpus; this test pins the
//! same behavior through the library API in-process.
//!
//! Expected exit statuses and output files are derived from the live C++
//! oracle (vendor/tangle @ 8d6adc3, built per tests/parity/manifest.json):
//! for each case the oracle was invoked with exactly the arguments below in a
//! scratch directory holding the fixture under the recorded input name
//! (LC_ALL=C, 2026-12-28), and its output files were committed verbatim under
//! tests/golden/seam-pin/<case-id>/. The parity corpus proves the CLI
//! byte-identical to the same oracle, so these pins hold the library seam to
//! the C++ original, not to the ported code.
//!
//! The `parse_options_field_pins` section has no oracle file counterpart: the
//! option matrix is corpus-covered end to end, and these field-level pins
//! record the ported parser behavior explicitly, marked as characterization of
//! the port.

use std::fs;
use std::path::PathBuf;

use meshew::Mesh;
use meshew::{Options, parseOptions, readPolyFile, tangleMain};

struct PinCase {
    id: &'static str,
    /// Fixture path relative to the repository root.
    fixture: &'static str,
    /// Name the fixture is copied as (the case input name).
    input_name: &'static str,
    args: &'static [&'static str],
    expected_exit: i32,
}

/// Cases with oracle exit 0 must produce exactly the committed golden output
/// set; refusal cases (nonzero exit) must leave no output files behind.
const PIN_CASES: &[PinCase] = &[
    PinCase {
        id: "upstream-baseline-myExample",
        fixture: "vendor/tangle/myExample.poly",
        input_name: "myExample.poly",
        args: &["-pq30", "-e", "-Q", "myExample"],
        expected_exit: 0,
    },
    PinCase {
        id: "femm-qt-baseline-age_sector",
        fixture: "tests/parity/fixtures/femm-qt/testing/age_sector.fem",
        input_name: "age_sector.fem",
        args: &["age_sector.fem"],
        expected_exit: 0,
    },
    PinCase {
        id: "femm-qt-baseline-pbc_oneseg",
        fixture: "tests/parity/fixtures/femm-qt/testing/pbc_oneseg.fem",
        input_name: "pbc_oneseg.fem",
        args: &["-Q", "pbc_oneseg.fem"],
        expected_exit: 3,
    },
    PinCase {
        id: "synthetic-clean-crossing",
        fixture: "crates/meshew/tests/fixtures/a4/clean-crossing.poly",
        input_name: "clean-crossing.poly",
        args: &["-p", "-C0.000001", "-Q", "clean-crossing.poly"],
        expected_exit: 0,
    },
    PinCase {
        id: "negative-collinear-mesh-refusal",
        fixture: "crates/meshew/tests/fixtures/a4/collinear.poly",
        input_name: "collinear.poly",
        args: &["-p", "-Q", "collinear.poly"],
        expected_exit: 4,
    },
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn golden_dir(case_id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/seam-pin")
        .join(case_id)
}

fn run_case_in_scratch_dir(case: &PinCase) -> (i32, Vec<PathBuf>) {
    let scratch = std::env::temp_dir().join(format!("meshew-seam-pin-{}", case.id));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).expect("create scratch dir");
    fs::copy(
        repo_root().join(case.fixture),
        scratch.join(case.input_name),
    )
    .expect("copy fixture into scratch dir");

    let previous = std::env::current_dir().expect("read current dir");
    std::env::set_current_dir(&scratch).expect("enter scratch dir");
    // tangleMain skips argv[0] exactly like platformMain's process args.
    let mut args: Vec<String> = vec!["meshew".to_string()];
    args.extend(case.args.iter().map(|arg| arg.to_string()));
    let status = tangleMain(&args);
    std::env::set_current_dir(&previous).expect("restore previous dir");

    let mut outputs = Vec::new();
    for entry in fs::read_dir(&scratch).expect("list scratch dir") {
        let entry = entry.expect("scratch dir entry");
        if entry.file_name().to_string_lossy() == case.input_name {
            continue;
        }
        assert!(
            entry.file_type().expect("entry type").is_file(),
            "unexpected non-file output"
        );
        outputs.push(entry.path());
    }
    outputs.sort();
    (status as i32, outputs)
}

fn assert_outputs_match_golden(case_id: &str, outputs: &[PathBuf]) {
    let golden = golden_dir(case_id);
    let mut expected: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&golden).expect("list golden dir") {
        let entry = entry.expect("golden dir entry");
        assert!(
            entry.file_type().expect("entry type").is_file(),
            "golden entry not a file"
        );
        expected.push(golden.join(entry.file_name()));
    }
    expected.sort();

    let actual_names: Vec<String> = outputs
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let expected_names: Vec<String> = expected
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        actual_names, expected_names,
        "output file set diverges from oracle golden for {case_id}"
    );

    for (actual, expected_path) in outputs.iter().zip(expected.iter()) {
        let actual_bytes = fs::read(actual).expect("read produced output");
        let expected_bytes = fs::read(expected_path).expect("read golden output");
        assert_eq!(
            actual_bytes,
            expected_bytes,
            "output bytes diverge from oracle golden: {}",
            actual.display()
        );
    }
}

#[test]
fn seam_pin_oracle_derived_outputs() {
    for case in PIN_CASES {
        let (exit_code, outputs) = run_case_in_scratch_dir(case);
        assert_eq!(
            exit_code, case.expected_exit,
            "status diverges from oracle exit for {}",
            case.id
        );
        if case.expected_exit == 0 {
            assert_outputs_match_golden(case.id, &outputs);
        } else {
            assert!(
                outputs.is_empty(),
                "refusal case {} must not leave output files (found {outputs:?})",
                case.id
            );
        }
        let _ =
            fs::remove_dir_all(std::env::temp_dir().join(format!("meshew-seam-pin-{}", case.id)));
    }
}

/// Characterization of the ported option parser (no direct oracle file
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

/// Characterization of the .poly reader seam on the upstream baseline fixture
/// (declared header counts of vendor/tangle/myExample.poly: 24 points,
/// 24 segments).
#[test]
fn seam_pin_read_poly_file() {
    let fixture = repo_root().join("vendor/tangle/myExample.poly");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let ok = readPolyFile(
        fixture.to_string_lossy().as_ref(),
        &mut mesh,
        &mut n_attribs,
    );
    assert!(ok, "readPolyFile must accept the upstream baseline fixture");
    assert_eq!(mesh.vertices.len(), 24);
    assert_eq!(mesh.segments.len(), 24);
    assert_eq!(n_attribs, 0);
}
