// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;
mod a4_common;

use a3_common::repo_root;
use a4_common::compare_delaunay;

#[test]
fn delaunay_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/CircleOnBoundary.poly",
        "vendor/tangle/grid2.poly",
        "vendor/tangle/bigGrid2.poly",
        "vendor/tangle/nearline.poly",
        "vendor/tangle/two_circles.poly",
        "crates/meshew/tests/fixtures/readers/lfs.node",
    ] {
        compare_delaunay(relative, &root.join(relative));
    }
}

#[test]
fn pipeline_matches_live_cpp_field_by_field() {
    let root = repo_root();
    let relative = "vendor/tangle/CircleOnBoundary.poly";
    a4_common::compare_pipeline(relative, &root.join(relative), &["quiet=1"]);
}

#[test]
fn pipeline_feature_matrix_matches_live_cpp() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/grid3.poly",
        "vendor/tangle/grid4.poly",
        "vendor/tangle/myExample.poly",
        "vendor/tangle/two_circles.poly",
        "vendor/tangle/nearline.poly",
        "vendor/tangle/corridor_spur.poly",
        "vendor/tangle/seg_in_hole.poly",
        "vendor/tangle/kelvin_half.poly",
        "vendor/tangle/kelvin_touch.poly",
        "vendor/tangle/wedge_pbc.poly",
        "vendor/tangle/pbc_mismatch.poly",
        "vendor/tangle/heat_per.feh",
        "vendor/tangle/heat_anti.feh",
        "vendor/tangle/heat_rad.feh",
        "vendor/tangle/strips.fee",
    ] {
        a4_common::compare_pipeline(
            relative,
            &root.join(relative),
            &["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        );
    }
}

#[test]
fn pipeline_quality_matrix_matches_live_cpp() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/myExample.poly",
        "vendor/tangle/two_circles.poly",
        "vendor/tangle/corridor_spur.poly",
        "vendor/tangle/seg_in_hole.poly",
        "vendor/tangle/kelvin_half.poly",
        "vendor/tangle/wedge_pbc.poly",
        "vendor/tangle/heat_per.feh",
        "vendor/tangle/strips.fee",
    ] {
        a4_common::compare_pipeline(
            relative,
            &root.join(relative),
            &[
                "quiet=1",
                "quality=1",
                "min_angle=25",
                "edges=1",
                "reorder=1",
                "jettison=1",
            ],
        );
    }
}

#[test]
fn pipeline_refusals_match_live_cpp() {
    let root = repo_root();
    for (relative, overrides) in [
        (
            "crates/meshew/tests/fixtures/a4/square.poly",
            vec!["quiet=1", "quality=1", "min_angle=61"],
        ),
        (
            "vendor/tangle/pbc_mismatch.poly",
            vec!["quiet=1", "quality=1", "min_angle=25"],
        ),
        (
            "crates/meshew/tests/fixtures/readers/base-min.poly",
            vec!["quiet=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/duplicate-refusal.poly",
            vec!["quiet=1", "clean_pslg=1", "clean_tol=0"],
        ),
    ] {
        a4_common::compare_pipeline(relative, &root.join(relative), &overrides);
    }
}

#[test]
fn clean_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/nearline.poly",
        "vendor/tangle/corridor_spur.poly",
        "vendor/tangle/two_circles.poly",
        "vendor/tangle/seg_in_hole.poly",
    ] {
        for tolerance in ["-2", "-1", "0.000001"] {
            a4_common::compare_clean(
                relative,
                &root.join(relative),
                &["quiet=1", &format!("clean_tol={tolerance}")],
            );
        }
    }
}

#[test]
fn constraints_match_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/CircleOnBoundary.poly",
        "vendor/tangle/nearline.poly",
        "vendor/tangle/corridor_spur.poly",
        "vendor/tangle/kelvin_touch.poly",
        "vendor/tangle/two_circles.poly",
    ] {
        a4_common::compare_constraints(relative, &root.join(relative), &["quiet=1"]);
    }
}

#[test]
fn regions_match_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/myExample.poly",
        "vendor/tangle/two_circles.poly",
        "vendor/tangle/seg_in_hole.poly",
        "vendor/tangle/heat_rad.feh",
    ] {
        a4_common::compare_regions(relative, &root.join(relative), &["quiet=1", "regions=1"]);
    }
}

