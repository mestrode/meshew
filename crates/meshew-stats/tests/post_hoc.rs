// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Post-hoc seam tests (issue #82, Rung 2): the meshew-stats binary over
//! the meshew-io .ele reader, and the round trip through real writer
//! output back into the same from_mesh report.

use std::process::Command;

use meshew_io::console::NullSink;
use meshew_io::mesh::{Mesh, Options};
use meshew_stats::from_mesh;

fn fixture_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("meshew-stats-posthoc-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create fixture dir");
    dir
}

fn write_square_pair(dir: &std::path::Path) {
    // tangle-written shape: 1-based ids and .ele indices, no attribs.
    std::fs::write(
        dir.join("square.node"),
        "4 2 0 0\n1 0 0\n2 2 0\n3 2 2\n4 0 2\n",
    )
    .expect("write node");
    std::fs::write(dir.join("square.ele"), "2 3 0\n1 1 2 3\n2 1 3 4\n").expect("write ele");
}

#[test]
fn binary_prints_the_report_block_on_stdout() {
    let dir = fixture_dir("happy");
    write_square_pair(&dir);
    let output = Command::new(env!("CARGO_BIN_EXE_meshew-stats"))
        .arg(dir.join("square.node"))
        .output()
        .expect("run meshew-stats");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.starts_with(
        "Statistics: 4 vertices, 2 triangles, 0 segments, 4 boundary edges, 0 unused vertices\n"
    ));
    assert!(stdout.contains("Steiner points: n/a\n"));
    assert!(stdout.contains("  Areas:                total=4                   min=2                   max=2                   mean=2\n"));
    assert!(stdout.contains("  Degenerate triangles: 0\n"));
    assert!(
        stdout
            .contains("  Size gradation (adjacent h ratio): max=1 mean=1, pairs above 2: 0 of 1\n")
    );
    assert!(stdout.contains(
        "  Vertex valence: min=2 max=3 mean=2.5, irregular interior (!=6): 0, irregular boundary (!=4): 4\n"
    ));
    assert!(stdout.contains(
        "  Quality score: 89/100 (shape mean 0.8660, shape p1 0.8660, gradation 1.0000)\n"
    ));
}

#[test]
fn binary_prints_the_mesh_internal_weak_spots() {
    // One collinear triangle: the pipeline cannot produce it, so the
    // pair is written directly (issue #90's post-hoc pin).
    let dir = fixture_dir("degenerate");
    std::fs::write(
        dir.join("degenerate.node"),
        "3 2 0 0
1 0 0
2 1 0
3 2 0
",
    )
    .expect("write node");
    std::fs::write(
        dir.join("degenerate.ele"),
        "1 3 0
1 1 2 3
",
    )
    .expect("write ele");
    let output = Command::new(env!("CARGO_BIN_EXE_meshew-stats"))
        .arg(dir.join("degenerate.node"))
        .output()
        .expect("run meshew-stats");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.contains(
        "  Degenerate triangles: 1
"
    ));
    assert!(stdout.contains(
        "  Weak spots (degenerate): 1 triangles
    (1, 0)
"
    ));
}

#[test]
fn binary_without_the_ele_sibling_fails_with_nofile() {
    let dir = fixture_dir("noele");
    std::fs::write(
        dir.join("square.node"),
        "4 2 0 0\n1 0 0\n2 2 0\n3 2 2\n4 0 2\n",
    )
    .expect("write node");
    let output = Command::new(env!("CARGO_BIN_EXE_meshew-stats"))
        .arg(dir.join("square.node"))
        .output()
        .expect("run meshew-stats");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(stderr.contains("Cannot open"));
}

#[test]
fn binary_without_arguments_prints_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_meshew-stats"))
        .output()
        .expect("run meshew-stats");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(stderr.starts_with("Usage: meshew-stats "));
}

