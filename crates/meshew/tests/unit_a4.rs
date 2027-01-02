// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;
mod a4_common;

use a3_common::{MeshInput, repo_root};
use meshew_io::console::NullSink;
use meshew_io::mesh::{Mesh, Point, TangleError, TangleStatus};
use std::collections::HashSet;

fn read(relative: &str) -> MeshInput {
    let input = a4_common::read_case(&repo_root().join(relative));
    assert_eq!(input.status, 0, "Rust reader failed for {relative}");
    input
}

fn run_pipeline(relative: &str, overrides: &[&str]) -> (Mesh, TangleStatus) {
    let input = read(relative);
    let mut mesh = input.mesh;
    let mut options = input.options;
    a4_common::apply_overrides(&mut options, overrides);
    let status = match meshew::run_mesh_pipeline(&mut mesh, &options, &mut NullSink) {
        Ok(()) => TangleStatus::TangleOk,
        Err(error) => error.status(),
    };
    (mesh, status)
}

#[test]
fn clean_and_constraint_units_cover_duplicates_and_crossings() {
    let input = read("crates/meshew/tests/fixtures/a4/clean-duplicates.poly");
    let mut mesh = input.mesh;
    let mut tolerance = 0.000001;
    let stats = meshew::clean_pslg(&mut mesh, &mut tolerance, true, &mut NullSink);
    assert!(stats.merged_nodes > 0);
    assert!(stats.removed_segs > 0);

    let input = read("crates/meshew/tests/fixtures/a4/clean-crossing.poly");
    let mut mesh = input.mesh;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    assert_eq!(
        meshew::enforce_constraints(&mut mesh, true, &state, &mut NullSink),
        1
    );

    let input = read("crates/meshew/tests/fixtures/a4/square.poly");
    let mut mesh = input.mesh;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    assert_eq!(
        meshew::enforce_constraints(&mut mesh, true, &state, &mut NullSink),
        0
    );
    assert_eq!(mesh.triangles.len(), 2);
}

#[test]
fn region_and_pbc_units_populate_their_output_fields() {
    let input = read("crates/meshew/tests/fixtures/a4/hole-region.poly");
    let mut mesh = input.mesh;
    let options = input.options;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    assert_eq!(
        meshew::enforce_constraints(&mut mesh, true, &state, &mut NullSink),
        0
    );
    meshew::remove_holes(&mut mesh, &options, &state);
    meshew::build_pbc_twin_from_cdt(&mut mesh, &mut NullSink);
    meshew::assign_regions(&mut mesh, &options, &state);
    assert_eq!(mesh.triangles.len(), 8);
    assert!(mesh.triangles.iter().all(|triangle| {
        triangle.region_attrib.to_bits() == 7.0f64.to_bits()
            && triangle.region_max_area.to_bits() == 0.2f64.to_bits()
    }));

    let input = read("crates/meshew/tests/fixtures/a4/pbc-success.poly");
    let mut mesh = input.mesh;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    assert_eq!(
        meshew::enforce_constraints(&mut mesh, true, &state, &mut NullSink),
        0
    );
    meshew::remove_holes(&mut mesh, &input.options, &state);
    meshew::build_pbc_twin_from_cdt(&mut mesh, &mut NullSink);
    assert_eq!(mesh.pbc_twin.len(), 4);
    assert_eq!(mesh.pbc_twin.get(&0), Some(&1));
    assert_eq!(mesh.pbc_twin.get(&1), Some(&0));
    assert_eq!(mesh.pbc_twin.get(&2), Some(&3));
    assert_eq!(mesh.pbc_twin.get(&3), Some(&2));
    assert_eq!(mesh.pbc_node_type.len(), 4);
    assert_eq!(mesh.pbc_defs.len(), 1);
}

#[test]
fn lawson_insertion_and_metric_units_cover_accept_and_reject() {
    let input = read("vendor/tangle/grid2.poly");
    let mut mesh = input.mesh;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    let constrained: HashSet<_> = mesh
        .segments
        .iter()
        .map(|segment| meshew_io::topology::edge_key(segment.v0, segment.v1))
        .collect();

    let original_len = mesh.vertices.len();
    let existing = mesh.vertices[0].clone();
    let mut affected = Vec::new();
    assert_eq!(
        meshew::insert_point_lawson(
            &mut mesh,
            &existing,
            -1,
            &constrained,
            &mut affected,
            None,
            0.0,
            &state,
        ),
        -1
    );
    assert_eq!(mesh.vertices.len(), original_len);

    let outside = Point {
        x: 100.0,
        y: 100.0,
        id: original_len as i32,
        ..Point::default()
    };
    assert_eq!(
        meshew::insert_point_lawson(
            &mut mesh,
            &outside,
            -1,
            &constrained,
            &mut affected,
            None,
            0.0,
            &state,
        ),
        -1
    );
    assert_eq!(mesh.vertices.len(), original_len);

    let interior = Point {
        x: 0.25,
        y: 0.25,
        id: original_len as i32,
        ..Point::default()
    };
    let inserted = meshew::insert_point_lawson(
        &mut mesh,
        &interior,
        0,
        &constrained,
        &mut affected,
        None,
        0.0,
        &state,
    );
    assert_eq!(inserted, original_len as i32);
    assert_eq!(mesh.vertices.len(), original_len + 1);
    assert!(!affected.is_empty());
    let metric = meshew::tri_metric(&mesh, affected[0], 25.0, 0.01, true, -1.0, &state);
    assert!(metric.area > 0.0);
    assert!(metric.effective_max_area > 0.0);
    assert!(metric.metric.is_finite());
}

