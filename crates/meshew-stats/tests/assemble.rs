// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Characterization tests for the report-assembly seam (issue #120,
//! ADR 0022 amendment): the count-provenance policy and the violations
//! gate, driven directly through `assemble` instead of through the
//! adapters. Expected values are independent hand-computed literals,
//! never recomputed the way the code under test derives them.

use meshew_io::mesh::{Mesh, Options, Point, Triangle};
use meshew_stats::{ReportContext, assemble};

fn point(x: f64, y: f64) -> Point {
    Point {
        x,
        y,
        ..Point::default()
    }
}

fn tri(a: i32, b: i32, c: i32) -> Triangle {
    Triangle {
        v: [a, b, c],
        ..Triangle::default()
    }
}

/// One right isosceles triangle (0,0), (1,0), (0,1): angles
/// 45/45/90, area 0.5.
fn right_isosceles_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// Output mesh of a run whose input had 3 vertices: the three input
/// vertices (0,0), (1,0), (0,1) plus one Steiner vertex (1,1).
fn mesh_with_steiner() -> Mesh {
    let mut mesh = right_isosceles_mesh();
    mesh.vertices.push(point(1.0, 1.0));
    mesh.triangles.push(tri(1, 3, 2));
    mesh
}

/// Input mesh of a post-hoc reconstruction: the three surviving
/// vertices plus one jettisoned vertex (9,9) that is not among the
/// output vertices.
fn original_input_mesh() -> Mesh {
    let mut mesh = right_isosceles_mesh();
    mesh.vertices.push(point(9.0, 9.0));
    mesh
}

/// Post-hoc output mesh: the three surviving input vertices plus one
/// Steiner vertex (0.5,0.5) that is not among the input vertices.
fn post_hoc_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.vertices.push(point(0.5, 0.5));
    mesh.triangles.push(tri(0, 1, 3));
    mesh.triangles.push(tri(1, 2, 3));
    mesh
}

#[test]
fn in_pipeline_without_jettison_or_clean_counts_steiner_exactly() {
    let mesh = mesh_with_steiner();
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &Options::default(),
        },
    );
    // 4 output vertices minus 3 input vertices, hand-computed.
    assert_eq!(report.steiner, Some(1));
    // The in-pipeline path never reconstructs and never fills the
    // jettisoned count.
    assert_eq!(report.jettisoned, None);
    assert!(!report.reconstructed);
}

#[test]
fn in_pipeline_with_jettison_keeps_steiner_na() {
    let mesh = mesh_with_steiner();
    let opts = Options {
        jettison: true,
        ..Options::default()
    };
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &opts,
        },
    );
    assert_eq!(report.steiner, None);
}

#[test]
fn in_pipeline_with_clean_pslg_keeps_steiner_na() {
    let mesh = mesh_with_steiner();
    let opts = Options {
        clean_pslg: true,
        ..Options::default()
    };
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &opts,
        },
    );
    assert_eq!(report.steiner, None);
}

#[test]
fn in_pipeline_without_quality_or_area_keeps_violations_absent() {
    let mesh = right_isosceles_mesh();
    // No -q and no -a: no violations section.
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &Options::default(),
        },
    );
    assert!(report.violations.is_none());
}

#[test]
fn in_pipeline_with_lenient_quality_reports_no_angle_violations() {
    let mesh = right_isosceles_mesh();
    // -q at the default min angle 20: the section exists, the 45
    // degree minimum of the fixture violates nothing.
    let lenient = Options {
        quality: true,
        ..Options::default()
    };
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &lenient,
        },
    );
    let violations = report.violations.expect("violations section with -q");
    assert_eq!(violations.angle_violations, 0);
}

#[test]
fn in_pipeline_with_strict_quality_reports_the_hand_computed_violation() {
    let mesh = right_isosceles_mesh();
    // -q at min angle 60: the one triangle of the fixture has a 45
    // degree minimum, hand-computed one violation.
    let strict = Options {
        quality: true,
        min_angle: 60.0,
        ..Options::default()
    };
    let report = assemble(
        &mesh,
        &ReportContext::InPipeline {
            n_input_vertices: 3,
            opts: &strict,
        },
    );
    let violations = report.violations.expect("violations section with -q");
    assert_eq!(violations.angle_violations, 1);
}

#[test]
fn post_hoc_without_input_keeps_both_counts_na() {
    let mesh = post_hoc_mesh();
    let report = assemble(
        &mesh,
        &ReportContext::PostHoc {
            original_input: None,
        },
    );
    assert_eq!(report.steiner, None);
    assert_eq!(report.jettisoned, None);
    assert!(!report.reconstructed);
    // No options exist on this path, so no violations section.
    assert!(report.violations.is_none());
}

#[test]
fn post_hoc_with_input_reconstructs_and_labels_both_counts() {
    let mesh = post_hoc_mesh();
    let input = original_input_mesh();
    let report = assemble(
        &mesh,
        &ReportContext::PostHoc {
            original_input: Some(&input),
        },
    );
    // Hand-computed by bit-exact coordinate matching: (0.5,0.5) is
    // the one output vertex not among the input vertices (steiner),
    // (9,9) is the one input vertex not among the output vertices
    // (jettisoned).
    assert_eq!(report.steiner, Some(1));
    assert_eq!(report.jettisoned, Some(1));
    assert!(report.reconstructed);
}
