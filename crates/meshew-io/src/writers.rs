// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Output writers transliterated from `tangle.cpp`.
#![allow(clippy::needless_range_loop)]
#![allow(clippy::assign_op_pattern)]

use std::collections::{BTreeSet, HashMap};
use std::io::{self, Write};

use crate::fem_reader::age_ring_problem;
use crate::file_io::{OpenMode, open_with_retry};
use crate::geometry::edge_key;
use crate::mesh::{Marker, Mesh, Options, Point, cpp_int_cast};
use crate::number_format::{append_defaultfloat, append_g17, append_int, flush_if_big};

pub fn write_node_file(
    filename: &str,
    pts: &[Point],
    n_attribs: i32,
    has_markers: bool,
    opts: &Options,
) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut has_lfs = false;
    if !opts.no_lfs_output {
        for point in pts {
            if point.lfs > 0.0 {
                has_lfs = true;
                break;
            }
        }
    }
    let mut out = String::with_capacity(1 << 20);
    append_int(&mut out, pts.len() as i64);
    out.push_str(" 2 ");
    append_int(&mut out, i64::from(n_attribs));
    out.push(' ');
    append_int(&mut out, if has_markers { 1 } else { 0 });
    out.push('\n');
    for i in 0..pts.len() {
        append_int(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        append_g17(&mut out, pts[i].x);
        out.push(' ');
        append_g17(&mut out, pts[i].y);
        for attribute in &pts[i].attribs {
            out.push(' ');
            append_g17(&mut out, *attribute);
        }
        if has_markers {
            out.push(' ');
            append_int(&mut out, i64::from(pts[i].marker.as_raw()));
        }
        if has_lfs {
            out.push(' ');
            append_g17(&mut out, pts[i].lfs);
        }
        out.push('\n');
        let _ = flush_if_big(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn write_ele_file(filename: &str, mesh: &Mesh, has_attrib: bool, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut out = String::with_capacity(1 << 20);
    append_int(&mut out, mesh.triangles.len() as i64);
    out.push_str(" 3 ");
    append_int(&mut out, if has_attrib { 1 } else { 0 });
    out.push('\n');
    for i in 0..mesh.triangles.len() {
        let triangle = &mesh.triangles[i];
        append_int(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        for vertex in triangle.v {
            out.push(' ');
            append_int(
                &mut out,
                if opts.zero_indexed {
                    i64::from(vertex)
                } else {
                    i64::from(vertex) + 1
                },
            );
        }
        if has_attrib {
            out.push(' ');
            append_g17(&mut out, triangle.region_attrib);
        }
        out.push('\n');
        let _ = flush_if_big(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn write_edge_file(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut seg_marker = HashMap::with_capacity(mesh.segments.len() * 2 + 8);
    for segment in &mesh.segments {
        seg_marker.insert(edge_key(segment.v0, segment.v1), segment.marker);
    }
    let mut edge_count = HashMap::new();
    let have_flags = mesh.edge_boundary.len() == mesh.edges.len();
    if !have_flags {
        edge_count.reserve(mesh.triangles.len() * 2);
        for triangle in &mesh.triangles {
            if triangle.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                *edge_count
                    .entry(edge_key(triangle.v[j], triangle.v[(j + 1) % 3]))
                    .or_insert(0) += 1;
            }
        }
    }
    let mut out = String::with_capacity(1 << 20);
    append_int(&mut out, mesh.edges.len() as i64);
    out.push_str(" 1\n");
    for i in 0..mesh.edges.len() {
        let (a, b) = mesh.edges[i];
        let key = edge_key(a, b);
        let mut marker = Marker::ZERO;
        let is_boundary = if have_flags {
            mesh.edge_boundary[i] != 0
        } else {
            edge_count.get(&key).copied().unwrap_or(0) == 1
        };
        if let Some(segment_marker) = seg_marker.get(&key) {
            marker = *segment_marker;
            if marker == Marker::ZERO && is_boundary {
                marker = Marker::from_raw(1);
            }
        } else if is_boundary {
            marker = Marker::from_raw(1);
        }
        append_int(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        append_int(
            &mut out,
            if opts.zero_indexed {
                i64::from(a)
            } else {
                i64::from(a) + 1
            },
        );
        out.push(' ');
        append_int(
            &mut out,
            if opts.zero_indexed {
                i64::from(b)
            } else {
                i64::from(b) + 1
            },
        );
        out.push(' ');
        append_int(&mut out, i64::from(marker.as_raw()));
        out.push('\n');
        let _ = flush_if_big(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn write_neigh_file(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut out = String::with_capacity(1 << 20);
    append_int(&mut out, mesh.triangles.len() as i64);
    out.push_str(" 3\n");
    let nb = |n: i32| {
        if n < 0 {
            -1
        } else if opts.zero_indexed {
            n
        } else {
            n + 1
        }
    };
    for i in 0..mesh.triangles.len() {
        let triangle = &mesh.triangles[i];
        append_int(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        for neighbor in triangle.neighbors {
            out.push(' ');
            append_int(&mut out, i64::from(nb(neighbor)));
        }
        out.push('\n');
        let _ = flush_if_big(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn write_poly_file(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut has_seg_lfs = false;
    for segment in &mesh.segments {
        if segment.lfs > 0.0 {
            has_seg_lfs = true;
            break;
        }
    }
    let mut out = String::with_capacity(1 << 20);
    out.push_str("0 2 0 1\n");
    append_int(&mut out, mesh.segments.len() as i64);
    out.push_str(" 1\n");
    for i in 0..mesh.segments.len() {
        let segment = &mesh.segments[i];
        append_int(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        append_int(
            &mut out,
            if opts.zero_indexed {
                i64::from(segment.v0)
            } else {
                i64::from(segment.v0) + 1
            },
        );
        out.push(' ');
        append_int(
            &mut out,
            if opts.zero_indexed {
                i64::from(segment.v1)
            } else {
                i64::from(segment.v1) + 1
            },
        );
        out.push(' ');
        append_int(&mut out, i64::from(segment.marker.as_raw()));
        if has_seg_lfs {
            out.push(' ');
            append_g17(&mut out, segment.lfs);
        }
        out.push('\n');
        let _ = flush_if_big(&mut f, &mut out);
    }
    out.push_str("0\n");
    let _ = f.write_all(out.as_bytes());
}

pub fn write_pbc_file(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let off = if opts.zero_indexed { 0 } else { 1 };
    let mut out = String::new();
    append_int(&mut out, mesh.pbc_pairs.len() as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.pbc_pairs.len() {
        let pair = &mesh.pbc_pairs[i];
        append_int(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        append_int(&mut out, i64::from(pair.node_a + off));
        out.push(' ');
        append_int(&mut out, i64::from(pair.node_b + off));
        out.push(' ');
        append_int(&mut out, i64::from(pair.type_));
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }

    let mut n_age_out = 0_usize;
    for age in &mesh.age_defs {
        if age.n >= 1 && age_ring_problem(age).is_empty() {
            n_age_out += 1;
        }
    }
    append_int(&mut out, n_age_out as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for age in &mesh.age_defs {
        let n = age.n;
        if n < 1 || !age_ring_problem(age).is_empty() {
            continue;
        }
        let dtta = age.total_arc_length / f64::from(n);
        let n0 = cpp_int_cast((360.0 / dtta).round());
        let n1 = cpp_int_cast((360.0 / age.total_arc_length).round());

        #[derive(Clone, Copy, Default)]
        struct RingPt {
            node: i32,
            w: f64,
            sign: f64,
        }

        let mut inner_ring = vec![RingPt::default(); n0 as usize];
        let mut outer_ring = vec![RingPt::default(); n0 as usize];
        let mut kk = 0_usize;
        for j in 0..n1 {
            let mut d_l = 1.0;
            if age.format == 1 && j % 2 != 0 {
                d_l = -1.0;
            }
            let i_rot_deg = f64::from(j) * age.total_arc_length + age.inner_angle;
            let o_rot_deg = f64::from(j) * age.total_arc_length + age.outer_angle;
            let i_rot_rad = i_rot_deg * std::f64::consts::PI / 180.0;
            let o_rot_rad = o_rot_deg * std::f64::consts::PI / 180.0;
            let cos_i = i_rot_rad.cos();
            let sin_i = i_rot_rad.sin();
            let cos_o = o_rot_rad.cos();
            let sin_o = o_rot_rad.sin();
            for i in 0..n {
                let inner_node = age.inner_nodes[i as usize];
                let mut dx = mesh.vertices[inner_node as usize].x - age.cx;
                let mut dy = mesh.vertices[inner_node as usize].y - age.cy;
                let mut rx = cos_i * dx - sin_i * dy;
                let mut ry = sin_i * dx + cos_i * dy;
                let mut ang = ry.atan2(rx) * 180.0 / std::f64::consts::PI;
                if ang < 0.0 {
                    ang += 360.0;
                }
                inner_ring[kk].node = inner_node;
                inner_ring[kk].w = ang / dtta;
                inner_ring[kk].sign = d_l;

                let outer_node = age.outer_nodes[i as usize];
                dx = mesh.vertices[outer_node as usize].x - age.cx;
                dy = mesh.vertices[outer_node as usize].y - age.cy;
                rx = cos_o * dx - sin_o * dy;
                ry = sin_o * dx + cos_o * dy;
                ang = ry.atan2(rx) * 180.0 / std::f64::consts::PI;
                if ang < 0.0 {
                    ang += 360.0;
                }
                outer_ring[kk].node = outer_node;
                outer_ring[kk].w = ang / dtta;
                outer_ring[kk].sign = d_l;
                kk += 1;
            }
        }

        for _ii in 0..n0 {
            let mut done = true;
            for jj in 0..n0 - 1 {
                if inner_ring[jj as usize].w > inner_ring[(jj + 1) as usize].w {
                    inner_ring.swap(jj as usize, (jj + 1) as usize);
                    done = false;
                }
            }
            if done {
                break;
            }
        }
        for _ii in 0..n0 {
            let mut done = true;
            for jj in 0..n0 - 1 {
                if outer_ring[jj as usize].w > outer_ring[(jj + 1) as usize].w {
                    outer_ring.swap(jj as usize, (jj + 1) as usize);
                    done = false;
                }
            }
            if done {
                break;
            }
        }

        out.push('"');
        out.push_str(&age.name);
        out.push_str("\"\n");
        let _ = f.write_all(out.as_bytes());
        out.clear();
        append_int(&mut out, i64::from(age.format));
        out.push(' ');
        append_defaultfloat(&mut out, age.inner_angle, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.outer_angle, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.ri, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.ro, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.total_arc_length, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.cx, 17);
        out.push(' ');
        append_defaultfloat(&mut out, age.cy, 17);
        out.push(' ');
        append_int(&mut out, i64::from(n));
        out.push(' ');
        append_defaultfloat(&mut out, inner_ring[0].w, 17);
        out.push(' ');
        append_defaultfloat(&mut out, outer_ring[0].w, 17);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();

        for i in 0..=n {
            let mut p1 = i;
            if p1 >= n0 {
                p1 = 0;
            }
            let mut p0 = p1 - 1;
            if p0 < 0 {
                p0 = n0 + p0;
            }
            let inner0 = inner_ring[p0 as usize];
            let inner1 = inner_ring[p1 as usize];
            let outer0 = outer_ring[p0 as usize];
            let outer1 = outer_ring[p1 as usize];
            append_int(&mut out, i64::from(inner0.node + off));
            out.push(' ');
            append_defaultfloat(&mut out, inner0.sign, 17);
            out.push(' ');
            append_int(&mut out, i64::from(inner1.node + off));
            out.push(' ');
            append_defaultfloat(&mut out, inner1.sign, 17);
            out.push(' ');
            append_int(&mut out, i64::from(outer0.node + off));
            out.push(' ');
            append_defaultfloat(&mut out, outer0.sign, 17);
            out.push(' ');
            append_int(&mut out, i64::from(outer1.node + off));
            out.push(' ');
            append_defaultfloat(&mut out, outer1.sign, 17);
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
    }
}

/// The -g switch's standalone PSLG .poly written from a FEMM input before
/// meshing (vendor anchor: the dump_poly block in main,
/// vendor/tangle/tangle.cpp).
pub fn write_pslg_dump_file(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let off = if opts.zero_indexed { 0 } else { 1 };
    let mut out = String::new();
    append_int(&mut out, mesh.vertices.len() as i64);
    out.push_str(" 2 0 1\n");
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.vertices.len() {
        let point = &mesh.vertices[i];
        append_int(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        append_defaultfloat(&mut out, point.x, 17);
        out.push(' ');
        append_defaultfloat(&mut out, point.y, 17);
        out.push(' ');
        append_int(&mut out, i64::from(point.marker.as_raw()));
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }
    append_int(&mut out, mesh.segments.len() as i64);
    out.push_str(" 1\n");
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.segments.len() {
        let segment = &mesh.segments[i];
        append_int(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        append_int(&mut out, i64::from(segment.v0 + off));
        out.push(' ');
        append_int(&mut out, i64::from(segment.v1 + off));
        out.push(' ');
        append_int(&mut out, i64::from(segment.marker.as_raw()));
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }
    append_int(&mut out, mesh.holes.len() as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.holes.len() {
        let hole = &mesh.holes[i];
        append_int(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        append_defaultfloat(&mut out, hole.x, 17);
        out.push(' ');
        append_defaultfloat(&mut out, hole.y, 17);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }
    append_int(&mut out, mesh.regions.len() as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.regions.len() {
        let region = &mesh.regions[i];
        append_int(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        append_defaultfloat(&mut out, region.x, 17);
        out.push(' ');
        append_defaultfloat(&mut out, region.y, 17);
        out.push(' ');
        append_defaultfloat(&mut out, region.attrib, 17);
        out.push(' ');
        append_defaultfloat(&mut out, region.max_area, 17);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }
}

/// The -x switch's stamp file: all mesh nodes plus the edges that are not
/// input segments (vendor anchor: the stamp block in main,
/// vendor/tangle/tangle.cpp). Returns the number of stamp edges written.
pub fn write_stamp_file(filename: &str, mesh: &Mesh) -> usize {
    let mut seg_edges = BTreeSet::new();
    for segment in &mesh.segments {
        seg_edges.insert((segment.v0.min(segment.v1), segment.v0.max(segment.v1)));
    }
    let mut stamp_edges = BTreeSet::new();
    for triangle in &mesh.triangles {
        for j in 0..3 {
            let a = triangle.v[j];
            let b = triangle.v[(j + 1) % 3];
            let edge = (a.min(b), a.max(b));
            if !seg_edges.contains(&edge) {
                stamp_edges.insert(edge);
            }
        }
    }
    let nv = mesh.vertices.len() as i32;
    let mut sf: Box<dyn Write> = match open_with_retry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut out = String::new();
    append_int(&mut out, i64::from(nv));
    out.push(' ');
    append_int(&mut out, stamp_edges.len() as i64);
    out.push('\n');
    let _ = sf.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.vertices.len() {
        append_int(&mut out, i as i64);
        out.push(' ');
        append_defaultfloat(&mut out, mesh.vertices[i].x, 15);
        out.push(' ');
        append_defaultfloat(&mut out, mesh.vertices[i].y, 15);
        out.push('\n');
        let _ = sf.write_all(out.as_bytes());
        out.clear();
    }
    for (a, b) in &stamp_edges {
        append_int(&mut out, i64::from(*a));
        out.push(' ');
        append_int(&mut out, i64::from(*b));
        out.push('\n');
        let _ = sf.write_all(out.as_bytes());
        out.clear();
    }
    stamp_edges.len()
}
