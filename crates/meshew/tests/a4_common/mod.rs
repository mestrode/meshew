// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#![allow(dead_code)]

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::a3_common::{InputFormat, MeshInput, read_mesh, repo_root};
use meshew::PipelineState;
use meshew_io::console::NullSink;
use meshew_io::mesh::{Marker, Mesh, Options, Point};

/// The format the harness itself derives from the fixture extension.
/// Deliberately independent of the intake's derivation: the case
/// tables are drift tripwires, so this mapping must not delegate to
/// the intake seam; a divergence between the two has to fail the
/// tests, not follow silently.
pub fn input_kind(path: &Path) -> InputFormat {
    match path.extension().and_then(|value| value.to_str()) {
        Some("node") => InputFormat::Node,
        Some("poly") => InputFormat::Poly,
        Some("fem" | "fee" | "feh" | "fec") => InputFormat::Fem,
        other => panic!("unsupported A4 input extension: {other:?}"),
    }
}

/// Reads one A4 case input through the reader harness, deriving the
/// kind from the fixture extension (not to be confused with the
/// intake seam's `read_input`).
pub fn read_case(path: &Path) -> MeshInput {
    read_mesh(input_kind(path), path)
}

fn oracle_binary() -> &'static Path {
    static ORACLE: OnceLock<PathBuf> = OnceLock::new();
    ORACLE.get_or_init(|| {
        let root = repo_root();
        let binary = root.join("target/a4-pipeline-oracle");
        let mut compiler = Command::new("g++");
        compiler.args(["-O3", "-ffp-contract=off", "-std=c++17"]);
        #[cfg(target_os = "linux")]
        compiler.arg("-static");
        let output = compiler
            .current_dir(&root)
            .args([
                "-I",
                "vendor/tangle",
                "-I",
                "crates/meshew/tests/cpp",
                "crates/meshew/tests/cpp/pipeline_oracle.cpp",
                "vendor/tangle/float256.cpp",
                "-lm",
                "-o",
            ])
            .arg(&binary)
            .output()
            .expect("spawn live C++ A4 oracle build");
        assert!(
            output.status.success(),
            "live C++ A4 oracle build failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        binary
    })
}

pub fn run_oracle(stage: &str, path: &Path, overrides: &[&str]) -> String {
    let output = Command::new(oracle_binary())
        .arg(stage)
        .arg(path)
        .args(overrides)
        .output()
        .expect("run live C++ A4 oracle");
    assert!(
        !output.stdout.is_empty(),
        "C++ A4 oracle produced no dump: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8 C++ A4 oracle dump")
}

fn dump_with_header(
    header: String,
    mesh: &Mesh,
    options: &Options,
    n_attribs: i32,
    n_markers: i32,
) -> String {
    let mut text = header;
    crate::a3_common::dump_mesh(&mut text, mesh, options, n_attribs, n_markers);
    text
}

pub fn mesh_dump(
    status: i32,
    eps: f64,
    mesh: &Mesh,
    options: &Options,
    n_attribs: i32,
    n_markers: i32,
) -> String {
    dump_with_header(
        format!("status {status}\neps {:016x}\n", eps.to_bits()),
        mesh,
        options,
        n_attribs,
        n_markers,
    )
}

/// The composed-pipeline dump: no eps line (ADR 0012). The stage dumps
/// keep pinning eps through the state build_delaunay returns.
pub fn mesh_dump_no_eps(
    status: i32,
    mesh: &Mesh,
    options: &Options,
    n_attribs: i32,
    n_markers: i32,
) -> String {
    dump_with_header(
        format!("status {status}\n"),
        mesh,
        options,
        n_attribs,
        n_markers,
    )
}

pub fn assert_dump(case: &str, expected: &str, actual: &str) {
    if expected == actual {
        return;
    }
    let offset = expected
        .as_bytes()
        .iter()
        .zip(actual.as_bytes())
        .position(|(left, right)| left != right)
        .unwrap_or(expected.len().min(actual.len()));
    let line = expected[..offset]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    let column = expected[..offset]
        .rsplit_once('\n')
        .map_or(offset + 1, |(_, tail)| tail.len() + 1);
    panic!(
        "{case}: dump differs at byte {offset}, line {line}, column {column}; expected {} bytes, actual {} bytes\nexpected tail: {}\nactual tail: {}",
        expected.len(),
        actual.len(),
        String::from_utf8_lossy(&expected.as_bytes()[offset.min(expected.len())..]),
        String::from_utf8_lossy(&actual.as_bytes()[offset.min(actual.len())..]),
    );
}

pub fn render_delaunay(case: &str, path: &Path) -> String {
    let input = read_case(path);
    assert_eq!(input.status, 0, "{case}: Rust reader failed");
    let mut mesh = input.mesh;
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    mesh_dump(
        0,
        state.eps,
        &mesh,
        &input.options,
        input.n_attribs,
        input.n_markers,
    )
}

