// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod seam_common;

use std::collections::BTreeSet;
use std::fs;

use meshew_cli::tangleMain;
use meshew_io::mesh::TangleStatus;
use seam_common::{ScratchDir, repo_root, seam_argv};

fn write_square(dir: &ScratchDir, name: &str) -> String {
    let filename = dir.join(name);
    fs::write(
        &filename,
        "4 2 0 1\n1 0 0 0\n2 1 0 0\n3 1 1 0\n4 0 1 0\n4 1\n1 1 2 1\n2 2 3 1\n3 3 4 1\n4 4 1 1\n0\n0\n",
    )
    .expect("write square fixture");
    filename
}

#[test]
fn cli_statuses_zero_through_five_and_refusal_outputs() {
    assert_eq!(tangleMain(&seam_argv(&[])), TangleStatus::TANGLE_ERR_USAGE);
    assert_eq!(
        tangleMain(&seam_argv(&["-Q"])),
        TangleStatus::TANGLE_ERR_USAGE
    );

    let missing = ScratchDir::new("cli-a5-missing");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &missing.join("missing.poly")])),
        TangleStatus::TANGLE_ERR_NO_FILE
    );
    assert_eq!(missing.file_names(), BTreeSet::new());

    let malformed = ScratchDir::new("cli-a5-malformed");
    let bad = malformed.join("bad.poly");
    fs::write(&bad, "not a poly\n").expect("write malformed fixture");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &bad])),
        TangleStatus::TANGLE_ERR_PARSE
    );
    assert_eq!(
        malformed.file_names(),
        BTreeSet::from(["bad.poly".to_string()])
    );

    let collinear = ScratchDir::new("cli-a5-collinear");
    let collinear_input = collinear.join("collinear.poly");
    // The fixture stays with the meshew crate's a4 tests; resolve it from
    // the repository root so this moved test keeps using the same file.
    fs::copy(
        repo_root().join("crates/meshew/tests/fixtures/a4/collinear.poly"),
        &collinear_input,
    )
    .expect("copy collinear fixture");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &collinear_input])),
        TangleStatus::TANGLE_ERR_MESH
    );
    assert_eq!(
        collinear.file_names(),
        BTreeSet::from(["collinear.poly".to_string()])
    );

    let invalid = ScratchDir::new("cli-a5-invalid-option");
    let square = write_square(&invalid, "square.poly");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", "-g", &square])),
        TangleStatus::TANGLE_ERR_OPTION
    );
    assert_eq!(
        invalid.file_names(),
        BTreeSet::from(["square.poly".to_string()])
    );
}

#[test]
fn default_and_focused_output_naming_and_index_modes() {
    let default = ScratchDir::new("cli-a5-default");
    let square = write_square(&default, "square.poly");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &square])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        default.file_names(),
        BTreeSet::from([
            "square.1.ele".to_string(),
            "square.1.node".to_string(),
            "square.1.poly".to_string(),
            "square.poly".to_string(),
        ])
    );

    let focused = ScratchDir::new("cli-a5-focused");
    let square = write_square(&focused, "square.poly");
    assert_eq!(
        tangleMain(&seam_argv(&[
            "-Q", "-I", "-z", "-e", "-n", "-P", "-x", "-R", &square
        ])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        focused.file_names(),
        BTreeSet::from([
            "square.ele".to_string(),
            "square.edge".to_string(),
            "square.neigh".to_string(),
            "square.node".to_string(),
            "square.poly".to_string(),
            "square.tstamp".to_string(),
        ])
    );
    let node = fs::read_to_string(focused.join("square.node")).expect("read node output");
    assert!(
        node.lines()
            .nth(1)
            .is_some_and(|line| line.starts_with("0 "))
    );
    let ele = fs::read_to_string(focused.join("square.ele")).expect("read ele output");
    assert!(
        ele.lines()
            .nth(1)
            .is_some_and(|line| line.starts_with("0 "))
    );
}

#[test]
fn dump_poly_honors_femm_input_and_writes_only_the_pslg() {
    let dir = ScratchDir::new("cli-a5-dump");
    let input = dir.join("model.feh");
    fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/tangle/heat_rad.feh"
        ),
        &input,
    )
    .expect("copy FEMM fixture");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", "-g", &input])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        dir.file_names(),
        BTreeSet::from(["model.feh".to_string(), "model_pslg.poly".to_string()])
    );
    assert!(
        fs::metadata(dir.join("model_pslg.poly"))
            .expect("PSLG output")
            .is_file()
    );
}

