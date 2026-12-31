// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Hand-computed unit fixtures for the mesh statistics report (ADR 0022).
//! Expected values are independent closed-form literals worked out on
//! paper, never recomputed the way the code under test does it.

use meshew_io::mesh::{Mesh, Options, Point, Triangle};
use meshew_stats::{AngleHistogram, StatsReport, from_mesh, violations_from_options};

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
/// atan(2). The right angle evaluates to exactly 90.0 (acos(0) is
/// the f64 pi/2 and 180*pi/2/pi cancels), so it lands on the [a,b)
/// boundary of [90,120) (issue #95).
fn scalene_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// (0,0), (1,0), (0.5,0.13): the sliver fixture for the obtuse bins
/// (issue #95). Height 0.13 sits strictly between tan(14)/2 and
/// tan(15)/2 = (2-sqrt(3))/2, so the base angles lie in (14, 15)
/// degrees, inside [10,20), and the apex in (150, 152), inside
/// [150,180] — all safely away from the bin edges.
fn sliver_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.5, 0.13));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// One equilateral triangle with side 1.
fn equilateral_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.5, SQRT_3 / 2.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// One collinear (degenerate) triangle: zero area, positive perimeter.
fn collinear_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// The 4:1 gradation fixture: a big triangle (0,0),(1,0),(2,2*sqrt(3))
/// with longest edge 4 sharing its shortest edge with a small one
/// (0,0),(1,0),(0.5,0.1) of longest edge 1 (the shared edge itself).
fn four_to_one_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(2.0, 2.0 * SQRT_3));
    mesh.vertices.push(point(0.5, 0.1));
    mesh.triangles.push(tri(0, 1, 2));
    mesh.triangles.push(tri(0, 1, 3));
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
    // Angles 26.565..., 63.434..., 90: bins [20,30), [60,90), [90,120).
    let report = from_mesh(&scalene_mesh());
    assert_eq!(
        report.angle_histogram,
        AngleHistogram([0, 0, 1, 0, 0, 1, 1, 0, 0])
    );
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
fn sliver_histogram_bins_match_hand_computation() {
    // The 0.13-height sliver: base angles in (14, 15) degrees, twice
    // bin [10,20); the apex in (150, 152), bin [150,180] — the two
    // bins the old [60,90] catch-all hid (issue #95).
    let report = from_mesh(&sliver_mesh());
    assert_eq!(
        report.angle_histogram,
        AngleHistogram([0, 2, 0, 0, 0, 0, 0, 0, 1])
    );
    let angles = report.angles.expect("one live triangle has angles");
    assert!(angles.min > 14.0 && angles.min < 15.0);
    assert!(angles.max > 150.0 && angles.max < 152.0);
}

#[test]
fn equilateral_triangle_is_the_perfect_shape() {
    let report = from_mesh(&equilateral_mesh());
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
    assert!(report.gradation.is_none());
    assert!(report.valence.is_none());
    assert!(report.quality_score.is_none());
    let text = report.to_string();
    assert!(text.starts_with(
        "Statistics: 0 vertices, 0 triangles, 0 segments, 0 boundary edges, 0 unused vertices\n"
    ));
    assert!(text.contains("  Degenerate triangles: 0\n"));
    assert!(text.contains("  Steiner points: n/a\n"));
    assert_eq!(text.lines().count(), 3);
}

