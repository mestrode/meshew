// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Hand-computed unit fixtures for the mesh statistics report (ADR 0022).
//! Expected values are independent closed-form literals worked out on
//! paper, never recomputed the way the code under test does it.

use meshew_io::mesh::{Mesh, Options, Point, Triangle};
use meshew_stats::{AngleHistogram, from_mesh, violations_from_options};

/// sqrt(3) as the f64 nearest value (std's SQRT_3 is still unstable).
const SQRT_3: f64 = 1.7320508075688772;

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

/// (0,0), (1,0), (0,1): area 0.5, angles 45/45/90, edges 1, 1, sqrt(2).
fn right_isosceles_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// (0,0), (2,0), (0,1): edges 2, 1, sqrt(5); angles 90, atan(1/2),
/// atan(2). Every angle sits safely inside its histogram bin.
fn scalene_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

#[test]
fn right_isosceles_counts_and_areas_match_hand_computation() {
    let report = from_mesh(&right_isosceles_mesh());
    assert_eq!(report.n_vertices, 3);
    assert_eq!(report.n_triangles, 1);
    assert_eq!(report.n_segments, 0);
    assert_eq!(report.n_unique_edges, 3);
    assert_eq!(report.n_boundary_edges, 3);
    assert_eq!(report.n_unused_vertices, 0);
    assert_eq!(report.total_area, 0.5);
    let areas = report.areas.expect("one live triangle has areas");
    assert_eq!((areas.min, areas.max, areas.mean), (0.5, 0.5, 0.5));
}

#[test]
fn right_isosceles_angles_and_shape_metrics_match_hand_computation() {
    let report = from_mesh(&right_isosceles_mesh());
    let angles = report.angles.expect("one live triangle has angles");
    assert!((angles.min - 45.0).abs() < 1e-9);
    assert!((angles.max - 90.0).abs() < 1e-9);
    assert!((angles.mean - 60.0).abs() < 1e-9);

    // Aspect ratio: sqrt(2)/1.
    let aspect = report.aspect_ratio.expect("aspect ratio");
    for v in [aspect.min, aspect.max, aspect.mean] {
        assert!((v - std::f64::consts::SQRT_2).abs() < 1e-12);
    }

    // Radius ratio 2r/R = 2*sqrt(2) - 2 for the right isosceles triangle
    // (r = (a+b-c)/2, R = c/2 with legs 1, 1).
    let radius = report.radius_ratio.expect("radius ratio");
    let expected = 2.0 * std::f64::consts::SQRT_2 - 2.0;
    for v in [radius.min, radius.max, radius.mean] {
        assert!((v - expected).abs() < 1e-12);
    }

    // Quality coefficient 4*sqrt(3)*A/sum(l^2) = sqrt(3)/2 here.
    let q = report.quality_coefficient.expect("quality coefficient");
    let expected_q = SQRT_3 / 2.0;
    for v in [q.min, q.max, q.mean] {
        assert!((v - expected_q).abs() < 1e-12);
    }

    // Unique edge lengths 1, 1, sqrt(2); mean (2 + sqrt(2)) / 3.
    let edges = report.edge_lengths.expect("edge lengths");
    assert!((edges.min - 1.0).abs() < 1e-12);
    assert!((edges.max - std::f64::consts::SQRT_2).abs() < 1e-12);
    let expected_mean = (2.0 + std::f64::consts::SQRT_2) / 3.0;
    assert!((edges.mean - expected_mean).abs() < 1e-12);
}