#[test]
fn output_open_failure_does_not_invent_a_new_exit_status() {
    let dir = ScratchDir::new("cli-a5-output-open");
    let square = write_square(&dir, "square.poly");
    fs::create_dir(dir.join("square.1.node")).expect("block node output path");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &square])),
        TangleStatus::TANGLE_OK
    );
    assert!(dir.path().join("square.1.ele").is_file());
    assert!(dir.path().join("square.1.poly").is_file());
}

#[test]
fn unknown_switches_are_ignored_and_repeated_calls_are_deterministic() {
    let plain = ScratchDir::new("cli-a5-plain");
    let unknown = ScratchDir::new("cli-a5-unknown");
    let plain_input = write_square(&plain, "square.poly");
    let unknown_input = write_square(&unknown, "square.poly");
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &plain_input])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", "-Z", &unknown_input])),
        TangleStatus::TANGLE_OK
    );
    for name in ["square.1.node", "square.1.ele", "square.1.poly"] {
        assert_eq!(
            fs::read(plain.join(name)).expect("read plain output"),
            fs::read(unknown.join(name)).expect("read unknown output")
        );
    }
    let before: Vec<Vec<u8>> = ["square.1.node", "square.1.ele", "square.1.poly"]
        .iter()
        .map(|name| fs::read(plain.join(name)).expect("read first run"))
        .collect();
    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &plain_input])),
        TangleStatus::TANGLE_OK
    );
    for (name, expected) in ["square.1.node", "square.1.ele", "square.1.poly"]
        .iter()
        .zip(before)
    {
        assert_eq!(
            fs::read(plain.join(name)).expect("read second run"),
            expected
        );
    }
}

fn write_fem_variant(dir: &ScratchDir, name: &str, x: &str) -> String {
    let source = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/tangle/heat_rad.feh"
    ))
    .expect("read FEMM template");
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    let header = lines
        .iter()
        .position(|line| line.starts_with("[NumPoints]"))
        .expect("point section");
    let mut fields: Vec<String> = lines[header + 1].split('\t').map(str::to_string).collect();
    fields[0] = x.to_string();
    lines[header + 1] = fields.join("\t");
    let filename = dir.join(name);
    fs::write(&filename, lines.join("\n")).expect("write FEMM variant");
    filename
}

fn dumped_x(filename: &str) -> String {
    fs::read_to_string(filename)
        .expect("read dumped PSLG")
        .lines()
        .nth(1)
        .and_then(|line| line.split_whitespace().nth(1))
        .expect("first dumped x coordinate")
        .to_string()
}

#[test]
fn full_filenames_and_the_complete_bare_base_probe_order_are_preserved() {
    let dir = ScratchDir::new("cli-a5-probe-order");
    let bare = dir.join("model");
    let poly = write_square(&dir, "model.poly");
    let fem = write_fem_variant(&dir, "model.fem", "11");
    let fee = write_fem_variant(&dir, "model.fee", "22");
    let feh = write_fem_variant(&dir, "model.feh", "33");
    let fec = write_fem_variant(&dir, "model.fec", "44");
    let dump = dir.join("model_pslg.poly");

    assert_eq!(
        tangleMain(&seam_argv(&["-Q", "-g", &fee])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(dumped_x(&dump), "22");
    fs::remove_file(&dump).expect("remove full-filename dump");

    assert_eq!(
        tangleMain(&seam_argv(&["-Q", &bare])),
        TangleStatus::TANGLE_OK
    );
    assert!(dir.path().join("model.1.node").is_file());
    for name in ["model.1.node", "model.1.ele", "model.1.poly"] {
        fs::remove_file(dir.join(name)).expect("remove poly probe output");
    }
    fs::remove_file(&poly).expect("remove poly probe");

    for (input, expected) in [(&fem, "11"), (&fee, "22"), (&feh, "33"), (&fec, "44")] {
        assert_eq!(
            tangleMain(&seam_argv(&["-Q", "-g", &bare])),
            TangleStatus::TANGLE_OK
        );
        assert_eq!(dumped_x(&dump), expected);
        fs::remove_file(&dump).expect("remove bare-base dump");
        fs::remove_file(input).expect("remove probed FEMM input");
    }
}
