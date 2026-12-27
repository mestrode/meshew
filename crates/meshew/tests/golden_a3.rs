// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;

use a3_common::{ReaderDump, ReaderKind, assert_same, read_reader, repo_root};
use std::fs;
use std::path::{Path, PathBuf};

const FIXTURES: &str = "crates/meshew/tests/fixtures/readers";
const SYNTHETIC_CASES: &[(&str, ReaderKind, &str)] = &[
    ("lfs.node", ReaderKind::Node, "lfs.node"),
    ("companion.node", ReaderKind::Node, "companion.node"),
    ("companion.poly", ReaderKind::Poly, "companion.poly"),
    ("base-min.poly", ReaderKind::Poly, "base-min.poly"),
    ("arc-clamp.poly", ReaderKind::Poly, "arc-clamp.poly"),
    ("pbc-valid.poly", ReaderKind::Poly, "pbc-valid.poly"),
    ("pbc-arcs.poly", ReaderKind::Poly, "pbc-arcs.poly"),
    ("pbc-refusal.poly", ReaderKind::Poly, "pbc-refusal.poly"),
    ("markers.fem", ReaderKind::Fem, "markers.fem"),
    ("markers.fee", ReaderKind::Fem, "markers.fee"),
    ("markers.feh", ReaderKind::Fem, "markers.feh"),
    ("markers.fec", ReaderKind::Fem, "markers.fec"),
    ("first-arc.fem", ReaderKind::Fem, "first-arc.fem"),
    ("age-roundtrip.fem", ReaderKind::Fem, "age-roundtrip.fem"),
    ("age-percent1e.fem", ReaderKind::Fem, "age-percent1e.fem"),
    ("age-bad-ring.fem", ReaderKind::Fem, "age-bad-ring.fem"),
    ("age-radii.fem", ReaderKind::Fem, "age-radii.fem"),
    ("pbc-refusal.fem", ReaderKind::Fem, "pbc-refusal.fem"),
    ("pbc-count-arcs.fem", ReaderKind::Fem, "pbc-count-arcs.fem"),
    ("bad-endpoint.fem", ReaderKind::Fem, "bad-endpoint.fem"),
    ("header-int.fem", ReaderKind::Fem, "header-int.fem"),
    (
        "header-double-hex.fem",
        ReaderKind::Fem,
        "header-double-hex.fem",
    ),
    (
        "header-double-invalid.fem",
        ReaderKind::Fem,
        "header-double-invalid.fem",
    ),
    (
        "header-double-overflow.fem",
        ReaderKind::Fem,
        "header-double-overflow.fem",
    ),
];
const VENDOR_CASES: &[(&str, ReaderKind, &str)] = &[
    ("myExample.poly", ReaderKind::Poly, "myExample.poly"),
    ("wedge_pbc.poly", ReaderKind::Poly, "wedge_pbc.poly"),
    ("heat_per.feh", ReaderKind::Fem, "heat_per.feh"),
    ("strips.fee", ReaderKind::Fem, "strips.fee"),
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

fn check(case: &str, kind: ReaderKind, fixture: &Path, golden: &Path) {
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
        ReaderKind::Node,
        &missing,
        &golden_dir.join("missing.node.txt"),
    );
    validated += 1;

    println!("validated {validated} committed A3 C++ reader golden dumps");
}