#[test]
fn pbc_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/wedge_pbc.poly",
        "vendor/tangle/pbc_mismatch.poly",
        "vendor/tangle/heat_per.feh",
        "vendor/tangle/heat_anti.feh",
        "vendor/tangle/kelvin_half.poly",
        "vendor/tangle/strips.fee",
    ] {
        a4_common::compare_pbc(relative, &root.join(relative), &["quiet=1"]);
    }
}

#[test]
fn refinement_stage_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/two_circles.poly",
        "vendor/tangle/heat_per.feh",
    ] {
        a4_common::compare_refine(
            relative,
            &root.join(relative),
            &["quiet=1", "quality=1", "min_angle=25"],
        );
    }
    a4_common::compare_refine(
        "steiner-refusal",
        &root.join("crates/meshew/tests/fixtures/a4/square.poly"),
        &["quiet=1", "quality=1", "min_angle=61"],
    );
}

#[test]
fn edge_extraction_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/CircleOnBoundary.poly",
        "vendor/tangle/two_circles.poly",
    ] {
        a4_common::compare_edges(relative, &root.join(relative), &["quiet=1"]);
    }
}

#[test]
fn lawson_insertion_matches_live_cpp_field_by_field() {
    let root = repo_root();
    let path = root.join("vendor/tangle/grid2.poly");
    for overrides in [
        vec!["quiet=1"],
        vec!["quiet=1", "insert_x=0.25", "insert_y=0.25", "insert_hint=0"],
        vec!["quiet=1", "insert_index=0"],
        vec!["quiet=1", "insert_x=100", "insert_y=100"],
    ] {
        a4_common::compare_insertion("lawson-insertion", &path, &overrides);
    }
}

#[test]
fn triangle_metric_matches_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "vendor/tangle/grid2.poly",
        "vendor/tangle/two_circles.poly",
        "crates/meshew/tests/fixtures/readers/lfs.node",
    ] {
        a4_common::compare_metric(
            relative,
            &root.join(relative),
            &[
                "quiet=1",
                "min_angle=25",
                "area_limit=1",
                "max_area=0.01",
                "regions=1",
            ],
        );
    }
}