#[test]
fn scalene_histogram_bins_match_hand_computation() {
    // Angles 26.565..., 63.434..., 90: bins [20,30), [60,90], [60,90].
    let report = from_mesh(&scalene_mesh());
    assert_eq!(report.angle_histogram, AngleHistogram([0, 0, 1, 0, 0, 2]));
    let angles = report.angles.expect("angles");
    assert!((angles.min - 26.56505117707799).abs() < 1e-9); // atan(1/2) in degrees
    assert!((angles.max - 90.0).abs() < 1e-9);
    assert!((angles.mean - 60.0).abs() < 1e-9);

    // 2r/R = 2(a+b-c)/c = 6/sqrt(5) - 2 for legs 2, 1.
    let sqrt5 = 5.0f64.sqrt();
    let radius = report.radius_ratio.expect("radius ratio");
    assert!((radius.min - (6.0 / sqrt5 - 2.0)).abs() < 1e-12);

    // q = 4*sqrt(3)*1 / (4 + 1 + 5) = 2*sqrt(3)/5.
    let q = report.quality_coefficient.expect("quality coefficient");
    assert!((q.min - 2.0 * SQRT_3 / 5.0).abs() < 1e-12);

    let edges = report.edge_lengths.expect("edge lengths");
    assert!((edges.min - 1.0).abs() < 1e-12);
    assert!((edges.max - sqrt5).abs() < 1e-12);
    assert!((edges.mean - (3.0 + sqrt5) / 3.0).abs() < 1e-12);
}

#[test]
fn equilateral_triangle_is_the_perfect_shape() {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.5, SQRT_3 / 2.0));
    mesh.triangles.push(tri(0, 1, 2));
    let report = from_mesh(&mesh);
    assert!((report.total_area - SQRT_3 / 4.0).abs() < 1e-12);
    let angles = report.angles.expect("angles");
    assert!((angles.min - 60.0).abs() < 1e-9);
    assert!((angles.max - 60.0).abs() < 1e-9);
    assert!((angles.mean - 60.0).abs() < 1e-9);
    let aspect = report.aspect_ratio.expect("aspect ratio");
    assert!((aspect.max - 1.0).abs() < 1e-12);
    let radius = report.radius_ratio.expect("radius ratio");
    assert!((radius.min - 1.0).abs() < 1e-12);
    let q = report.quality_coefficient.expect("quality coefficient");
    assert!((q.min - 1.0).abs() < 1e-12);
}

#[test]
fn dead_triangles_and_unused_vertices_are_excluded() {
    let mut mesh = right_isosceles_mesh();
    mesh.vertices.push(point(5.0, 5.0)); // on no triangle
    mesh.triangles.push(tri(-1, -1, -1)); // dead slot
    let report = from_mesh(&mesh);
    assert_eq!(report.n_vertices, 4);
    assert_eq!(report.n_triangles, 1);
    assert_eq!(report.n_unused_vertices, 1);
    assert_eq!(report.n_boundary_edges, 3);
    assert_eq!(report.total_area, 0.5);
}

#[test]
fn violations_count_against_the_requested_constraints() {
    let mesh = right_isosceles_mesh(); // min angle 45, area 0.5

    let opts = Options {
        quality: true,
        min_angle: 50.0,
        ..Options::default()
    };
    let v = violations_from_options(&mesh, &opts).expect("quality requested");
    assert_eq!(v.angle_violations, 1);
    assert_eq!(v.area_violations, 0);
    // Exact-path severity: (min_angle - angle)/min_angle + 1 = 1.1.
    assert!((v.worst_metric - 1.1).abs() < 1e-9);

    let opts = Options {
        area_limit: true,
        max_area: 0.1,
        ..Options::default()
    };
    let v = violations_from_options(&mesh, &opts).expect("area limit requested");
    assert_eq!(v.angle_violations, 0);
    assert_eq!(v.area_violations, 1);
    assert!((v.worst_metric - 5.0).abs() < 1e-9); // 0.5 / 0.1

    assert!(violations_from_options(&mesh, &Options::default()).is_none());
}

#[test]
fn empty_mesh_reports_zero_counts_without_metrics() {
    let report = from_mesh(&Mesh::default());
    assert_eq!(report.n_vertices, 0);
    assert_eq!(report.n_triangles, 0);
    assert!(report.areas.is_none());
    assert!(report.angles.is_none());
    assert!(report.aspect_ratio.is_none());
    assert!(report.radius_ratio.is_none());
    assert!(report.quality_coefficient.is_none());
    assert!(report.edge_lengths.is_none());
    let text = report.to_string();
    assert!(text.starts_with(
        "Statistics: 0 vertices, 0 triangles, 0 segments, 0 boundary edges, 0 unused vertices\n"
    ));
    assert!(text.contains("  Steiner points: n/a\n"));
    assert_eq!(text.lines().count(), 2);
}

