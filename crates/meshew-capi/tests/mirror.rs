// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The permanent mirror gate (ADR 0002, issue #42):
//! capi/include/tangle_c.h must stay a byte-identical copy of
//! vendor/tangle/tangle_c.h, so upstream's tests compile against it
//! unmodified and the diff against vendor/ stays empty.

use std::fs;

fn repo_relative(relative: &str) -> String {
    format!("{}/{relative}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn tangle_c_header_is_byte_identical_to_the_vendored_mirror() {
    let mirror = fs::read(repo_relative("include/tangle_c.h")).expect("mirror header readable");
    let vendor =
        fs::read(repo_relative("../../vendor/tangle/tangle_c.h")).expect("vendor header readable");
    assert_eq!(
        mirror, vendor,
        "capi/include/tangle_c.h must stay a byte-identical copy of vendor/tangle/tangle_c.h"
    );
}

#[test]
fn tangle_femm_c_header_includes_the_mirror() {
    let extension = fs::read_to_string(repo_relative("include/tangle_femm_c.h")).unwrap();
    assert!(extension.contains("#include \"tangle_c.h\""));
    assert!(extension.contains("tangle_femm_mesh"));
    assert!(extension.contains("tangle_femm_free_result"));
    assert!(extension.contains("TangleFemmResult"));
}

#[test]
fn tangle_mesh_header_is_byte_identical_to_the_vendored_mirror() {
    // The C++ shim header (issue #43, ADR 0002): declaration-identical to
    // upstream, kept as a byte-identical copy so femm-qt's unmodified
    // sources compile against it and the diff against vendor/ stays empty.
    let mirror = fs::read(repo_relative("include/tangle_mesh.h")).expect("mirror header readable");
    let vendor = fs::read(repo_relative("../../vendor/tangle/tangle_mesh.h"))
        .expect("vendor header readable");
    assert_eq!(
        mirror, vendor,
        "capi/include/tangle_mesh.h must stay a byte-identical copy of vendor/tangle/tangle_mesh.h"
    );
}
