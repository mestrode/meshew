// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use meshew::{TangleStatus, tangleMain};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "meshew-cli-a5-{name}-{}-{serial}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create test directory");
        Self(path)
    }

    fn join(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn files(&self) -> BTreeSet<String> {
        fs::read_dir(&self.0)
            .expect("read test directory")
            .map(|entry| {
                entry
                    .expect("directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn args(items: &[&str]) -> Vec<String> {
    std::iter::once("meshew")
        .chain(items.iter().copied())
        .map(str::to_string)
        .collect()
}

fn write_square(dir: &TestDir, name: &str) -> String {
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
    assert_eq!(tangleMain(&args(&[])), TangleStatus::TANGLE_ERR_USAGE);
    assert_eq!(tangleMain(&args(&["-Q"])), TangleStatus::TANGLE_ERR_USAGE);

    let missing = TestDir::new("missing");
    assert_eq!(
        tangleMain(&args(&["-Q", &missing.join("missing.poly")])),
        TangleStatus::TANGLE_ERR_NO_FILE
    );
    assert_eq!(missing.files(), BTreeSet::new());

    let malformed = TestDir::new("malformed");
    let bad = malformed.join("bad.poly");
    fs::write(&bad, "not a poly\n").expect("write malformed fixture");
    assert_eq!(
        tangleMain(&args(&["-Q", &bad])),
        TangleStatus::TANGLE_ERR_PARSE
    );
    assert_eq!(malformed.files(), BTreeSet::from(["bad.poly".to_string()]));

    let collinear = TestDir::new("collinear");
    let collinear_input = collinear.join("collinear.poly");
    fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/a4/collinear.poly"
        ),
        &collinear_input,
    )
    .expect("copy collinear fixture");
    assert_eq!(
        tangleMain(&args(&["-Q", &collinear_input])),
        TangleStatus::TANGLE_ERR_MESH
    );
    assert_eq!(
        collinear.files(),
        BTreeSet::from(["collinear.poly".to_string()])
    );

    let invalid = TestDir::new("invalid-option");
    let square = write_square(&invalid, "square.poly");
    assert_eq!(
        tangleMain(&args(&["-Q", "-g", &square])),
        TangleStatus::TANGLE_ERR_OPTION
    );
    assert_eq!(invalid.files(), BTreeSet::from(["square.poly".to_string()]));
}

#[test]
fn default_and_focused_output_naming_and_index_modes() {
    let default = TestDir::new("default");
    let square = write_square(&default, "square.poly");
    assert_eq!(tangleMain(&args(&["-Q", &square])), TangleStatus::TANGLE_OK);
    assert_eq!(
        default.files(),
        BTreeSet::from([
            "square.1.ele".to_string(),
            "square.1.node".to_string(),
            "square.1.poly".to_string(),
            "square.poly".to_string(),
        ])
    );

    let focused = TestDir::new("focused");
    let square = write_square(&focused, "square.poly");
    assert_eq!(
        tangleMain(&args(&[
            "-Q", "-I", "-z", "-e", "-n", "-P", "-x", "-R", &square
        ])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        focused.files(),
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
    let dir = TestDir::new("dump");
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
        tangleMain(&args(&["-Q", "-g", &input])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        dir.files(),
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
    let dir = TestDir::new("output-open");
    let square = write_square(&dir, "square.poly");
    fs::create_dir(dir.join("square.1.node")).expect("block node output path");
    assert_eq!(tangleMain(&args(&["-Q", &square])), TangleStatus::TANGLE_OK);
    assert!(dir.0.join("square.1.ele").is_file());
    assert!(dir.0.join("square.1.poly").is_file());
}

#[test]
fn unknown_switches_are_ignored_and_repeated_calls_are_deterministic() {
    let plain = TestDir::new("plain");
    let unknown = TestDir::new("unknown");
    let plain_input = write_square(&plain, "square.poly");
    let unknown_input = write_square(&unknown, "square.poly");
    assert_eq!(
        tangleMain(&args(&["-Q", &plain_input])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(
        tangleMain(&args(&["-Q", "-Z", &unknown_input])),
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
        tangleMain(&args(&["-Q", &plain_input])),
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

fn write_fem_variant(dir: &TestDir, name: &str, x: &str) -> String {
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
    let dir = TestDir::new("probe-order");
    let bare = dir.join("model");
    let poly = write_square(&dir, "model.poly");
    let fem = write_fem_variant(&dir, "model.fem", "11");
    let fee = write_fem_variant(&dir, "model.fee", "22");
    let feh = write_fem_variant(&dir, "model.feh", "33");
    let fec = write_fem_variant(&dir, "model.fec", "44");
    let dump = dir.join("model_pslg.poly");

    assert_eq!(
        tangleMain(&args(&["-Q", "-g", &fee])),
        TangleStatus::TANGLE_OK
    );
    assert_eq!(dumped_x(&dump), "22");
    fs::remove_file(&dump).expect("remove full-filename dump");

    assert_eq!(tangleMain(&args(&["-Q", &bare])), TangleStatus::TANGLE_OK);
    assert!(dir.0.join("model.1.node").is_file());
    for name in ["model.1.node", "model.1.ele", "model.1.poly"] {
        fs::remove_file(dir.join(name)).expect("remove poly probe output");
    }
    fs::remove_file(&poly).expect("remove poly probe");

    for (input, expected) in [(&fem, "11"), (&fee, "22"), (&feh, "33"), (&fec, "44")] {
        assert_eq!(
            tangleMain(&args(&["-Q", "-g", &bare])),
            TangleStatus::TANGLE_OK
        );
        assert_eq!(dumped_x(&dump), expected);
        fs::remove_file(&dump).expect("remove bare-base dump");
        fs::remove_file(input).expect("remove probed FEMM input");
    }
}
