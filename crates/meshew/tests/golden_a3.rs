// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;

use a3_common::{InputFormat, ReaderDump, assert_same, read_reader, repo_root};
use std::fs;
use std::path::{Path, PathBuf};

const FIXTURES: &str = "crates/meshew/tests/fixtures/readers";
const SYNTHETIC_CASES: &[(&str, InputFormat, &str)] = &[
    ("lfs.node", InputFormat::Node, "lfs.node"),
    ("companion.node", InputFormat::Node, "companion.node"),
    ("companion.poly", InputFormat::Poly, "companion.poly"),
    ("base-min.poly", InputFormat::Poly, "base-min.poly"),
    ("arc-clamp.poly", InputFormat::Poly, "arc-clamp.poly"),
    ("pbc-valid.poly", InputFormat::Poly, "pbc-valid.poly"),
    ("pbc-arcs.poly", InputFormat::Poly, "pbc-arcs.poly"),
    ("pbc-refusal.poly", InputFormat::Poly, "pbc-refusal.poly"),
    ("markers.fem", InputFormat::Fem, "markers.fem"),
    ("markers.fee", InputFormat::Fem, "markers.fee"),
    ("markers.feh", InputFormat::Fem, "markers.feh"),
    ("markers.fec", InputFormat::Fem, "markers.fec"),
    ("first-arc.fem", InputFormat::Fem, "first-arc.fem"),
    ("age-roundtrip.fem", InputFormat::Fem, "age-roundtrip.fem"),
    ("age-percent1e.fem", InputFormat::Fem, "age-percent1e.fem"),
    ("age-bad-ring.fem", InputFormat::Fem, "age-bad-ring.fem"),
    ("age-radii.fem", InputFormat::Fem, "age-radii.fem"),
    ("pbc-refusal.fem", InputFormat::Fem, "pbc-refusal.fem"),
    ("pbc-count-arcs.fem", InputFormat::Fem, "pbc-count-arcs.fem"),
    ("bad-endpoint.fem", InputFormat::Fem, "bad-endpoint.fem"),
    ("header-int.fem", InputFormat::Fem, "header-int.fem"),
    (
        "header-double-hex.fem",
        InputFormat::Fem,
        "header-double-hex.fem",
    ),
    (
        "header-double-invalid.fem",
        InputFormat::Fem,
        "header-double-invalid.fem",
    ),
    (
        "header-double-overflow.fem",
        InputFormat::Fem,
        "header-double-overflow.fem",
    ),
];
const VENDOR_CASES: &[(&str, InputFormat, &str)] = &[
    ("myExample.poly", InputFormat::Poly, "myExample.poly"),
    ("wedge_pbc.poly", InputFormat::Poly, "wedge_pbc.poly"),
    ("heat_per.feh", InputFormat::Fem, "heat_per.feh"),
    ("strips.fee", InputFormat::Fem, "strips.fee"),
];

fn expected_dump(path: &Path) -> ReaderDump {
    let text = fs::read_to_string(path).expect("read committed A3 reader golden");
    let status = text
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("status "))
        .expect("A3 golden starts with a status")
        .parse()
        .expect("A3 golden status is an integer");
    ReaderDump { status, text }
}

fn check(case: &str, kind: InputFormat, fixture: &Path, golden: &Path) {
    let expected = expected_dump(golden);
    let actual = read_reader(kind, fixture);
    assert_same(case, &expected, &actual);
}

#[test]
fn committed_a3_cpp_reader_dumps_match_rust() {
    let root = repo_root();
    let golden_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/a3");
    let mut validated = 0;

    for (name, kind, fixture_name) in SYNTHETIC_CASES {
        let fixture = root.join(FIXTURES).join(fixture_name);
        let golden = golden_dir.join(format!("{fixture_name}.txt"));
        check(&format!("synthetic/{name}"), *kind, &fixture, &golden);
        validated += 1;
    }
    for (name, kind, fixture_name) in VENDOR_CASES {
        let fixture = root.join("vendor/tangle").join(fixture_name);
        let golden = golden_dir.join(format!("vendor-{fixture_name}.txt"));
        check(&format!("vendor/{name}"), *kind, &fixture, &golden);
        validated += 1;
    }

    let missing = std::env::temp_dir().join(format!(
        "meshew-a3-golden-missing-{}.node",
        std::process::id()
    ));
    let _ = fs::remove_file(&missing);
    check(
        "synthetic/missing.node",
        InputFormat::Node,
        &missing,
        &golden_dir.join("missing.node.txt"),
    );
    validated += 1;

    println!("validated {validated} committed A3 C++ reader golden dumps");
}