#[test]
fn display_renders_the_pinned_block_format() {
    let report = from_mesh(&right_isosceles_mesh());
    let text = report.to_string();
    assert_eq!(
        text,
        concat!(
            "Statistics: 3 vertices, 1 triangles, 0 segments, 3 boundary edges, 0 unused vertices\n",
            "  Areas: total=0.5 min=0.5 max=0.5 mean=0.5\n",
            "  Angles (deg): min=45.0000 max=90.0000 mean=60.0000\n",
            "  Angle histogram (deg): [0,10):0 [10,20):0 [20,30):0 [30,45):0 [45,60):2 [60,90]:1\n",
            "  Aspect ratio (longest/shortest edge): min=1.4142135623730951 max=1.4142135623730951 mean=1.4142135623730951\n",
            // 2r/R for the right isosceles triangle: closed form 2*sqrt(2)-2
            // = 0.82842712474619029..; the A/s-then-divide path rounds one
            // ulp below, which IEEE arithmetic makes deterministic.
            "  Radius ratio (2r/R): min=0.8284271247461901 max=0.8284271247461901 mean=0.8284271247461901\n",
            "  Quality coefficient (4*sqrt(3)*A/sum(l^2)): min=0.8660254037844386 max=0.8660254037844386 mean=0.8660254037844386\n",
            "  Edge lengths: min=1 max=1.4142135623730951 mean=1.1380711874576983\n",
            "  Steiner points: n/a\n"
        )
    );
}

#[test]
fn reconstruct_counts_matches_bit_exact_and_counts_both_sides() {
    // Output: the input triangle plus one Steiner point at (5, 5).
    let input = right_isosceles_mesh();
    let mut output = right_isosceles_mesh();
    output.vertices.push(point(5.0, 5.0));
    let (steiner, jettisoned) = meshew_stats::reconstruct_counts(&output, &input);
    assert_eq!(steiner, 1);
    assert_eq!(jettisoned, 0);

    // Output lost one input vertex: jettisoned, not Steiner.
    let mut output = right_isosceles_mesh();
    output.vertices.pop();
    output.triangles.clear();
    let (steiner, jettisoned) = meshew_stats::reconstruct_counts(&output, &input);
    assert_eq!(steiner, 0);
    assert_eq!(jettisoned, 1);
}

#[test]
fn reconstruct_counts_is_bit_exact_not_tolerance_based() {
    // 0.1 + 0.2 = 0.30000000000000004: one ulp off 0.3 must NOT match.
    let mut input = right_isosceles_mesh();
    input.vertices.push(point(0.3, 0.0));
    let mut output = right_isosceles_mesh();
    output.vertices.push(point(0.1 + 0.2, 0.0));
    let (steiner, jettisoned) = meshew_stats::reconstruct_counts(&output, &input);
    assert_eq!(steiner, 1);
    assert_eq!(jettisoned, 1);
}

#[test]
fn display_marks_reconstructed_counts() {
    let mut report = from_mesh(&right_isosceles_mesh());
    report.steiner = Some(1);
    report.jettisoned = Some(0);
    report.reconstructed = true;
    let text = report.to_string();
    assert!(text.contains("  Steiner points: 1 (reconstructed)\n"));
    assert!(text.contains("  Jettisoned vertices: 0 (reconstructed)\n"));
}

#[test]
fn all_degenerate_mesh_renders_without_panicking() {
    // Three collinear points: one live triangle with zero area. areas is
    // Some, angles is not (no meaningful shape metrics) — the block must
    // render instead of tripping the Display expects.
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.triangles.push(tri(0, 1, 2));
    let report = from_mesh(&mesh);
    assert_eq!(report.n_triangles, 1);
    assert!(report.areas.is_some());
    assert!(report.angles.is_none());
    let text = report.to_string();
    assert!(text.starts_with(
        "Statistics: 3 vertices, 1 triangles, 0 segments, 3 boundary edges, 0 unused vertices\n"
    ));
    assert!(!text.contains("  Areas:"));
    assert!(text.contains("  Steiner points: n/a\n"));
}