#[test]
fn synthetic_pipelines_match_live_cpp_field_by_field() {
    let root = repo_root();
    for (relative, overrides) in [
        (
            "crates/meshew/tests/fixtures/a4/square.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/clean-crossing.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/clean-duplicates.poly",
            vec![
                "quiet=1",
                "clean_pslg=1",
                "clean_tol=0.000001",
                "edges=1",
                "reorder=1",
                "jettison=1",
            ],
        ),
        (
            "crates/meshew/tests/fixtures/a4/hole-region.poly",
            vec![
                "quiet=1",
                "regions=1",
                "area_limit=1",
                "edges=1",
                "reorder=1",
                "jettison=1",
            ],
        ),
        (
            "crates/meshew/tests/fixtures/a4/regions.poly",
            vec![
                "quiet=1",
                "regions=1",
                "area_limit=1",
                "edges=1",
                "reorder=1",
                "jettison=1",
            ],
        ),
        (
            "crates/meshew/tests/fixtures/a4/pbc-success.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/pbc-refusal.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/rcm-ties.poly",
            vec![
                "quiet=1",
                "regions=1",
                "area_limit=1",
                "edges=1",
                "reorder=1",
                "jettison=1",
            ],
        ),
        (
            "crates/meshew/tests/fixtures/a4/shift-roundtrip.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
        (
            "crates/meshew/tests/fixtures/a4/collinear.poly",
            vec!["quiet=1", "edges=1", "reorder=1", "jettison=1"],
        ),
    ] {
        a4_common::compare_pipeline(relative, &root.join(relative), &overrides);
    }
}

#[test]
fn synthetic_stages_match_live_cpp_field_by_field() {
    let root = repo_root();
    for relative in [
        "crates/meshew/tests/fixtures/a4/clean-crossing.poly",
        "crates/meshew/tests/fixtures/a4/clean-duplicates.poly",
    ] {
        a4_common::compare_clean(
            relative,
            &root.join(relative),
            &["quiet=1", "clean_tol=0.000001"],
        );
        a4_common::compare_constraints(relative, &root.join(relative), &["quiet=1"]);
        a4_common::compare_edges(relative, &root.join(relative), &["quiet=1"]);
    }
    for relative in [
        "crates/meshew/tests/fixtures/a4/hole-region.poly",
        "crates/meshew/tests/fixtures/a4/regions.poly",
        "crates/meshew/tests/fixtures/a4/rcm-ties.poly",
    ] {
        a4_common::compare_regions(
            relative,
            &root.join(relative),
            &["quiet=1", "regions=1", "area_limit=1"],
        );
    }
    for relative in [
        "crates/meshew/tests/fixtures/a4/pbc-success.poly",
        "crates/meshew/tests/fixtures/a4/pbc-refusal.poly",
    ] {
        a4_common::compare_pbc(relative, &root.join(relative), &["quiet=1"]);
    }
    a4_common::compare_refine(
        "synthetic-quality",
        &root.join("crates/meshew/tests/fixtures/a4/hole-region.poly"),
        &[
            "quiet=1",
            "quality=1",
            "min_angle=25",
            "regions=1",
            "area_limit=1",
        ],
    );
}

#[test]
fn repeated_serial_runs_are_bit_identical() {
    let root = repo_root();
    let relative = "crates/meshew/tests/fixtures/a4/rcm-ties.poly";
    let path = root.join(relative);
    let overrides = [
        "quiet=1",
        "regions=1",
        "area_limit=1",
        "edges=1",
        "reorder=1",
        "jettison=1",
    ];
    let expected = a4_common::run_oracle("pipeline", &path, &overrides);
    let mut first: Option<String> = None;
    for run in 0..4 {
        let input = a4_common::read_input(&path);
        assert_eq!(input.status, 0, "Rust reader failed on run {run}");
        let mut mesh = input.mesh;
        let mut options = input.options;
        a4_common::apply_overrides(&mut options, &overrides);
        let mut state = meshew::PipelineState::default();
        let status = match meshew::run_mesh_pipeline(&mut mesh, &options, &mut state) {
            Ok(()) => 0,
            Err(error) => error.status() as i32,
        };
        let actual = a4_common::mesh_dump(
            status,
            state.eps,
            &mesh,
            &options,
            input.n_attribs,
            input.n_markers,
        );
        a4_common::assert_dump("live C++ repeated serial run", &expected, &actual);
        if let Some(reference) = &first {
            a4_common::assert_dump("Rust repeated serial run", reference, &actual);
        } else {
            first = Some(actual);
        }
    }
}

fn make_sort_items(n: usize, pattern: i32) -> Vec<(i32, usize)> {
    let mut state = 0x6d2b79f5u32
        ^ (n as u32)
            .wrapping_mul(131)
            .wrapping_add((pattern as u32).wrapping_mul(17));
    (0..n)
        .map(|i| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = state;
            let key = match pattern {
                0 => 0,
                1 => (r & 1) as i32,
                2 => (r % 7) as i32,
                3 => (r % 17) as i32,
                4 => i as i32,
                5 => n as i32 - i as i32,
                6 => {
                    if i < n / 2 {
                        i as i32
                    } else {
                        n as i32 - i as i32
                    }
                }
                _ => ((r >> 16) % 5) as i32 - 2,
            };
            (key, i)
        })
        .collect()
}

#[test]
fn libstdcxx_sort_and_heap_tie_order_match_live_cpp() {
    let expected = a4_common::run_oracle("sort", std::path::Path::new("unused"), &[]);
    let mut lines = expected.lines();
    let mut cases = 0;
    while let Some(header) = lines.next() {
        let fields: Vec<_> = header.split_whitespace().collect();
        assert_eq!(fields.len(), 4, "malformed sort oracle header: {header}");
        assert_eq!(fields[0], "case");
        let kind = fields[1];
        let pattern: i32 = fields[2].parse().unwrap();
        let n: usize = fields[3].parse().unwrap();
        let id_line = lines.next().expect("sort oracle id line");
        let expected_ids: Vec<usize> = id_line
            .split_whitespace()
            .map(|value| value.parse().unwrap())
            .collect();
        assert_eq!(expected_ids.len(), n);
        let mut values = make_sort_items(n, pattern);
        match kind {
            "sort" => meshew::cpp_sort_by(&mut values, |a, b| a.0 < b.0),
            "heap" => meshew::cpp_heap_sort_by(&mut values, |a, b| a.0 < b.0),
            other => panic!("unknown sort oracle kind: {other}"),
        }
        let actual_ids: Vec<usize> = values.iter().map(|value| value.1).collect();
        assert_eq!(
            actual_ids, expected_ids,
            "{kind} tie order differs for pattern {pattern}, length {n}"
        );
        assert!(values.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        cases += 1;
    }
    assert_eq!(cases, 23 * 8 * 2);
}
