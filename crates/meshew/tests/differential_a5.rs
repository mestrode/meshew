// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use a3_common::repo_root;
use meshew_io::console::NullSink;
use meshew_io::mesh::{AGEDef, Marker, Mesh, Options, PBCNodePair, Point, Segment, Triangle};
use meshew_io::writers::{
    write_edge_file, write_ele_file, write_neigh_file, write_node_file, write_pbc_file,
    write_poly_file,
};

fn oracle_binary() -> &'static Path {
    static ORACLE: OnceLock<PathBuf> = OnceLock::new();
    ORACLE.get_or_init(|| {
        let root = repo_root();
        let binary = root.join("target/a5-writer-oracle");
        let mut compiler = Command::new("g++");
        compiler.args(["-O3", "-ffp-contract=off", "-std=c++17"]);
        #[cfg(target_os = "linux")]
        compiler.arg("-static");
        let output = compiler
            .current_dir(&root)
            .args([
                "-I",
                "vendor/tangle",
                "crates/meshew/tests/cpp/writer_oracle.cpp",
                "vendor/tangle/float256.cpp",
                "-lm",
                "-o",
            ])
            .arg(&binary)
            .output()
            .expect("spawn live C++ A5 writer oracle build");
        assert!(
            output.status.success(),
            "live C++ A5 writer oracle build failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        binary
    })
}

fn point(x: f64, y: f64, marker: i32, a0: f64, a1: f64, lfs: f64) -> Point {
    Point {
        x,
        y,
        marker: Marker::from_raw(marker),
        attribs: vec![a0, a1],
        lfs,
        ..Point::default()
    }
}

fn segment(v0: i32, v1: i32, marker: i32, lfs: f64) -> Segment {
    Segment {
        v0,
        v1,
        marker: Marker::from_raw(marker),
        lfs,
        ..Segment::default()
    }
}

fn make_mesh() -> Mesh {
    Mesh {
        vertices: vec![
            point(10.0, 0.0, 2, 0.1, 1e20, 0.25),
            point(0.0, 10.0, 3, -0.0, 3.5, -1.0),
            point(11.0, 0.0, 0, 2.25, 4.5, 0.5),
            point(0.0, 11.0, 9, 5.25, 6.5, -1.0),
        ],
        triangles: vec![
            Triangle {
                v: [0, 1, 2],
                neighbors: [-1, 1, -1],
                region_attrib: 2.5,
                ..Triangle::default()
            },
            Triangle {
                v: [1, 3, 2],
                neighbors: [0, -1, -1],
                region_attrib: -0.0,
                ..Triangle::default()
            },
        ],
        segments: vec![
            segment(0, 1, 0, 0.5),
            segment(1, 2, 7, -1.0),
            segment(2, 3, 0, 0.25),
            segment(3, 0, 4, -1.0),
        ],
        edges: vec![(0, 1), (1, 2), (2, 3), (0, 2), (1, 3)],
        pbc_pairs: vec![
            PBCNodePair {
                node_a: 0,
                node_b: 2,
                type_: 0,
            },
            PBCNodePair {
                node_a: 1,
                node_b: 3,
                type_: 1,
            },
        ],
        age_defs: vec![AGEDef {
            name: "tied-ring".to_string(),
            format: 1,
            inner_angle: 0.0,
            outer_angle: 0.0,
            ri: 10.0,
            ro: 11.0,
            total_arc_length: 90.0,
            cx: 0.0,
            cy: 0.0,
            n: 2,
            inner_nodes: vec![0, 1],
            outer_nodes: vec![2, 3],
        }],
        ..Mesh::default()
    }
}

fn assert_bytes(case: &str, expected: &[u8], actual: &[u8]) {
    if expected == actual {
        return;
    }
    let offset = expected
        .iter()
        .zip(actual)
        .position(|(left, right)| left != right)
        .unwrap_or(expected.len().min(actual.len()));
    let line = expected[..offset]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1;
    let column = expected[..offset]
        .rsplit(|byte| *byte == b'\n')
        .next()
        .map_or(offset + 1, |tail| tail.len() + 1);
    let context = |bytes: &[u8]| {
        let start = offset.saturating_sub(24);
        let end = (offset + 48).min(bytes.len());
        bytes[start..end]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    panic!(
        "{case}: byte {offset}, line {line}, column {column}; expected {} bytes, actual {} bytes\nexpected hex: {}\nactual hex:   {}",
        expected.len(),
        actual.len(),
        context(expected),
        context(actual)
    );
}

#[test]
fn writers_and_tied_age_rings_match_live_cpp_byte_for_byte() {
    let root = repo_root();
    let work = root.join("target/a5-writer-differential");
    fs::create_dir_all(&work).expect("create writer differential directory");
    for index in ["one", "zero"] {
        for edge_mode in ["flags", "counts"] {
            let case = format!("{index}-{edge_mode}");
            let expected_dir = work.join(format!("{case}-cpp"));
            let actual_dir = work.join(format!("{case}-rust"));
            fs::create_dir_all(&expected_dir).expect("create C++ output directory");
            fs::create_dir_all(&actual_dir).expect("create Rust output directory");
            let output = Command::new(oracle_binary())
                .arg(&expected_dir)
                .arg(index)
                .arg(edge_mode)
                .output()
                .expect("run live C++ A5 writer oracle");
            assert!(
                output.status.success(),
                "{case}: C++ writer oracle failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );

            let mut mesh = make_mesh();
            if edge_mode == "flags" {
                mesh.edge_boundary = vec![1, 0, 1, 1, 1];
            }
            let options = Options {
                zero_indexed: index == "zero",
                ..Options::default()
            };
            let base = actual_dir.join("mesh");
            let base = base.to_string_lossy();
            write_node_file(
                &format!("{base}.node"),
                &mesh.vertices,
                2,
                true,
                &options,
                &mut NullSink,
            );
            write_ele_file(&format!("{base}.ele"), &mesh, true, &options, &mut NullSink);
            write_edge_file(&format!("{base}.edge"), &mesh, &options, &mut NullSink);
            write_neigh_file(&format!("{base}.neigh"), &mesh, &options, &mut NullSink);
            write_poly_file(&format!("{base}.poly"), &mesh, &options, &mut NullSink);
            write_pbc_file(&format!("{base}.pbc"), &mesh, &options, &mut NullSink);

            for extension in ["node", "ele", "edge", "neigh", "poly", "pbc"] {
                let name = format!("mesh.{extension}");
                let expected = fs::read(expected_dir.join(&name)).expect("read C++ writer output");
                let actual = fs::read(actual_dir.join(&name)).expect("read Rust writer output");
                assert_bytes(&format!("{case}/{name}"), &expected, &actual);
            }
        }
    }
}
