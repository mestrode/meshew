// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;

use a3_common::{InputFormat, ReaderDump, assert_same, read_reader, repo_root};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const VENDOR_CASES: &[(&str, InputFormat, &str)] = &[
    (
        "vendor/CircleOnBoundary.poly",
        InputFormat::Poly,
        "vendor/tangle/CircleOnBoundary.poly",
    ),
    (
        "vendor/badarc_idx.poly",
        InputFormat::Poly,
        "vendor/tangle/badarc_idx.poly",
    ),
    (
        "vendor/badseg_idx.poly",
        InputFormat::Poly,
        "vendor/tangle/badseg_idx.poly",
    ),
    (
        "vendor/bigGrid2.poly",
        InputFormat::Poly,
        "vendor/tangle/bigGrid2.poly",
    ),
    (
        "vendor/bubbles.poly",
        InputFormat::Poly,
        "vendor/tangle/bubbles.poly",
    ),
    (
        "vendor/corridor_spur.poly",
        InputFormat::Poly,
        "vendor/tangle/corridor_spur.poly",
    ),
    (
        "vendor/dslim1.poly",
        InputFormat::Poly,
        "vendor/tangle/dslim1.poly",
    ),
    (
        "vendor/grid2.poly",
        InputFormat::Poly,
        "vendor/tangle/grid2.poly",
    ),
    (
        "vendor/grid3.poly",
        InputFormat::Poly,
        "vendor/tangle/grid3.poly",
    ),
    (
        "vendor/grid4.poly",
        InputFormat::Poly,
        "vendor/tangle/grid4.poly",
    ),
    (
        "vendor/kelvin_half.poly",
        InputFormat::Poly,
        "vendor/tangle/kelvin_half.poly",
    ),
    (
        "vendor/kelvin_touch.poly",
        InputFormat::Poly,
        "vendor/tangle/kelvin_touch.poly",
    ),
    (
        "vendor/lrk.poly",
        InputFormat::Poly,
        "vendor/tangle/lrk.poly",
    ),
    (
        "vendor/motor1.poly",
        InputFormat::Poly,
        "vendor/tangle/motor1.poly",
    ),
    (
        "vendor/motor2.poly",
        InputFormat::Poly,
        "vendor/tangle/motor2.poly",
    ),
    (
        "vendor/myExample.poly",
        InputFormat::Poly,
        "vendor/tangle/myExample.poly",
    ),
    (
        "vendor/nearline.poly",
        InputFormat::Poly,
        "vendor/tangle/nearline.poly",
    ),
    (
        "vendor/pbc_mismatch.poly",
        InputFormat::Poly,
        "vendor/tangle/pbc_mismatch.poly",
    ),
    (
        "vendor/rmb.poly",
        InputFormat::Poly,
        "vendor/tangle/rmb.poly",
    ),
    (
        "vendor/roters1b.poly",
        InputFormat::Poly,
        "vendor/tangle/roters1b.poly",
    ),
    (
        "vendor/seg_in_hole.poly",
        InputFormat::Poly,
        "vendor/tangle/seg_in_hole.poly",
    ),
    (
        "vendor/two_circles.poly",
        InputFormat::Poly,
        "vendor/tangle/two_circles.poly",
    ),
    (
        "vendor/wedge_pbc.poly",
        InputFormat::Poly,
        "vendor/tangle/wedge_pbc.poly",
    ),
    (
        "vendor/heat_anti.feh",
        InputFormat::Fem,
        "vendor/tangle/heat_anti.feh",
    ),
    (
        "vendor/heat_per.feh",
        InputFormat::Fem,
        "vendor/tangle/heat_per.feh",
    ),
    (
        "vendor/heat_rad.feh",
        InputFormat::Fem,
        "vendor/tangle/heat_rad.feh",
    ),
    (
        "vendor/strips.fee",
        InputFormat::Fem,
        "vendor/tangle/strips.fee",
    ),
];

