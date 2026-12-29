// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew::{
    AGEDef, Hole, Mesh, OpenMode, Options, PBCDef, PBCNodePair, Point, Region, Segment, Triangle,
    file_exists, open_with_retry, read_fem_file, read_node_file, read_poly_file,
};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[allow(dead_code)] // Each integration test compiles this shared module separately.
#[derive(Clone, Copy)]
pub enum ReaderKind {
    Node,
    Poly,
    Fem,
}

impl ReaderKind {
    #[allow(dead_code)] // Each integration test compiles this shared module separately.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Poly => "poly",
            Self::Fem => "fem",
        }
    }
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
pub struct ReaderDump {
    pub status: i32,
    pub text: String,
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn push_hex(out: &mut String, value: f64) {
    write!(out, " {:016x}", value.to_bits()).expect("write float bits");
}

fn push_name(out: &mut String, value: &str) {
    for byte in value.as_bytes() {
        write!(out, "{byte:02x}").expect("write name bytes");
    }
}

fn dump_options(out: &mut String, options: &Options) {
    let booleans = [
        ("pslg", options.pslg),
        ("no_poly_out", options.no_poly_out),
        ("dump_poly", options.dump_poly),
        ("jettison", options.jettison),
        ("quality", options.quality),
        ("edges", options.edges),
        ("regions", options.regions),
        ("area_limit", options.area_limit),
        ("zero_indexed", options.zero_indexed),
        ("quiet", options.quiet),
        ("suppress_iter", options.suppress_iter),
        ("no_holes", options.no_holes),
        ("no_steiner", options.no_steiner),
        ("neighbors", options.neighbors),
        ("stamp", options.stamp),
        ("clean_pslg", options.clean_pslg),
        ("no_lfs_output", options.no_lfs_output),
        ("reorder", options.reorder),
    ];
    for (name, value) in booleans {
        writeln!(out, "option {name} {}", i32::from(value)).expect("write option");
    }
    for (name, value) in [
        ("min_angle", options.min_angle),
        ("max_area", options.max_area),
        ("clean_tol", options.clean_tol),
    ] {
        write!(out, "option {name}").expect("write option");
        push_hex(out, value);
        out.push('\n');
    }
    writeln!(out, "option first_index {}", options.first_index).expect("write option");
}

fn dump_point(out: &mut String, index: usize, point: &Point) {
    write!(out, "point {index} {} {}", point.id, point.marker.as_raw()).expect("write point");
    push_hex(out, point.x);
    push_hex(out, point.y);
    push_hex(out, point.lfs);
    write!(out, " {}", point.attribs.len()).expect("write attribute count");
    for value in &point.attribs {
        push_hex(out, *value);
    }
    out.push('\n');
}

fn dump_segment(out: &mut String, index: usize, segment: &Segment) {
    write!(
        out,
        "segment {index} {} {} {}",
        segment.v0,
        segment.v1,
        segment.marker.as_raw()
    )
    .expect("write segment");
    push_hex(out, segment.lfs);
    writeln!(
        out,
        " {} {} {} {}",
        segment.pbc_type,
        i32::from(segment.no_split),
        segment.pbc_side,
        segment.pbc_partner
    )
    .expect("write segment");
}

fn dump_hole(out: &mut String, index: usize, hole: &Hole) {
    write!(out, "hole {index}").expect("write hole");
    push_hex(out, hole.x);
    push_hex(out, hole.y);
    out.push('\n');
}

fn dump_region(out: &mut String, index: usize, region: &Region) {
    write!(out, "region {index}").expect("write region");
    push_hex(out, region.x);
    push_hex(out, region.y);
    push_hex(out, region.attrib);
    push_hex(out, region.max_area);
    out.push('\n');
}

fn dump_triangle(out: &mut String, index: usize, triangle: &Triangle) {
    write!(
        out,
        "triangle {index} {} {} {} {} {} {}",
        triangle.v[0],
        triangle.v[1],
        triangle.v[2],
        triangle.neighbors[0],
        triangle.neighbors[1],
        triangle.neighbors[2]
    )
    .expect("write triangle");
    push_hex(out, triangle.region_attrib);
    push_hex(out, triangle.region_max_area);
    writeln!(out, " {} {}", triangle.marker, triangle.generation).expect("write triangle");
}

fn dump_pbc_pair(out: &mut String, index: usize, pair: &PBCNodePair) {
    writeln!(
        out,
        "pbc_pair {index} {} {} {}",
        pair.node_a, pair.node_b, pair.type_
    )
    .expect("write PBC pair");
}

fn dump_pbc_def(out: &mut String, index: usize, def: &PBCDef) {
    writeln!(
        out,
        "pbc_def {index} {} {} {}",
        def.marker_a.as_raw(),
        def.marker_b.as_raw(),
        def.type_
    )
    .expect("write PBC definition");
}

fn dump_age(out: &mut String, index: usize, age: &AGEDef) {
    write!(out, "age {index} ").expect("write AGE");
    push_name(out, &age.name);
    write!(out, " {}", age.format).expect("write AGE");
    for value in [
        age.inner_angle,
        age.outer_angle,
        age.ri,
        age.ro,
        age.total_arc_length,
        age.cx,
        age.cy,
    ] {
        push_hex(out, value);
    }
    writeln!(
        out,
        " {} {} {}",
        age.n,
        age.inner_nodes.len(),
        age.outer_nodes.len()
    )
    .expect("write AGE");
    for (node_index, node) in age.inner_nodes.iter().enumerate() {
        writeln!(out, "age_inner {index} {node_index} {node}").expect("write AGE inner ring");
    }
    for (node_index, node) in age.outer_nodes.iter().enumerate() {
        writeln!(out, "age_outer {index} {node_index} {node}").expect("write AGE outer ring");
    }
}

pub fn dump_mesh(out: &mut String, mesh: &Mesh, options: &Options, n_attribs: i32, n_markers: i32) {
    writeln!(out, "nAttribs {n_attribs}").expect("write attribute count");
    writeln!(out, "nMarkers {n_markers}").expect("write marker count");
    dump_options(out, options);

    writeln!(out, "points {}", mesh.vertices.len()).expect("write point count");
    for (index, point) in mesh.vertices.iter().enumerate() {
        dump_point(out, index, point);
    }
    writeln!(out, "segments {}", mesh.segments.len()).expect("write segment count");
    for (index, segment) in mesh.segments.iter().enumerate() {
        dump_segment(out, index, segment);
    }
    writeln!(out, "holes {}", mesh.holes.len()).expect("write hole count");
    for (index, hole) in mesh.holes.iter().enumerate() {
        dump_hole(out, index, hole);
    }
    writeln!(out, "regions {}", mesh.regions.len()).expect("write region count");
    for (index, region) in mesh.regions.iter().enumerate() {
        dump_region(out, index, region);
    }
    writeln!(out, "triangles {}", mesh.triangles.len()).expect("write triangle count");
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        dump_triangle(out, index, triangle);
    }
    writeln!(out, "edges {}", mesh.edges.len()).expect("write edge count");
    for (index, edge) in mesh.edges.iter().enumerate() {
        writeln!(out, "edge {index} {} {}", edge.0, edge.1).expect("write edge");
    }
    writeln!(out, "edge_boundary {}", mesh.edge_boundary.len()).expect("write boundary count");
    for (index, boundary) in mesh.edge_boundary.iter().enumerate() {
        writeln!(out, "edge_boundary {index} {boundary}").expect("write boundary");
    }
    writeln!(out, "pbc_pairs {}", mesh.pbc_pairs.len()).expect("write PBC pair count");
    for (index, pair) in mesh.pbc_pairs.iter().enumerate() {
        dump_pbc_pair(out, index, pair);
    }
    writeln!(out, "pbc_twin {}", mesh.pbc_twin.len()).expect("write twin count");
    for (node, twin) in &mesh.pbc_twin {
        writeln!(out, "pbc_twin {node} {twin}").expect("write twin");
    }
    writeln!(out, "pbc_node_type {}", mesh.pbc_node_type.len()).expect("write node type count");
    for (node, type_) in &mesh.pbc_node_type {
        writeln!(out, "pbc_node_type {node} {type_}").expect("write node type");
    }
    writeln!(out, "pbc_defs {}", mesh.pbc_defs.len()).expect("write PBC definition count");
    for (index, def) in mesh.pbc_defs.iter().enumerate() {
        dump_pbc_def(out, index, def);
    }
    writeln!(out, "age_defs {}", mesh.age_defs.len()).expect("write AGE count");
    for (index, age) in mesh.age_defs.iter().enumerate() {
        dump_age(out, index, age);
    }
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
fn finished(
    status: i32,
    mesh: Mesh,
    options: Options,
    n_attribs: i32,
    n_markers: i32,
) -> ReaderDump {
    let mut text = format!("status {status}\n");
    if status == 0 {
        dump_mesh(&mut text, &mesh, &options, n_attribs, n_markers);
    }
    ReaderDump { status, text }
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
pub fn read_reader(kind: ReaderKind, path: &Path) -> ReaderDump {
    let filename = path.to_str().expect("UTF-8 fixture path");
    if !file_exists(filename) || open_with_retry(filename, OpenMode::Input, true).is_none() {
        return finished(2, Mesh::default(), Options::default(), 0, 0);
    }

    let mut mesh = Mesh::default();
    let mut options = Options::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    let ok = match kind {
        ReaderKind::Node => {
            read_node_file(filename, &mut mesh.vertices, &mut n_attribs, &mut n_markers).is_ok()
        }
        ReaderKind::Poly => {
            options.pslg = true;
            read_poly_file(filename, &mut mesh, &mut n_attribs).is_ok()
        }
        ReaderKind::Fem => {
            let Mesh {
                vertices,
                segments,
                holes,
                regions,
                age_defs,
                ..
            } = &mut mesh;
            read_fem_file(
                filename,
                vertices,
                segments,
                holes,
                regions,
                &mut options,
                age_defs,
            )
            .is_ok()
        }
    };
    finished(if ok { 0 } else { 3 }, mesh, options, n_attribs, n_markers)
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
pub struct MeshInput {
    pub status: i32,
    pub mesh: Mesh,
    pub options: Options,
    pub n_attribs: i32,
    pub n_markers: i32,
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
pub fn read_mesh(kind: ReaderKind, path: &Path) -> MeshInput {
    let filename = path.to_str().expect("UTF-8 fixture path");
    if !file_exists(filename) || open_with_retry(filename, OpenMode::Input, true).is_none() {
        return MeshInput {
            status: 2,
            mesh: Mesh::default(),
            options: Options::default(),
            n_attribs: 0,
            n_markers: 0,
        };
    }
    let mut mesh = Mesh::default();
    let mut options = Options::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    let ok = match kind {
        ReaderKind::Node => {
            read_node_file(filename, &mut mesh.vertices, &mut n_attribs, &mut n_markers).is_ok()
        }
        ReaderKind::Poly => {
            options.pslg = true;
            read_poly_file(filename, &mut mesh, &mut n_attribs).is_ok()
        }
        ReaderKind::Fem => {
            let Mesh {
                vertices,
                segments,
                holes,
                regions,
                age_defs,
                ..
            } = &mut mesh;
            read_fem_file(
                filename,
                vertices,
                segments,
                holes,
                regions,
                &mut options,
                age_defs,
            )
            .is_ok()
        }
    };
    MeshInput {
        status: if ok { 0 } else { 3 },
        mesh,
        options,
        n_attribs,
        n_markers,
    }
}

#[allow(dead_code)] // Each integration test compiles this shared module separately.
pub fn assert_same(case: &str, expected: &ReaderDump, actual: &ReaderDump) {
    assert_eq!(expected.status, actual.status, "{case}: reader status");
    if expected.text == actual.text {
        return;
    }
    let offset = expected
        .text
        .as_bytes()
        .iter()
        .zip(actual.text.as_bytes())
        .position(|(left, right)| left != right)
        .unwrap_or(expected.text.len().min(actual.text.len()));
    let line = expected.text[..offset]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    let column = expected.text[..offset]
        .rsplit_once('\n')
        .map_or(offset + 1, |(_, tail)| tail.len() + 1);
    panic!(
        "{case}: dump differs at byte {offset}, line {line}, column {column}; expected {} bytes, actual {} bytes\nexpected: {}\nactual: {}",
        expected.text.len(),
        actual.text.len(),
        String::from_utf8_lossy(&expected.text.as_bytes()[offset.min(expected.text.len())..]),
        String::from_utf8_lossy(&actual.text.as_bytes()[offset.min(actual.text.len())..]),
    );
}