#[test]
fn post_hoc_report_matches_the_in_memory_report() {
    let dir = fixture_dir("roundtrip");
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../meshew/tests/fixtures/a4/square.poly");
    std::fs::copy(fixture, dir.join("square.poly")).expect("copy fixture");

    let mut opts = Options {
        pslg: true,
        ..Options::default()
    };
    let resolved =
        meshew_io::intake::resolve_input(dir.join("square.poly").to_str().unwrap(), &opts);
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    meshew_io::intake::read_input(
        &resolved.input_file,
        &mut mesh,
        &mut opts,
        &mut n_attribs,
        &mut n_markers,
        &mut NullSink,
    )
    .expect("read fixture");
    meshew::run_mesh_pipeline(&mut mesh, &opts, &mut NullSink).expect("pipeline");
    let in_memory = from_mesh(&mesh);
    meshew_io::outputs::write_outputs(
        &resolved.base,
        &mesh,
        &opts,
        n_attribs,
        n_markers,
        &mut NullSink,
    );

    let mut remesh = Mesh::default();
    let mut na = 0;
    let mut nm = 0;
    meshew_io::poly_reader::read_node_file(
        &format!("{}.1.node", resolved.base),
        &mut remesh,
        &mut na,
        &mut nm,
        &mut NullSink,
    )
    .expect("re-read node");
    meshew_io::ele_reader::read_ele_file(&format!("{}.1.ele", resolved.base), &mut remesh)
        .expect("re-read ele");
    let post_hoc = from_mesh(&remesh);

    // Not reconstructible from the result-file pair:
    assert_eq!(post_hoc.steiner, None);
    assert_eq!(post_hoc.n_segments, 0);
    // Every metric section identical to the in-memory report:
    assert_eq!(post_hoc.n_vertices, in_memory.n_vertices);
    assert_eq!(post_hoc.n_triangles, in_memory.n_triangles);
    assert_eq!(post_hoc.n_boundary_edges, in_memory.n_boundary_edges);
    assert_eq!(post_hoc.n_unused_vertices, in_memory.n_unused_vertices);
    assert_eq!(post_hoc.n_unique_edges, in_memory.n_unique_edges);
    assert_eq!(post_hoc.total_area, in_memory.total_area);
    assert_eq!(post_hoc.areas, in_memory.areas);
    assert_eq!(post_hoc.angles, in_memory.angles);
    assert_eq!(post_hoc.angle_histogram, in_memory.angle_histogram);
    assert_eq!(post_hoc.aspect_ratio, in_memory.aspect_ratio);
    assert_eq!(post_hoc.radius_ratio, in_memory.radius_ratio);
    assert_eq!(post_hoc.quality_coefficient, in_memory.quality_coefficient);
    assert_eq!(post_hoc.edge_lengths, in_memory.edge_lengths);
    assert_eq!(post_hoc.n_degenerate, in_memory.n_degenerate);
    assert_eq!(post_hoc.gradation, in_memory.gradation);
    assert_eq!(post_hoc.valence, in_memory.valence);
    // The mesh-internal weak spots survive the file roundtrip (the
    // constraint spots need options and stay absent on this path):
    assert_eq!(post_hoc.weak_spots, in_memory.weak_spots);
    assert_eq!(post_hoc.quality_score, in_memory.quality_score);
    // The real pipeline output pins the reference point: the 2:1
    // rectangle fixture, two scalene triangles with q = 2*sqrt(3)/5
    // and one interior pair of ratio 1, so
    // 100*(0.8*2*sqrt(3)/5 + 0.2) = 75.42... rounds to 75.
    let score = in_memory.quality_score.expect("pipeline mesh scores");
    assert_eq!(score.score, 75);
}

#[test]
fn binary_with_input_argument_reconstructs_steiner_and_jettisoned() {
    let dir = fixture_dir("reconstruct");
    // Output: the input triangle plus one Steiner point at (5, 5).
    std::fs::write(
        dir.join("out.node"),
        "4 2 0 0\n1 0 0\n2 1 0\n3 0 1\n4 5 5\n",
    )
    .expect("write out.node");
    std::fs::write(dir.join("out.ele"), "1 3 0\n1 1 2 3\n").expect("write out.ele");
    std::fs::write(dir.join("input.node"), "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n")
        .expect("write input.node");
    let output = Command::new(env!("CARGO_BIN_EXE_meshew-stats"))
        .arg(dir.join("out.node"))
        .arg(dir.join("input.node"))
        .output()
        .expect("run meshew-stats");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.contains("  Steiner points: 1 (reconstructed)\n"));
    assert!(stdout.contains("  Jettisoned vertices: 0 (reconstructed)\n"));
    assert!(stdout.contains(
        "Statistics: 4 vertices, 1 triangles, 0 segments, 3 boundary edges, 1 unused vertices\n"
    ));
}