const SYNTHETIC_CASES: &[(&str, InputFormat, &str)] = &[
    (
        "synthetic/lfs.node",
        InputFormat::Node,
        "crates/meshew/tests/fixtures/readers/lfs.node",
    ),
    (
        "synthetic/companion.node",
        InputFormat::Node,
        "crates/meshew/tests/fixtures/readers/companion.node",
    ),
    (
        "synthetic/companion.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/companion.poly",
    ),
    (
        "synthetic/base-min.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/base-min.poly",
    ),
    (
        "synthetic/arc-clamp.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/arc-clamp.poly",
    ),
    (
        "synthetic/pbc-valid.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/pbc-valid.poly",
    ),
    (
        "synthetic/pbc-arcs.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/pbc-arcs.poly",
    ),
    (
        "synthetic/pbc-refusal.poly",
        InputFormat::Poly,
        "crates/meshew/tests/fixtures/readers/pbc-refusal.poly",
    ),
    (
        "synthetic/markers.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/markers.fem",
    ),
    (
        "synthetic/markers.fee",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/markers.fee",
    ),
    (
        "synthetic/markers.feh",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/markers.feh",
    ),
    (
        "synthetic/markers.fec",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/markers.fec",
    ),
    (
        "synthetic/first-arc.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/first-arc.fem",
    ),
    (
        "synthetic/age-roundtrip.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/age-roundtrip.fem",
    ),
    (
        "synthetic/age-percent1e.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/age-percent1e.fem",
    ),
    (
        "synthetic/age-bad-ring.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/age-bad-ring.fem",
    ),
    (
        "synthetic/age-radii.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/age-radii.fem",
    ),
    (
        "synthetic/pbc-refusal.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/pbc-refusal.fem",
    ),
    (
        "synthetic/pbc-count-arcs.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/pbc-count-arcs.fem",
    ),
    (
        "synthetic/bad-endpoint.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/bad-endpoint.fem",
    ),
    (
        "synthetic/header-int.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/header-int.fem",
    ),
    (
        "synthetic/header-double-hex.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/header-double-hex.fem",
    ),
    (
        "synthetic/header-double-invalid.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/header-double-invalid.fem",
    ),
    (
        "synthetic/header-double-overflow.fem",
        InputFormat::Fem,
        "crates/meshew/tests/fixtures/readers/header-double-overflow.fem",
    ),
];

#[test]
fn live_cpp_a3_reader_oracle_matches_rust_field_by_field() {
    let root = repo_root();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let work = std::env::temp_dir().join(format!("meshew-a3-differential-{}", std::process::id()));
    if work.exists() {
        fs::remove_dir_all(&work).expect("clear stale A3 differential work directory");
    }
    fs::create_dir_all(&work).expect("create A3 differential work directory");
    let binary = work.join("reader_oracle");

    // Arc records are function-local in the oracle. Their generated points and
    // chord segments are compared in the full mesh dump without editing vendor/.
    let mut compiler = Command::new("g++");
    compiler
        .arg("-O3")
        .arg("-ffp-contract=off")
        .arg("-std=c++17");
    #[cfg(target_os = "linux")]
    compiler.arg("-static");
    let compile = compiler
        .arg("-I")
        .arg(root.join("vendor/tangle"))
        .arg("-o")
        .arg(&binary)
        .arg(manifest_dir.join("tests/cpp/reader_oracle.cpp"))
        .arg(root.join("vendor/tangle/float256.cpp"))
        .arg("-lm")
        .output()
        .expect("run the live A3 C++ oracle compiler");
    assert!(
        compile.status.success(),
        "A3 C++ oracle compilation failed\n{}\n{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );

    let mut validated = 0;
    for (name, kind, relative) in VENDOR_CASES.iter().chain(SYNTHETIC_CASES.iter()) {
        let path = root.join(relative);
        let run = Command::new(&binary)
            .arg(kind.as_str())
            .arg(&path)
            .output()
            .expect("run the live A3 C++ reader oracle");
        let expected = ReaderDump {
            status: run.status.code().unwrap_or(-1),
            text: String::from_utf8(run.stdout).expect("A3 oracle output is UTF-8"),
        };
        let actual = read_reader(*kind, &path);
        assert_same(name, &expected, &actual);
        validated += 1;
    }

    let missing = work.join("missing.node");
    let run = Command::new(&binary)
        .arg("node")
        .arg(&missing)
        .output()
        .expect("run the live A3 missing-file oracle");
    let expected = ReaderDump {
        status: run.status.code().unwrap_or(-1),
        text: String::from_utf8(run.stdout).expect("A3 oracle output is UTF-8"),
    };
    let actual = read_reader(InputFormat::Node, &missing);
    assert_same("synthetic/missing.node", &expected, &actual);
    validated += 1;

    println!("validated {validated} live A3 reader differential cases");
    let _ = fs::remove_dir_all(&work);
}