#[test]
fn edge_extraction_and_serial_pipeline_units_cover_output_order() {
    let input = read("crates/meshew/tests/fixtures/a4/square.poly");
    let mut mesh = input.mesh;
    meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh.rebuild_adjacency();
    meshew::extract_edges(&mut mesh);
    assert_eq!(mesh.edges.len(), 5);
    assert_eq!(mesh.edge_boundary, vec![1, 1, 0, 1, 1]);

    let relative = "crates/meshew/tests/fixtures/a4/rcm-ties.poly";
    let overrides = [
        "quiet=1",
        "regions=1",
        "area_limit=1",
        "edges=1",
        "reorder=1",
        "jettison=1",
    ];
    let (first, status) = run_pipeline(relative, &overrides);
    assert_eq!(status, TangleStatus::TangleOk);
    assert_eq!(first.vertices.len(), 16);
    assert_eq!(first.triangles.len(), 12);
    assert_eq!(first.edges.len(), 26);
    for _ in 0..3 {
        let (actual, actual_status) = run_pipeline(relative, &overrides);
        assert_eq!(actual_status, status);
        assert_eq!(actual, first);
    }
}

#[test]
fn pipeline_units_cover_every_refusal_and_the_coordinate_shift() {
    let (_, status) = run_pipeline(
        "crates/meshew/tests/fixtures/readers/base-min.poly",
        &["quiet=1"],
    );
    assert_eq!(status, TangleStatus::TangleErrMesh);

    let (collinear, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/collinear.poly",
        &["quiet=1"],
    );
    assert_eq!(status, TangleStatus::TangleErrMesh);
    assert!(collinear.triangles.is_empty());

    let (pbc, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/pbc-refusal.poly",
        &["quiet=1"],
    );
    assert_eq!(status, TangleStatus::TangleErrMesh);
    assert!(pbc.pbc_pairs.is_empty());

    let (duplicate, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/duplicate-refusal.poly",
        &["quiet=1", "clean_pslg=1", "clean_tol=0"],
    );
    assert_eq!(status, TangleStatus::TangleErrMesh);
    assert_eq!(duplicate.vertices.len(), 1040);
    assert_eq!(duplicate.segments.len(), 1040);

    let (steiner, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/square.poly",
        &["quiet=1", "quality=1", "min_angle=61"],
    );
    assert_eq!(status, TangleStatus::TangleErrMesh);
    assert_eq!(steiner.vertices.len(), 10004);
    assert_eq!(steiner.triangles.len(), 19997);

    let (shifted, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/shift-roundtrip.poly",
        &["quiet=1", "edges=1", "reorder=1", "jettison=1"],
    );
    assert_eq!(status, TangleStatus::TangleOk);
    assert!(
        shifted
            .vertices
            .iter()
            .all(|point| { point.x.is_finite() && point.y.is_finite() && point.x.abs() > 1e15 })
    );
}

#[test]
fn quality_limit_failure_reports_its_reason_at_the_source() {
    // The oracle prints the quality-refinement limit error inside the
    // refinement step, before the advisory summary. The port reports that
    // reason at the failure site as the typed QualityLimit failure; the
    // boundary recognizes the variant and never prints it twice (issue
    // #33, issue #104).
    let input = read("crates/meshew/tests/fixtures/a4/square.poly");
    let mut mesh = input.mesh;
    let mut options = input.options;
    a4_common::apply_overrides(&mut options, &["quiet=1", "quality=1", "min_angle=61"]);
    let error = meshew::run_mesh_pipeline(&mut mesh, &options, &mut NullSink)
        .expect_err("min_angle=61 must hit the Steiner limit");
    assert!(matches!(error, TangleError::QualityLimit(_)));
    assert_eq!(error.status(), TangleStatus::TangleErrMesh);
    assert!(error.reported_at_source());
    assert!(
        error
            .message()
            .starts_with("Error: quality refinement stopped at its limit of")
    );
}

#[test]
fn quality_limit_classification_is_by_variant_not_by_message_text() {
    // The typed variant alone marks the pre-reported failure (issue #104):
    // an ordinary Mesh error whose text starts with the old prefix must
    // print at the boundary, not be classified as pre-reported. The live
    // message bytes stay pinned by the pipeline test above, so this test
    // needs only the old prefix text, not the full reason.
    let text = "Error: quality refinement stopped at its limit of 10000 added points";
    let quality_limit = TangleError::QualityLimit(String::from(text));
    assert!(quality_limit.reported_at_source());
    assert_eq!(quality_limit.status(), TangleStatus::TangleErrMesh);

    let mesh = TangleError::Mesh(String::from(text));
    assert_eq!(mesh.message(), quality_limit.message());
    assert!(!mesh.reported_at_source());
    assert_eq!(mesh.status(), TangleStatus::TangleErrMesh);
}

#[test]
fn successful_pbc_pipeline_units_build_output_pairs() {
    let (mesh, status) = run_pipeline(
        "crates/meshew/tests/fixtures/a4/pbc-success.poly",
        &["quiet=1", "edges=1", "reorder=1", "jettison=1"],
    );
    assert_eq!(status, TangleStatus::TangleOk);
    assert_eq!(mesh.pbc_pairs.len(), 2);
    assert_eq!(mesh.pbc_twin.len(), 4);
    assert_eq!(mesh.pbc_node_type.len(), 4);
    assert_eq!(mesh.pbc_defs.len(), 1);
}
