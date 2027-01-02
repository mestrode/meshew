// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Unit fixtures for the meshew-native .ele result-file reader
//! (issue #82, ADR 0022).

use meshew_io::console::NullSink;
use meshew_io::ele_reader::read_ele_file;
use meshew_io::mesh::{Mesh, TangleError};
use meshew_io::poly_reader::read_node_file;

fn fixture_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("meshew-io-ele-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create fixture dir");
    dir
}

fn mesh_from_node(dir: &std::path::Path, node_body: &str) -> Mesh {
    let node = dir.join("mesh.node");
    std::fs::write(&node, node_body).expect("write node fixture");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    read_node_file(
        node.to_str().unwrap(),
        &mut mesh,
        &mut n_attribs,
        &mut n_markers,
        &mut NullSink,
    )
    .expect("read node fixture");
    mesh
}

#[test]
fn one_based_ele_indices_map_to_vertex_positions() {
    let dir = fixture_dir("one-based");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n");
    let ele = dir.join("mesh.ele");
    std::fs::write(&ele, "1 3 0\n1 1 2 3\n").expect("write ele fixture");
    read_ele_file(ele.to_str().unwrap(), &mut mesh).expect("read ele");
    assert_eq!(mesh.triangles.len(), 1);
    assert_eq!(mesh.triangles[0].v, [0, 1, 2]);
}

#[test]
fn zero_based_ele_indices_map_to_vertex_positions() {
    let dir = fixture_dir("zero-based");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n0 0 0\n1 1 0\n2 0 1\n");
    let ele = dir.join("mesh.ele");
    std::fs::write(&ele, "1 3 0\n0 0 1 2\n").expect("write ele fixture");
    read_ele_file(ele.to_str().unwrap(), &mut mesh).expect("read ele");
    assert_eq!(mesh.triangles.len(), 1);
    assert_eq!(mesh.triangles[0].v, [0, 1, 2]);
}

#[test]
fn ele_attribute_lands_in_region_attrib() {
    let dir = fixture_dir("attrib");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n");
    let ele = dir.join("mesh.ele");
    std::fs::write(&ele, "1 3 1\n1 1 2 3 0.25\n").expect("write ele fixture");
    read_ele_file(ele.to_str().unwrap(), &mut mesh).expect("read ele");
    assert_eq!(mesh.triangles[0].region_attrib, 0.25);
}

#[test]
fn missing_ele_file_is_a_nofile_error() {
    let dir = fixture_dir("missing");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n");
    let missing = dir.join("mesh.ele");
    let error =
        read_ele_file(missing.to_str().unwrap(), &mut mesh).expect_err("missing file must fail");
    assert!(matches!(error, TangleError::NoFile(reason) if reason.contains("Cannot open")));
}

#[test]
fn out_of_range_ele_index_is_a_parse_error() {
    let dir = fixture_dir("range");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n");
    let ele = dir.join("mesh.ele");
    std::fs::write(&ele, "1 3 0\n1 1 2 4\n").expect("write ele fixture");
    let error = read_ele_file(ele.to_str().unwrap(), &mut mesh).expect_err("bad index must fail");
    assert!(matches!(error, TangleError::Parse(reason) if reason.contains("4")));
}

#[test]
fn wrong_nodes_per_triangle_is_a_parse_error() {
    let dir = fixture_dir("npertri");
    let mut mesh = mesh_from_node(&dir, "3 2 0 0\n1 0 0\n2 1 0\n3 0 1\n");
    let ele = dir.join("mesh.ele");
    std::fs::write(&ele, "1 2 0\n1 1 2\n").expect("write ele fixture");
    assert!(read_ele_file(ele.to_str().unwrap(), &mut mesh).is_err());
}