pub fn compare_delaunay(case: &str, path: &Path) {
    let actual = render_delaunay(case, path);
    let expected = run_oracle("delaunay", path, &[]);
    assert_dump(case, &expected, &actual);
}

pub fn apply_overrides(options: &mut Options, overrides: &[&str]) {
    for arg in overrides {
        let Some((key, value)) = arg.split_once('=') else {
            continue;
        };
        let boolean = value == "1" || value == "true";
        match key {
            "pslg" => options.pslg = boolean,
            "no_poly_out" => options.no_poly_out = boolean,
            "dump_poly" => options.dump_poly = boolean,
            "jettison" => options.jettison = boolean,
            "quality" => options.quality = boolean,
            "min_angle" => options.min_angle = value.parse().unwrap(),
            "edges" => options.edges = boolean,
            "regions" => options.regions = boolean,
            "area_limit" => options.area_limit = boolean,
            "max_area" => options.max_area = value.parse().unwrap(),
            "zero_indexed" => options.zero_indexed = boolean,
            "quiet" => options.quiet = boolean,
            "suppress_iter" => options.suppress_iter = boolean,
            "no_holes" => options.no_holes = boolean,
            "no_steiner" => options.no_steiner = boolean,
            "neighbors" => options.neighbors = boolean,
            "stamp" => options.stamp = boolean,
            "clean_pslg" => options.clean_pslg = boolean,
            "clean_tol" => options.clean_tol = value.parse().unwrap(),
            "no_lfs_output" => options.no_lfs_output = boolean,
            "reorder" => options.reorder = boolean,
            _ => {}
        }
    }
}

pub fn render_pipeline(case: &str, path: &Path, overrides: &[&str]) -> String {
    let input = read_case(path);
    assert_eq!(input.status, 0, "{case}: Rust reader failed");
    let mut mesh = input.mesh;
    let mut options = input.options;
    apply_overrides(&mut options, overrides);
    let status = match meshew::run_mesh_pipeline(&mut mesh, &options, &mut NullSink) {
        Ok(()) => 0,
        Err(error) => error.status() as i32,
    };
    mesh_dump_no_eps(status, &mesh, &options, input.n_attribs, input.n_markers)
}

