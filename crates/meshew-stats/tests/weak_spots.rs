// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Weak spots fixtures (issue #90, ADR 0022 amendment): every located
//! hint carries a hand-computed location, and the Display pins fix the
//! section's line shapes, the worst-first ordering and the caps.

use meshew_io::mesh::{Mesh, Options, Point, Triangle};
use meshew_stats::{from_mesh, violations_from_options};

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

/// A mesh of disjoint right isosceles triangles (area 0.5) along the
/// x axis, triangle i translated by 10*i, each carrying the region
/// attribute and the region area limit of the given slices.
fn strip_of_violators(regions: &[f64], limits: &[f64]) -> Mesh {
    let mut mesh = Mesh::default();
    for (i, (&region, &limit)) in regions.iter().zip(limits).enumerate() {
        let o = 10.0 * i as f64;
        let base = mesh.vertices.len() as i32;
        mesh.vertices.push(point(o, 0.0));
        mesh.vertices.push(point(o + 1.0, 0.0));
        mesh.vertices.push(point(o, 1.0));
        let mut t = tri(base, base + 1, base + 2);
        t.region_attrib = region;
        t.region_max_area = limit;
        mesh.triangles.push(t);
    }
    mesh
}

/// One collinear (degenerate) triangle (0,0),(1,0),(2,0).
fn collinear_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.triangles.push(tri(0, 1, 2));
    mesh
}

/// The 5:1 gradation fixture: a big triangle (0,0),(1,0),(4,3) with
/// longest edge exactly 5 sharing its shortest edge with a small one
/// (0,0),(1,0),(0.5,0.1) of longest edge 1 (the shared edge itself),
/// so the ratio and its Display token are exact.
fn five_to_one_mesh() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(4.0, 3.0));
    mesh.vertices.push(point(0.5, 0.1));
    mesh.triangles.push(tri(0, 1, 2));
    mesh.triangles.push(tri(0, 1, 3));
    mesh
}

#[test]
fn area_violator_spot_carries_location_limit_region_and_severity() {
    let mesh = strip_of_violators(&[7.0], &[0.1]);
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    let v = violations_from_options(&mesh, &opts).expect("area limit requested");
    assert_eq!(v.area_violations, 1);
    assert_eq!(v.area_spots.len(), 1);
    let spot = v.area_spots[0];
    // Centroid of (0,0),(1,0),(0,1).
    assert!((spot.loc.x - 1.0 / 3.0).abs() < 1e-12);
    assert!((spot.loc.y - 1.0 / 3.0).abs() < 1e-12);
    assert!((spot.area - 0.5).abs() < 1e-12);
    assert!((spot.limit - 0.1).abs() < 1e-12);
    assert_eq!(spot.region, 7.0);
    assert!((spot.severity - 5.0).abs() < 1e-12);
}

#[test]
fn angle_violator_spot_carries_angle_and_target() {
    // (0,0),(2,0),(0,1): smallest angle atan(1/2) = 26.565... deg.
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    let opts = Options {
        quality: true,
        min_angle: 30.0,
        ..Options::default()
    };
    let v = violations_from_options(&mesh, &opts).expect("quality requested");
    assert_eq!(v.angle_violations, 1);
    assert_eq!(v.angle_spots.len(), 1);
    let spot = v.angle_spots[0];
    assert!((spot.loc.x - 2.0 / 3.0).abs() < 1e-12);
    assert!((spot.loc.y - 1.0 / 3.0).abs() < 1e-12);
    assert!((spot.angle_deg - 26.56505117707799).abs() < 1e-9);
    assert_eq!(spot.target_deg, 30.0);
    // Exact-path severity: (target - angle)/target + 1.
    let expected = (30.0 - 26.56505117707799) / 30.0 + 1.0;
    assert!((spot.severity - expected).abs() < 1e-9);
}

#[test]
fn area_spots_are_worst_first_with_walk_order_ties() {
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    // Walk-order severities 2, 3, 1.5 -> worst first.
    let mesh = strip_of_violators(&[1.0, 2.0, 3.0], &[0.25, 1.0 / 6.0, 1.0 / 3.0]);
    let v = violations_from_options(&mesh, &opts).expect("area limit requested");
    let severities: Vec<f64> = v.area_spots.iter().map(|s| s.severity).collect();
    assert_eq!(severities.len(), 3);
    assert!((severities[0] - 3.0).abs() < 1e-12);
    assert!((severities[1] - 2.0).abs() < 1e-12);
    assert!((severities[2] - 1.5).abs() < 1e-12);
    // Equal severity: the stable sort keeps the triangle walk order.
    let mesh = strip_of_violators(&[1.0, 2.0], &[0.1, 0.1]);
    let v = violations_from_options(&mesh, &opts).expect("area limit requested");
    assert!((v.area_spots[0].loc.x - 1.0 / 3.0).abs() < 1e-12);
    assert!((v.area_spots[1].loc.x - (10.0 + 1.0 / 3.0)).abs() < 1e-12);
}

#[test]
fn degenerate_spot_is_the_vertex_mean() {
    let report = from_mesh(&collinear_mesh());
    assert_eq!(report.weak_spots.degenerate.len(), 1);
    let spot = report.weak_spots.degenerate[0];
    assert!((spot.loc.x - 1.0).abs() < 1e-12);
    assert!((spot.loc.y - 0.0).abs() < 1e-12);
}

