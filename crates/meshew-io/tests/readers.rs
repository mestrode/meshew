// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_io::fem_reader::read_fem_file;
use meshew_io::mesh::{Mesh, Options};
use meshew_io::poly_reader::{read_node_file, read_poly_file};
use std::fs;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("meshew-a3-{}-{name}", std::process::id()))
}

#[test]
fn node_reader_loads_attributes_markers_and_optional_lfs() {
    let path = scratch("nodes.node");
    fs::write(
        &path,
        "3 2 1 1\n# indices need not be contiguous\n0 1.5 -2.0 7 42 0.25\n1 3.0 4.0 8 43\n2 -0.0 6.0 9 44 -1.0\n",
    )
    .expect("write node fixture");

    let mut points = Vec::new();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    read_node_file(
        path.to_str().expect("UTF-8 fixture path"),
        &mut points,
        &mut n_attribs,
        &mut n_markers,
    )
    .expect("read_node_file must succeed");

    assert_eq!(n_attribs, 1);
    assert_eq!(n_markers, 1);
    assert_eq!(points.len(), 3);
    assert_eq!(points[0].id, 0);
    assert_eq!(points[0].x.to_bits(), 1.5f64.to_bits());
    assert_eq!(points[0].y.to_bits(), (-2.0f64).to_bits());
    assert_eq!(points[0].attribs, vec![7.0]);
    assert_eq!(points[0].marker.as_raw(), 42);
    assert_eq!(points[0].lfs.to_bits(), 0.25f64.to_bits());
    assert_eq!(points[1].lfs.to_bits(), (-1.0f64).to_bits());
    assert_eq!(points[2].x.to_bits(), (-0.0f64).to_bits());
    assert_eq!(points[2].lfs.to_bits(), (-1.0f64).to_bits());

    let _ = fs::remove_file(path);
}

#[test]
fn node_reader_reports_a_missing_file() {
    let path = scratch("missing.node");
    let _ = fs::remove_file(&path);
    let mut points = Vec::new();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    assert!(
        read_node_file(
            path.to_str().expect("UTF-8 fixture path"),
            &mut points,
            &mut n_attribs,
            &mut n_markers,
        )
        .is_err()
    );
}

#[test]
fn poly_reader_loads_a_companion_node_file() {
    let poly = scratch("companion.poly");
    let node = scratch("companion.node");
    fs::write(&node, "2 2 1 1\n0 0.0 0.0 5 10 0.1\n1 1.0 0.0 6 11 0.2\n")
        .expect("write companion nodes");
    fs::write(&poly, "0 2 0 0\n1 1\n0 0 1 7 0.3\n0\n0\n").expect("write poly fixture");

    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    read_poly_file(
        poly.to_str().expect("UTF-8 fixture path"),
        &mut mesh,
        &mut n_attribs,
    )
    .expect("read_poly_file must succeed");
    assert_eq!(n_attribs, 1);
    assert_eq!(mesh.vertices.len(), 2);
    assert_eq!(mesh.vertices[0].attribs, vec![5.0]);
    assert_eq!(mesh.vertices[1].attribs, vec![6.0]);
    assert_eq!(mesh.vertices[0].lfs.to_bits(), 0.1f64.to_bits());
    assert_eq!(mesh.segments.len(), 1);
    assert_eq!((mesh.segments[0].v0, mesh.segments[0].v1), (0, 1));
    assert_eq!(mesh.segments[0].marker.as_raw(), 7);
    assert_eq!(mesh.segments[0].lfs.to_bits(), 0.3f64.to_bits());

    let _ = fs::remove_file(poly);
    let _ = fs::remove_file(node);
}

#[test]
fn poly_reader_detects_one_based_indices_and_clamps_arcs() {
    let path = scratch("arc-clamp.poly");
    fs::write(
        &path,
        "4 2 0 0\n1 0 0\n2 1 0\n3 1 1\n4 0 1\n0 0\n0\n0\n1 1\n0 1 2 -270 100 7 0.4\n0\n",
    )
    .expect("write arc fixture");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    read_poly_file(
        path.to_str().expect("UTF-8 fixture path"),
        &mut mesh,
        &mut n_attribs,
    )
    .expect("read_poly_file must succeed");

    assert_eq!(mesh.segments.len(), 18);
    assert_eq!(mesh.vertices.len(), 21);
    assert_eq!((mesh.segments[0].v0, mesh.segments[0].v1), (0, 4));
    assert_eq!((mesh.segments[17].v0, mesh.segments[17].v1), (20, 1));
    assert!(
        mesh.segments
            .iter()
            .all(|segment| segment.marker.as_raw() == 7)
    );
    assert!(
        mesh.segments
            .iter()
            .all(|segment| segment.lfs.to_bits() == 0.4f64.to_bits())
    );
    assert_eq!(mesh.vertices[4].marker.as_raw(), 7);
    assert_eq!(mesh.vertices[4].lfs.to_bits(), 0.4f64.to_bits());

    let _ = fs::remove_file(path);
}

#[test]
fn poly_reader_refuses_unequal_same_marker_arc_pairs() {
    let path = scratch("pbc-unequal.poly");
    fs::write(
        &path,
        "4 2 0 0\n0 0 0\n1 1 0\n2 0 1\n3 1 1\n0 0\n0\n0\n2 1\n0 0 1 10 10 5\n1 2 3 20 10 5\n1\n0 5 5 0\n",
    )
    .expect("write PBC fixture");
    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    assert!(
        read_poly_file(
            path.to_str().expect("UTF-8 fixture path"),
            &mut mesh,
            &mut n_attribs,
        )
        .is_err()
    );

    let _ = fs::remove_file(path);
}

