// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use meshew::{
    Marker, Mesh, Options, PBCNodePair, Point, Segment, Triangle, write_edge_file, write_ele_file,
    write_neigh_file, write_node_file, write_pbc_file, write_poly_file,
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("meshew-a5-{name}-{}-{serial}", std::process::id()));
        fs::create_dir_all(&path).expect("create test directory");
        Self(path)
    }

    fn join(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: &str) -> String {
    fs::read_to_string(path).expect("read writer output")
}

fn point(x: f64, y: f64) -> Point {
    Point {
        x,
        y,
        ..Point::default()
    }
}

fn segment(v0: i32, v1: i32, marker: i32) -> Segment {
    Segment {
        v0,
        v1,
        marker: Marker::from_raw(marker),
        ..Segment::default()
    }
}

#[test]
fn node_writer_uses_shortest_round_trip_and_optional_columns() {
    let dir = TestDir::new("node");
    let mut first = point(0.1, 0.2);
    first.attribs = vec![2.5];
    first.marker = Marker::from_raw(7);
    first.lfs = 0.25;
    let mut second = point(1.0, 1.5);
    second.attribs = vec![3.5];
    second.marker = Marker::from_raw(8);
    let pts = vec![first, second];
    let filename = dir.join("mesh.node");
    write_node_file(&filename, &pts, 1, true, &Options::default());
    assert_eq!(
        read(&filename),
        "2 2 1 1
1 0.1 0.2 2.5 7 0.25
2 1 1.5 3.5 8 -1
"
    );

    let zero = dir.join("zero.node");
    write_node_file(
        &zero,
        &pts,
        1,
        true,
        &Options {
            zero_indexed: true,
            first_index: 0,
            no_lfs_output: true,
            ..Options::default()
        },
    );
    assert_eq!(
        read(&zero),
        "2 2 1 1
0 0.1 0.2 2.5 7
1 1 1.5 3.5 8
"
    );
}

#[test]
fn element_and_neighbor_writers_preserve_index_modes() {
    let dir = TestDir::new("elements");
    let mesh = Mesh {
        triangles: vec![Triangle {
            v: [0, 1, 2],
            neighbors: [-1, 1, 2],
            region_attrib: 3.5,
            ..Triangle::default()
        }],
        ..Mesh::default()
    };
    let ele = dir.join("mesh.ele");
    write_ele_file(
        &ele,
        &mesh,
        true,
        &Options {
            zero_indexed: true,
            first_index: 0,
            ..Options::default()
        },
    );
    assert_eq!(
        read(&ele),
        "1 3 1
0 0 1 2 3.5
"
    );

    let neigh = dir.join("mesh.neigh");
    write_neigh_file(&neigh, &mesh, &Options::default());
    assert_eq!(
        read(&neigh),
        "1 3
1 -1 2 3
"
    );
}

#[test]
fn edge_writer_uses_segment_markers_and_boundary_flags() {
    let dir = TestDir::new("edges");
    let mesh = Mesh {
        edges: vec![(0, 1), (1, 2), (0, 2)],
        edge_boundary: vec![1, 0, 1],
        segments: vec![segment(0, 1, 0), segment(1, 2, 7)],
        ..Mesh::default()
    };
    let filename = dir.join("mesh.edge");
    write_edge_file(
        &filename,
        &mesh,
        &Options {
            zero_indexed: true,
            first_index: 0,
            ..Options::default()
        },
    );
    assert_eq!(
        read(&filename),
        "3 1
0 0 1 1
1 1 2 7
2 0 2 1
"
    );
}

#[test]
fn poly_writer_uses_companion_nodes_and_segment_lfs() {
    let dir = TestDir::new("poly");
    let mut first = segment(0, 1, 4);
    first.lfs = 0.5;
    let mesh = Mesh {
        segments: vec![first, segment(1, 2, 5)],
        ..Mesh::default()
    };
    let filename = dir.join("mesh.poly");
    write_poly_file(&filename, &mesh, &Options::default());
    assert_eq!(
        read(&filename),
        "0 2 0 1
2 1
1 1 2 4 0.5
2 2 3 5 -1
0
"
    );
}

#[test]
fn pbc_writer_shifts_pair_rows_and_nodes_together() {
    let dir = TestDir::new("pbc");
    let mesh = Mesh {
        pbc_pairs: vec![PBCNodePair {
            node_a: 0,
            node_b: 2,
            type_: 1,
        }],
        ..Mesh::default()
    };
    let one = dir.join("one.pbc");
    write_pbc_file(&one, &mesh, &Options::default());
    assert_eq!(
        read(&one),
        "1
1 1 3 1
0
"
    );

    let zero = dir.join("zero.pbc");
    write_pbc_file(
        &zero,
        &mesh,
        &Options {
            zero_indexed: true,
            first_index: 0,
            ..Options::default()
        },
    );
    assert_eq!(
        read(&zero),
        "1
0 0 2 1
0
"
    );
}

#[test]
fn output_open_failure_is_nonfatal_and_writes_nothing() {
    let dir = TestDir::new("open-failure");
    let filename = dir.join("missing/mesh.node");
    assert!(!Path::new(&filename).exists());
    write_node_file(&filename, &[], 0, false, &Options::default());
    assert!(!Path::new(&filename).exists());
}
