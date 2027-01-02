// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Reader-seam characterization pins (issue #32), kept in the meshew crate
//! per ADR 0007: the readers are interchange surface (meshew-io), not CLI
//! surface. The tangle_main-driven oracle pins, the
//! writer pins, and the option-parser pin live in
//! crates/meshew-cli/tests/seam_pin.rs with the shared test support
//! (seam_common) and the output manifests, because they drive the CLI
//! surface that moved to meshew-cli.
//!
//! All pins record the ported behavior explicitly and are marked as
//! characterization of the port (no oracle file counterpart; the parity
//! corpus proves the CLI byte-identical to the C++ oracle).

use std::path::PathBuf;

use meshew_io::console::NullSink;
use meshew_io::fem_reader::read_fem_file;
use meshew_io::mesh::{Mesh, Options};
use meshew_io::poly_reader::{read_node_file, read_poly_file};

/// Repository root, derived from the crate manifest directory.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// Characterization of the .poly reader seam on the upstream baseline
/// fixture (no oracle file counterpart; the declared header counts of
/// vendor/tangle/myExample.poly are 24 points, 24 segments).
#[test]
fn seam_pin_read_poly_file() {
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
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    read_node_file(
        fixture.to_string_lossy().as_ref(),
        &mut mesh,
        &mut n_attribs,
        &mut n_markers,
        &mut NullSink,
    )
    .expect("read_node_file must accept the active-manifest companion fixture");
    let points = &mesh.vertices;
    assert_eq!(n_attribs, 1);
    assert_eq!(n_markers, 1);
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].id, 1);
    assert_eq!(points[0].x.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[0].y.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[0].attribs, vec![5.0]);
    assert_eq!(points[0].marker.as_raw(), 10);
    assert_eq!(points[0].lfs.to_bits(), 0.1f64.to_bits());
    assert_eq!(points[1].id, 2);
    assert_eq!(points[1].x.to_bits(), 1.0f64.to_bits());
    assert_eq!(points[1].y.to_bits(), 0.0f64.to_bits());
    assert_eq!(points[1].attribs, vec![6.0]);
    assert_eq!(points[1].marker.as_raw(), 11);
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
    // parse_options moved to meshew-cli with the CLI surface (ADR 0007)
    // and back into the core as the shared mapping in C1 (ADR 0010);
    // parse_options("") is Options::default() (pinned in meshew-cli's
    // unit_a5.rs), so the default keeps this reader pin in the lib crate.
    let mut opts = Options::default();
    read_fem_file(
        fixture.to_string_lossy().as_ref(),
        &mut mesh,
        &mut opts,
        &mut NullSink,
    )
    .expect("read_fem_file must accept the femm-qt baseline fixture");
    assert_eq!(mesh.vertices.len(), 364);
    assert_eq!(mesh.segments.len(), 364);
    assert!(mesh.holes.is_empty());
    assert_eq!(mesh.regions.len(), 2);
    assert!(!mesh.age_defs.is_empty());
    // The oracle writes age_sector.node (no .1 infix) and no .poly file
    // for this input; both are consequences of the forced options below.
    assert!(opts.suppress_iter);
    assert!(opts.no_poly_out);
}