pub fn compare_pipeline(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_pipeline(case, path, overrides);
    let expected = run_oracle("pipeline", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_stage<F>(case: &str, path: &Path, overrides: &[&str], run: F) -> String
where
    F: FnOnce(&mut Mesh, &Options) -> (i32, PipelineState),
{
    let input = read_case(path);
    assert_eq!(input.status, 0, "{case}: Rust reader failed");
    let mut mesh = input.mesh;
    let mut options = input.options;
    apply_overrides(&mut options, overrides);
    let (status, state) = run(&mut mesh, &options);
    mesh_dump(
        status,
        state.eps,
        &mesh,
        &options,
        input.n_attribs,
        input.n_markers,
    )
}

pub fn compare_stage<F>(case: &str, path: &Path, stage: &str, overrides: &[&str], run: F)
where
    F: FnOnce(&mut Mesh, &Options) -> (i32, PipelineState),
{
    let actual = render_stage(case, path, overrides, run);
    let expected = run_oracle(stage, path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_clean(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, options| {
        let mut tolerance = options.clean_tol;
        meshew::clean_pslg(mesh, &mut tolerance, options.quiet, &mut NullSink);
        (0, PipelineState::default())
    })
}

pub fn compare_clean(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_clean(case, path, overrides);
    let expected = run_oracle("clean", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_constraints(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, options| {
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        (
            meshew::enforce_constraints(mesh, options.quiet, &state, &mut NullSink),
            state,
        )
    })
}

pub fn compare_constraints(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_constraints(case, path, overrides);
    let expected = run_oracle("constraints", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_regions(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, options| {
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        meshew::enforce_constraints(mesh, options.quiet, &state, &mut NullSink);
        if options.pslg {
            meshew::remove_holes(mesh, options, &state);
        }
        meshew::build_pbc_twin_from_cdt(mesh, &mut NullSink);
        meshew::assign_regions(mesh, options, &state);
        (0, state)
    })
}

pub fn compare_regions(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_regions(case, path, overrides);
    let expected = run_oracle("regions", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_pbc(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, options| {
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        if options.pslg {
            meshew::enforce_constraints(mesh, options.quiet, &state, &mut NullSink);
            meshew::remove_holes(mesh, options, &state);
        }
        meshew::build_pbc_twin_from_cdt(mesh, &mut NullSink);
        (0, state)
    })
}

pub fn compare_pbc(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_pbc(case, path, overrides);
    let expected = run_oracle("pbc", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_refine(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, options| {
        let n_input = mesh.vertices.len() as i32;
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        if options.pslg {
            meshew::enforce_constraints(mesh, options.quiet, &state, &mut NullSink);
            meshew::remove_holes(mesh, options, &state);
        }
        meshew::build_pbc_twin_from_cdt(mesh, &mut NullSink);
        if options.regions || options.area_limit {
            meshew::assign_regions(mesh, options, &state);
        }
        match meshew::refine_quality(mesh, options, n_input, &state, &mut NullSink) {
            Ok(()) => (0, state),
            Err(error) => (error.status() as i32, state),
        }
    })
}

pub fn compare_refine(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_refine(case, path, overrides);
    let expected = run_oracle("refine", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_edges(case: &str, path: &Path, overrides: &[&str]) -> String {
    render_stage(case, path, overrides, |mesh, _options| {
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        meshew::extract_edges(mesh);
        (0, state)
    })
}

pub fn compare_edges(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_edges(case, path, overrides);
    let expected = run_oracle("edges", path, overrides);
    assert_dump(case, &expected, &actual);
}

fn override_value<'a>(overrides: &[&'a str], key: &str) -> Option<&'a str> {
    overrides.iter().find_map(|arg| {
        let (candidate, value) = arg.split_once('=')?;
        (candidate == key).then_some(value)
    })
}

pub fn render_insertion(case: &str, path: &Path, overrides: &[&str]) -> String {
    let insert_x = override_value(overrides, "insert_x").map(|value| value.parse().unwrap());
    let insert_y = override_value(overrides, "insert_y").map(|value| value.parse().unwrap());
    let insert_hint = override_value(overrides, "insert_hint")
        .map(|value| value.parse().unwrap())
        .unwrap_or(-1);
    let insert_index = override_value(overrides, "insert_index")
        .map(|value| value.parse().unwrap())
        .unwrap_or(-1);
    render_stage(case, path, overrides, |mesh, _options| {
        let state = meshew::build_delaunay(mesh, &mut NullSink);
        mesh.rebuild_adjacency();
        let mut constrained = HashSet::new();
        for segment in &mesh.segments {
            constrained.insert(meshew_io::topology::edge_key(segment.v0, segment.v1));
        }
        let point = if insert_index >= 0 {
            mesh.vertices[insert_index as usize].clone()
        } else {
            let (mut x, mut y) = (insert_x.unwrap_or(0.0), insert_y.unwrap_or(0.0));
            if insert_x.is_none() && insert_y.is_none() && !mesh.segments.is_empty() {
                let segment = &mesh.segments[0];
                x = (mesh.vertices[segment.v0 as usize].x + mesh.vertices[segment.v1 as usize].x)
                    / 2.0;
                y = (mesh.vertices[segment.v0 as usize].y + mesh.vertices[segment.v1 as usize].y)
                    / 2.0;
            }
            Point {
                x,
                y,
                id: mesh.vertices.len() as i32,
                marker: Marker::ZERO,
                attribs: vec![],
                lfs: -1.0,
            }
        };
        let mut affected = Vec::new();
        let inserted = meshew::insert_point_lawson(
            mesh,
            &point,
            insert_hint,
            &constrained,
            &mut affected,
            None,
            0.0,
            &state,
        );
        (inserted, state)
    })
}

pub fn compare_insertion(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_insertion(case, path, overrides);
    let expected = run_oracle("insertion", path, overrides);
    assert_dump(case, &expected, &actual);
}

pub fn render_metric(case: &str, path: &Path, overrides: &[&str]) -> String {
    let input = read_case(path);
    assert_eq!(input.status, 0, "{case}: Rust reader failed");
    let mut mesh = input.mesh;
    let mut options = input.options;
    apply_overrides(&mut options, overrides);
    let state = meshew::build_delaunay(&mut mesh, &mut NullSink);
    if options.regions || options.area_limit {
        meshew::assign_regions(&mut mesh, &options, &state);
    }
    let mut actual = mesh_dump(
        0,
        state.eps,
        &mesh,
        &options,
        input.n_attribs,
        input.n_markers,
    );
    for i in 0..mesh.triangles.len() as i32 {
        if mesh.triangles[i as usize].v[0] < 0 {
            continue;
        }
        let metric = meshew::tri_metric(
            &mesh,
            i,
            options.min_angle,
            options.max_area,
            options.area_limit,
            -1.0,
            &state,
        );
        writeln!(
            actual,
            "metric {i} {:016x} {} {} {:016x} {:016x} {:016x} {:016x} {:016x} {:016x}",
            metric.metric.to_bits(),
            i32::from(metric.ang_viol),
            i32::from(metric.area_viol),
            metric.area.to_bits(),
            metric.effective_max_area.to_bits(),
            metric.la2.to_bits(),
            metric.lb2.to_bits(),
            metric.lc2.to_bits(),
            metric.cross.to_bits(),
        )
        .unwrap();
    }
    actual
}

pub fn compare_metric(case: &str, path: &Path, overrides: &[&str]) {
    let actual = render_metric(case, path, overrides);
    let expected = run_oracle("metric", path, overrides);
    assert_dump(case, &expected, &actual);
}