#[test]
fn display_renders_the_pinned_block_format() {
    let report = from_mesh(&right_isosceles_mesh());
    let text = report.to_string();
    assert_eq!(
        text,
        concat!(
            "Statistics: 3 vertices, 1 triangles, 0 segments, 3 boundary edges, 0 unused vertices\n",
            "  Degenerate triangles: 0\n",
            "  Areas:                total=0.5                 min=0.5                 max=0.5                 mean=0.5\n",
            "  Angles (deg):                               min=45.0000             max=90.0000             mean=60.0000\n",
            "  Aspect ratio:                    min=1.4142135623730951  max=1.4142135623730951  mean=1.4142135623730951\n",
            "  Radius ratio:                    min=0.8284271247461901  max=0.8284271247461901  mean=0.8284271247461901\n",
            "  Quality coefficient:             min=0.8660254037844386  max=0.8660254037844386  mean=0.8660254037844386\n",
            "  Edge lengths:                                     min=1  max=1.4142135623730951  mean=1.1380711874576983\n",
            "  Angle histogram (deg): [0,10):0 [10,20):0 [20,30):0 [30,45):0 [45,60):2 [60,90):0 [90,120):1 [120,150):0 [150,180]:0\n",
            "  Vertex valence: min=2 max=2 mean=2, irregular interior (!=6): 0, irregular boundary (!=4): 3\n",
            "  Steiner points: n/a\n",
            "  Quality score: 89/100 (shape mean 0.8660, shape p1 0.8660, gradation 1.0000)\n"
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
    // Some, angles is not (no meaningful shape metrics) — the grid shows
    // the zero areas row, the shape rows stay absent.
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
    assert!(text.contains("  Areas:         total=0  min=0  max=0                   mean=0\n"));
    assert!(text.contains("  Steiner points: n/a\n"));
}

/// The unit square (0,0),(1,0),(1,1),(0,1) split by the diagonal
/// (0,2): two right isosceles triangles, one interior edge, both
/// adjacent h = sqrt(2).
fn square_pair_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(1.0, 1.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh.triangles.push(tri(0, 2, 3));
    mesh
}

#[test]
fn square_pair_gradation_and_valence_match_hand_computation() {
    let report = from_mesh(&square_pair_mesh());
    assert_eq!(report.n_degenerate, 0);
    // Interior edge (0,2): both adjacent longest edges sqrt(2) -> ratio 1.
    let gradation = report.gradation.expect("one interior pair");
    assert_eq!(gradation.n_pairs, 1);
    assert!((gradation.max_ratio - 1.0).abs() < 1e-12);
    assert!((gradation.mean_ratio - 1.0).abs() < 1e-12);
    assert_eq!(gradation.n_above_2, 0);
    // Degrees over unique edges: v0: 3, v1: 2, v2: 3, v3: 2; every
    // vertex is a boundary vertex, none reaches the boundary ideal 4.
    let valence = report.valence.expect("valence over used vertices");
    assert_eq!((valence.min, valence.max), (2, 3));
    assert!((valence.mean - 2.5).abs() < 1e-12);
    assert_eq!(valence.n_boundary, 4);
    assert_eq!(valence.irregular_interior, 0);
    assert_eq!(valence.irregular_boundary, 4);
}

#[test]
fn four_to_one_gradation_pair_matches_hand_computation() {
    // Longest edges 4 and 1 (the shared edge itself): ratio exactly 4.
    let report = from_mesh(&four_to_one_mesh());
    let gradation = report.gradation.expect("one interior pair");
    assert_eq!(gradation.n_pairs, 1);
    assert!((gradation.max_ratio - 4.0).abs() < 1e-12);
    assert!((gradation.mean_ratio - 4.0).abs() < 1e-12);
    assert_eq!(gradation.n_above_2, 1);
}

#[test]
fn collinear_triangle_is_degenerate_without_shape_sections() {
    let report = from_mesh(&collinear_mesh());
    assert_eq!(report.n_triangles, 1);
    assert_eq!(report.n_degenerate, 1);
    assert_eq!(report.total_area, 0.0);
    let areas = report.areas.expect("areas exist for every live triangle");
    assert_eq!((areas.min, areas.max, areas.mean), (0.0, 0.0, 0.0));
    assert!(report.angles.is_none());
    assert!(report.aspect_ratio.is_none());
    assert!(report.radius_ratio.is_none());
    assert!(report.quality_coefficient.is_none());
    // Three boundary edges, no interior pair, degrees 2/2/2.
    assert!(report.gradation.is_none());
    let valence = report.valence.expect("valence over used vertices");
    assert_eq!((valence.min, valence.max), (2, 2));
    assert_eq!(valence.n_boundary, 3);
    assert_eq!(valence.irregular_boundary, 3);
}

#[test]
fn single_triangle_has_no_gradation_pair_and_boundary_valence() {
    let report = from_mesh(&right_isosceles_mesh());
    assert_eq!(report.n_degenerate, 0);
    assert!(report.gradation.is_none());
    let valence = report.valence.expect("valence over used vertices");
    assert_eq!((valence.min, valence.max, valence.n_boundary), (2, 2, 3));
    assert_eq!(valence.irregular_interior, 0);
    assert_eq!(valence.irregular_boundary, 3);
}

#[test]
fn equilateral_rhombus_scores_the_perfect_100() {
    // Rhombus (0,0),(1,0),(1.5,sqrt(3)/2),(0.5,sqrt(3)/2) as two
    // equilateral triangles over the diagonal (1,3): q = 1 everywhere,
    // adjacent h ratio 1, so every term is full.
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(1.5, SQRT_3 / 2.0));
    mesh.vertices.push(point(0.5, SQRT_3 / 2.0));
    mesh.triangles.push(tri(0, 1, 3));
    mesh.triangles.push(tri(1, 2, 3));
    let report = from_mesh(&mesh);
    let score = report.quality_score.expect("score with live triangles");
    assert_eq!(score.score, 100);
    assert!((score.shape_mean - 1.0).abs() < 1e-12);
    assert!((score.shape_p1 - 1.0).abs() < 1e-12);
    assert!((score.gradation - 1.0).abs() < 1e-12);
}

#[test]
fn four_to_one_pair_scores_by_hand_computation() {
    // The 4:1 gradation fixture: q_big = 4*sqrt(3)*sqrt(3)/(1+13+16)
    // = 0.4, q_small = 4*sqrt(3)*0.05/(1+0.26+0.26); two samples, so
    // p1 is the strict minimum (the smaller q); the gradation term is
    // clamp((4-4)/2) = 0. 100*(0.5*mean + 0.3*p1) = 22.53... -> 23.
    let report = from_mesh(&four_to_one_mesh());
    let score = report.quality_score.expect("score with live triangles");
    let q_big = 4.0 * SQRT_3 * SQRT_3 / 30.0; // area sqrt(3), sides 1, 13, 16
    let q_small = 4.0 * SQRT_3 * 0.05 / 1.52; // area 0.05, sides 1, 0.26, 0.26
    assert!((score.shape_mean - (q_big + q_small) / 2.0).abs() < 1e-12);
    assert!((score.shape_p1 - q_small).abs() < 1e-12);
    assert!(score.gradation.abs() < 1e-12);
    assert_eq!(score.score, 23);
}

#[test]
fn all_degenerate_mesh_scores_zero() {
    let report = from_mesh(&collinear_mesh());
    let score = report.quality_score.expect("score with live triangles");
    assert_eq!(score.score, 0);
    assert_eq!(score.shape_mean, 0.0);
    assert_eq!(score.shape_p1, 0.0);
    assert_eq!(score.gradation, 0.0);
}

#[test]
fn single_equilateral_triangle_scores_100_with_vacuous_gradation() {
    let report = from_mesh(&equilateral_mesh());
    let score = report.quality_score.expect("score with live triangles");
    // No interior pair: the gradation term is vacuously full.
    assert_eq!(score.score, 100);
    assert!((score.gradation - 1.0).abs() < 1e-12);
}

#[test]
fn mesh_without_triangles_has_no_score() {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    let report = from_mesh(&mesh);
    assert_eq!(report.n_triangles, 0);
    assert!(report.quality_score.is_none());
}

fn styled_always(report: &StatsReport) -> String {
    let mut colored = Vec::new();
    {
        let mut stream = anstream::AutoStream::new(&mut colored, anstream::ColorChoice::Always);
        meshew_stats::write_report(report, &mut stream).expect("write styled report");
    }
    String::from_utf8(colored).expect("UTF-8")
}

#[test]
fn stripped_styled_block_is_byte_identical_to_the_plain_block() {
    // ADR 0024: the styled console variant differs from Display only
    // in the palette; anstream with ColorChoice::Never strips it, so
    // every piped or NO_COLOR consumer sees the plain block. Every
    // layout shape: single triangle, square pair, all-degenerate,
    // the 4:1 pair, the obtuse sliver, and the empty mesh.
    for mesh in [
        right_isosceles_mesh(),
        square_pair_mesh(),
        collinear_mesh(),
        four_to_one_mesh(),
        sliver_mesh(),
        Mesh::default(),
    ] {
        let report = from_mesh(&mesh);
        let plain = report.to_string();
        let mut stripped = Vec::new();
        {
            let mut stream = anstream::AutoStream::new(&mut stripped, anstream::ColorChoice::Never);
            meshew_stats::write_report(&report, &mut stream).expect("write styled report");
        }
        assert_eq!(String::from_utf8(stripped).expect("UTF-8"), plain);
    }
}

#[test]
fn styled_block_carries_the_palette_on_a_color_terminal() {
    // Bold header and section labels, and the band color on the
    // score (89 -> green).
    let text = styled_always(&from_mesh(&square_pair_mesh()));
    assert!(text.contains("[1mStatistics:[0m"));
    assert!(text.contains("[1mDegenerate triangles:[0m"));
    assert!(text.contains("[1mQuality coefficient:[0m"));
    assert!(text.contains("[32m89/100[0m"));
}

#[test]
fn styled_block_carries_the_warn_palette() {
    // Red degenerate count and the red band (score 0): the collinear
    // mesh is one degenerate triangle.
    let text = styled_always(&from_mesh(&collinear_mesh()));
    assert!(text.contains(
        "[31m1[0m
"
    ));
    assert!(text.contains("[31m0/100[0m"));

    // Yellow band: the scalene triangle scores 75.
    assert!(styled_always(&from_mesh(&scalene_mesh())).contains("[33m75/100[0m"));

    // Red violation counts: the scalene mesh against a 50-degree
    // request (its smallest angle is atan(1/2), about 26.57 degrees).
    let mesh = scalene_mesh();
    let mut report = from_mesh(&mesh);
    let opts = Options {
        quality: true,
        min_angle: 50.0,
        ..Options::default()
    };
    report.violations = violations_from_options(&mesh, &opts);
    assert!(styled_always(&report).contains("[31m1[0m below min angle"));
}

#[test]
fn styled_block_carries_the_histogram_bin_palette() {
    // The sliver fixture (issue #95): yellow counts in [10,20), red
    // in [150,180]; the good bins never style.
    let text = styled_always(&from_mesh(&sliver_mesh()));
    assert!(text.contains("[10,20):[33m2[0m"));
    assert!(text.contains("[150,180]:[31m1[0m"));
    assert!(!text.contains("[45,60):["));
}