#[test]
fn gradation_spot_is_the_shared_edge_midpoint() {
    let report = from_mesh(&five_to_one_mesh());
    assert_eq!(report.weak_spots.gradation.len(), 1);
    let spot = report.weak_spots.gradation[0];
    assert!((spot.loc.x - 0.5).abs() < 1e-12);
    assert!((spot.loc.y - 0.0).abs() < 1e-12);
    assert!((spot.ratio - 5.0).abs() < 1e-12);
}

#[test]
fn display_pins_the_area_weak_spots_lines() {
    let mesh = strip_of_violators(&[7.0], &[0.1]);
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let text = report.to_string();
    assert!(text.contains(concat!(
        "  Weak spots (area limit): 1 triangles in 1 regions\n",
        "    region 7 (max area 0.1): 1 violators, worst 5.00x\n",
        "    top offenders:\n",
        "      (0.3333333333333333, 0.3333333333333333) area 0.5 vs 0.1 limit, 5.00x, region 7\n",
    )));
}

#[test]
fn display_pins_the_angle_weak_spots_lines() {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(2.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    let opts = Options {
        quality: true,
        min_angle: 30.0,
        ..Options::default()
    };
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let text = report.to_string();
    assert!(text.contains(concat!(
        "  Weak spots (min angle): 1 triangles\n",
        "    (0.6666666666666666, 0.3333333333333333) angle 26.5651 vs 30 target\n",
    )));
}

#[test]
fn display_pins_the_mesh_internal_weak_spots_lines() {
    let report = from_mesh(&collinear_mesh());
    assert!(
        report
            .to_string()
            .contains("  Weak spots (degenerate): 1 triangles\n    (1, 0)\n")
    );
    let report = from_mesh(&five_to_one_mesh());
    assert!(
        report
            .to_string()
            .contains("  Weak spots (size gradation): 1 pairs above 2\n    (0.5, 0) h ratio 5\n")
    );
}

#[test]
fn top_offenders_and_region_lines_cap_at_ten() {
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    // 12 violators in one region: 10 offender lines, 2 summarized.
    let mesh = strip_of_violators(&[4.0; 12], &[0.1; 12]);
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let text = report.to_string();
    assert!(text.contains("  Weak spots (area limit): 12 triangles in 1 regions\n"));
    assert!(text.contains("    region 4 (max area 0.1): 12 violators, worst 5.00x\n"));
    assert!(text.contains("    top offenders:\n"));
    assert!(text.contains("      ... and 2 more\n"));
    assert!(!text.contains("more regions"));

    // 11 violators in 11 regions: both lists cap at ten.
    let regions: Vec<f64> = (0..11).map(|i| i as f64).collect();
    let mesh = strip_of_violators(&regions, &[0.1; 11]);
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let text = report.to_string();
    assert!(text.contains("  Weak spots (area limit): 11 triangles in 11 regions\n"));
    assert!(text.contains("    ... and 1 more regions\n"));
    assert!(text.contains("      ... and 1 more\n"));
}

#[test]
fn region_lines_sort_by_count_then_region_number() {
    let mesh = strip_of_violators(&[5.0, 3.0, 5.0, 9.0, 2.0], &[0.1; 5]);
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let text = report.to_string();
    let pos5 = text
        .find("    region 5 (max area 0.1): 2 violators, worst 5.00x\n")
        .expect("region 5 line");
    let pos3 = text
        .find("    region 3 (max area 0.1): 1 violators, worst 5.00x\n")
        .expect("region 3 line");
    let pos2 = text
        .find("    region 2 (max area 0.1): 1 violators, worst 5.00x\n")
        .expect("region 2 line");
    let pos9 = text
        .find("    region 9 (max area 0.1): 1 violators, worst 5.00x\n")
        .expect("region 9 line");
    // Count desc first: the two-violator region beats the singles.
    assert!(pos5 < pos3);
    assert!(pos5 < pos2);
    // Count tie: region number ascending.
    assert!(pos2 < pos9);
}

#[test]
fn clean_mesh_prints_no_weak_spots() {
    let mut mesh = Mesh::default();
    mesh.vertices.push(point(0.0, 0.0));
    mesh.vertices.push(point(1.0, 0.0));
    mesh.vertices.push(point(0.0, 1.0));
    mesh.triangles.push(tri(0, 1, 2));
    let report = from_mesh(&mesh);
    assert!(report.weak_spots.degenerate.is_empty());
    assert!(report.weak_spots.gradation.is_empty());
    assert!(!report.to_string().contains("Weak spots"));
}

#[test]
fn styled_weak_spots_carry_the_label_and_warn_palette() {
    let mesh = strip_of_violators(&[7.0], &[0.1]);
    let opts = Options {
        area_limit: true,
        ..Options::default()
    };
    let mut report = from_mesh(&mesh);
    report.violations = violations_from_options(&mesh, &opts);
    let mut colored = Vec::new();
    {
        let mut stream = anstream::AutoStream::new(&mut colored, anstream::ColorChoice::Always);
        meshew_stats::write_report(&report, &mut stream).expect("write styled report");
    }
    let text = String::from_utf8(colored).expect("UTF-8");
    assert!(text.contains("\u{1b}[1mWeak spots (area limit):\u{1b}[0m"));
    assert!(text.contains("\u{1b}[31m1\u{1b}[0m triangles in 1 regions"));
}