fn read_fem(path: &Path) -> (bool, Mesh, Options) {
    let mut mesh = Mesh::default();
    let mut options = Options::default();
    let Mesh {
        vertices,
        segments,
        holes,
        regions,
        age_defs,
        ..
    } = &mut mesh;
    let ok = read_fem_file(
        path.to_str().expect("UTF-8 fixture path"),
        vertices,
        segments,
        holes,
        regions,
        &mut options,
        age_defs,
    )
    .is_ok();
    (ok, mesh, options)
}

#[test]
fn fem_reader_packs_conductor_markers_and_forces_femm_options() {
    let path = scratch("markers.fee");
    fs::write(
        &path,
        "[MinAngle] = 40\n[NumPoints] = 3\n0 0 1 0 2 0.5\n1 0 0 0 1 0\n0 1 2 0 0\n[NumSegments] = 1\n0 1 0.25 1 0 0 2\n[NumArcSegments] = 0\n[NumHoles] = 1\n0.2 0.2\n[NumBlockLabels] = 1\n0.5 0.5 0 0.5 0 0 0 1 0\n",
    )
    .expect("write FEMM fixture");
    let (ok, mesh, options) = read_fem(&path);
    assert!(ok);
    assert_eq!(mesh.vertices[0].marker.as_raw(), (2 << 16) | 2);
    assert_eq!(mesh.vertices[1].marker.as_raw(), 1 << 16);
    assert_eq!(mesh.vertices[2].marker.as_raw(), 3);
    assert_eq!(mesh.segments[0].marker.as_raw(), -((2 << 16) | 2));
    assert_eq!(mesh.vertices[0].lfs.to_bits(), 0.25f64.to_bits());
    assert_eq!(mesh.vertices[1].lfs.to_bits(), 0.25f64.to_bits());
    assert_eq!(mesh.holes.len(), 1);
    assert_eq!(mesh.regions.len(), 1);
    assert_eq!(mesh.regions[0].attrib.to_bits(), 1.0f64.to_bits());
    assert_eq!(
        mesh.regions[0].max_area.to_bits(),
        (std::f64::consts::PI * 0.5 * 0.5 / 4.0f64).to_bits()
    );
    assert!(options.pslg && options.clean_pslg && options.reorder && options.quality);
    assert!(options.edges && options.regions && options.area_limit && options.zero_indexed);
    assert!(
        options.suppress_iter && options.jettison && options.no_poly_out && options.no_lfs_output
    );
    assert_eq!(options.min_angle.to_bits(), 33.8f64.to_bits());
    assert_eq!(options.first_index, 0);

    let _ = fs::remove_file(path);
}

#[test]
fn fem_reader_uses_the_first_periodic_arc_chord_count() {
    let path = scratch("first-arc.fem");
    fs::write(
        &path,
        "[BdryProps] = 1\n<BdryName> = \"pair\"\n<BdryType> = 4\n<EndBdry>\n[NumPoints] = 4\n0 0 0 0\n1 0 0 0\n0 1 0 0\n1 1 0 0\n[NumSegments] = 0\n[NumArcSegments] = 2\n0 1 1.0000000000000004 0.5 1 0 0\n2 3 0.9999999999999987 0.5 1 0 0\n",
    )
    .expect("write periodic arc fixture");
    let (ok, mesh, _) = read_fem(&path);
    assert!(ok);
    assert_eq!(mesh.segments.len(), 6);
    assert_eq!(mesh.vertices.len(), 8);
    assert!(
        mesh.segments[..3]
            .iter()
            .all(|segment| segment.pbc_side == 0)
    );
    assert!(
        mesh.segments[3..]
            .iter()
            .all(|segment| segment.pbc_side == 1)
    );
    assert!(mesh.segments.iter().all(|segment| segment.pbc_type == 0));

    let _ = fs::remove_file(path);
}

#[test]
fn fem_reader_rounds_age_max_side_and_builds_rings() {
    let path = scratch("age-roundtrip.fem");
    fs::write(
        &path,
        "[BdryProps] = 1\n<BdryName> = \"gap\"\n<BdryType> = 6\n<InnerAngle> = 0\n<OuterAngle> = 0\n<EndBdry>\n[NumPoints] = 4\n1 0 0 0\n0 1 0 0\n2 0 0 0\n0 2 0 0\n[NumSegments] = 0\n[NumArcSegments] = 2\n0 1 90 7 1 0 0\n2 3 90 7 1 0 0\n",
    )
    .expect("write AGE fixture");
    let (ok, mesh, _) = read_fem(&path);
    assert!(ok);
    assert_eq!(mesh.segments.len(), 28);
    assert_eq!(mesh.vertices.len(), 30);
    assert!(mesh.segments.iter().all(|segment| segment.no_split));
    assert_eq!(mesh.age_defs.len(), 1);
    let age = &mesh.age_defs[0];
    assert_eq!(age.name, "gap");
    assert_eq!(age.format, 0);
    assert_eq!(age.total_arc_length.to_bits(), 90.0f64.to_bits());
    assert_eq!(age.n, 14);
    assert_eq!(age.inner_nodes.len(), 14);
    assert_eq!(age.outer_nodes.len(), 14);

    let _ = fs::remove_file(path);
}

#[test]
fn fem_reader_refuses_an_unpairable_periodic_segment() {
    let path = scratch("pbc-refusal.fem");
    fs::write(
        &path,
        "[BdryProps] = 1\n<BdryName> = \"pair\"\n<BdryType> = 4\n<EndBdry>\n[NumPoints] = 2\n0 0 0 0\n1 0 0 0\n[NumSegments] = 1\n0 1 0 1 0 0\n[NumArcSegments] = 0\n",
    )
    .expect("write PBC refusal fixture");
    let (ok, _, _) = read_fem(&path);
    assert!(!ok);

    let _ = fs::remove_file(path);
}
