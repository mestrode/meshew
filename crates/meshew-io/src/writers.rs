// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Output writers transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::assign_op_pattern)]

use std::collections::HashMap;
use std::io::{self, Write};

use crate::fem_reader::ageRingProblem;
use crate::file_io::{OpenMode, openWithRetry};
use crate::geometry::edgeKey;
use crate::mesh::{Marker, Mesh, Options, Point, cppIntCast};
use crate::number_format::{appendDefaultfloat, appendG17, appendInt, flushIfBig};

pub fn writeNodeFile(
    filename: &str,
    pts: &[Point],
    nAttribs: i32,
    hasMarkers: bool,
    opts: &Options,
) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut hasLfs = false;
    if !opts.no_lfs_output {
        for point in pts {
            if point.lfs > 0.0 {
                hasLfs = true;
                break;
            }
        }
    }
    let mut out = String::with_capacity(1 << 20);
    appendInt(&mut out, pts.len() as i64);
    out.push_str(" 2 ");
    appendInt(&mut out, i64::from(nAttribs));
    out.push(' ');
    appendInt(&mut out, if hasMarkers { 1 } else { 0 });
    out.push('\n');
    for i in 0..pts.len() {
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        appendG17(&mut out, pts[i].x);
        out.push(' ');
        appendG17(&mut out, pts[i].y);
        for attribute in &pts[i].attribs {
            out.push(' ');
            appendG17(&mut out, *attribute);
        }
        if hasMarkers {
            out.push(' ');
            appendInt(&mut out, i64::from(pts[i].marker.as_raw()));
        }
        if hasLfs {
            out.push(' ');
            appendG17(&mut out, pts[i].lfs);
        }
        out.push('\n');
        let _ = flushIfBig(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn writeEleFile(filename: &str, mesh: &Mesh, hasAttrib: bool, opts: &Options) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut out = String::with_capacity(1 << 20);
    appendInt(&mut out, mesh.triangles.len() as i64);
    out.push_str(" 3 ");
    appendInt(&mut out, if hasAttrib { 1 } else { 0 });
    out.push('\n');
    for i in 0..mesh.triangles.len() {
        let triangle = &mesh.triangles[i];
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        for vertex in triangle.v {
            out.push(' ');
            appendInt(
                &mut out,
                if opts.zero_indexed {
                    i64::from(vertex)
                } else {
                    i64::from(vertex) + 1
                },
            );
        }
        if hasAttrib {
            out.push(' ');
            appendG17(&mut out, triangle.region_attrib);
        }
        out.push('\n');
        let _ = flushIfBig(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn writeEdgeFile(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut segMarker = HashMap::with_capacity(mesh.segments.len() * 2 + 8);
    for segment in &mesh.segments {
        segMarker.insert(edgeKey(segment.v0, segment.v1), segment.marker);
    }
    let mut edgeCount = HashMap::new();
    let haveFlags = mesh.edge_boundary.len() == mesh.edges.len();
    if !haveFlags {
        edgeCount.reserve(mesh.triangles.len() * 2);
        for triangle in &mesh.triangles {
            if triangle.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                *edgeCount
                    .entry(edgeKey(triangle.v[j], triangle.v[(j + 1) % 3]))
                    .or_insert(0) += 1;
            }
        }
    }
    let mut out = String::with_capacity(1 << 20);
    appendInt(&mut out, mesh.edges.len() as i64);
    out.push_str(" 1\n");
    for i in 0..mesh.edges.len() {
        let (a, b) = mesh.edges[i];
        let key = edgeKey(a, b);
        let mut marker = Marker::ZERO;
        let isBoundary = if haveFlags {
            mesh.edge_boundary[i] != 0
        } else {
            edgeCount.get(&key).copied().unwrap_or(0) == 1
        };
        if let Some(segment_marker) = segMarker.get(&key) {
            marker = *segment_marker;
            if marker == Marker::ZERO && isBoundary {
                marker = Marker::from_raw(1);
            }
        } else if isBoundary {
            marker = Marker::from_raw(1);
        }
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i64::from(a)
            } else {
                i64::from(a) + 1
            },
        );
        out.push(' ');
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i64::from(b)
            } else {
                i64::from(b) + 1
            },
        );
        out.push(' ');
        appendInt(&mut out, i64::from(marker.as_raw()));
        out.push('\n');
        let _ = flushIfBig(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn writeNeighFile(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut out = String::with_capacity(1 << 20);
    appendInt(&mut out, mesh.triangles.len() as i64);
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
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        for neighbor in triangle.neighbors {
            out.push(' ');
            appendInt(&mut out, i64::from(nb(neighbor)));
        }
        out.push('\n');
        let _ = flushIfBig(&mut f, &mut out);
    }
    let _ = f.write_all(out.as_bytes());
}

pub fn writePolyFile(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let mut hasSegLfs = false;
    for segment in &mesh.segments {
        if segment.lfs > 0.0 {
            hasSegLfs = true;
            break;
        }
    }
    let mut out = String::with_capacity(1 << 20);
    out.push_str("0 2 0 1\n");
    appendInt(&mut out, mesh.segments.len() as i64);
    out.push_str(" 1\n");
    for i in 0..mesh.segments.len() {
        let segment = &mesh.segments[i];
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i as i64
            } else {
                i as i64 + 1
            },
        );
        out.push(' ');
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i64::from(segment.v0)
            } else {
                i64::from(segment.v0) + 1
            },
        );
        out.push(' ');
        appendInt(
            &mut out,
            if opts.zero_indexed {
                i64::from(segment.v1)
            } else {
                i64::from(segment.v1) + 1
            },
        );
        out.push(' ');
        appendInt(&mut out, i64::from(segment.marker.as_raw()));
        if hasSegLfs {
            out.push(' ');
            appendG17(&mut out, segment.lfs);
        }
        out.push('\n');
        let _ = flushIfBig(&mut f, &mut out);
    }
    out.push_str("0\n");
    let _ = f.write_all(out.as_bytes());
}

pub fn writePbcFile(filename: &str, mesh: &Mesh, opts: &Options) {
    let mut f: Box<dyn Write> = match openWithRetry(filename, OpenMode::Output, false) {
        Some(file) => Box::new(file),
        None => {
            eprintln!("Cannot open output file {filename}");
            Box::new(io::sink())
        }
    };
    let off = if opts.zero_indexed { 0 } else { 1 };
    let mut out = String::new();
    appendInt(&mut out, mesh.pbc_pairs.len() as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for i in 0..mesh.pbc_pairs.len() {
        let pair = &mesh.pbc_pairs[i];
        appendInt(&mut out, i as i64 + i64::from(off));
        out.push(' ');
        appendInt(&mut out, i64::from(pair.node_a + off));
        out.push(' ');
        appendInt(&mut out, i64::from(pair.node_b + off));
        out.push(' ');
        appendInt(&mut out, i64::from(pair.type_));
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
    }

    let mut nAgeOut = 0_usize;
    for age in &mesh.age_defs {
        if age.n >= 1 && ageRingProblem(age).is_empty() {
            nAgeOut += 1;
        }
    }
    appendInt(&mut out, nAgeOut as i64);
    out.push('\n');
    let _ = f.write_all(out.as_bytes());
    out.clear();
    for age in &mesh.age_defs {
        let n = age.n;
        if n < 1 || !ageRingProblem(age).is_empty() {
            continue;
        }
        let dtta = age.totalArcLength / f64::from(n);
        let n0 = cppIntCast((360.0 / dtta).round());
        let n1 = cppIntCast((360.0 / age.totalArcLength).round());

        #[derive(Clone, Copy, Default)]
        struct RingPt {
            node: i32,
            w: f64,
            sign: f64,
        }

        let mut innerRing = vec![RingPt::default(); n0 as usize];
        let mut outerRing = vec![RingPt::default(); n0 as usize];
        let mut kk = 0_usize;
        for j in 0..n1 {
            let mut dL = 1.0;
            if age.format == 1 && j % 2 != 0 {
                dL = -1.0;
            }
            let iRotDeg = f64::from(j) * age.totalArcLength + age.innerAngle;
            let oRotDeg = f64::from(j) * age.totalArcLength + age.outerAngle;
            let iRotRad = iRotDeg * std::f64::consts::PI / 180.0;
            let oRotRad = oRotDeg * std::f64::consts::PI / 180.0;
            let cosI = iRotRad.cos();
            let sinI = iRotRad.sin();
            let cosO = oRotRad.cos();
            let sinO = oRotRad.sin();
            for i in 0..n {
                let innerNode = age.innerNodes[i as usize];
                let mut dx = mesh.vertices[innerNode as usize].x - age.cx;
                let mut dy = mesh.vertices[innerNode as usize].y - age.cy;
                let mut rx = cosI * dx - sinI * dy;
                let mut ry = sinI * dx + cosI * dy;
                let mut ang = ry.atan2(rx) * 180.0 / std::f64::consts::PI;
                if ang < 0.0 {
                    ang += 360.0;
                }
                innerRing[kk].node = innerNode;
                innerRing[kk].w = ang / dtta;
                innerRing[kk].sign = dL;

                let outerNode = age.outerNodes[i as usize];
                dx = mesh.vertices[outerNode as usize].x - age.cx;
                dy = mesh.vertices[outerNode as usize].y - age.cy;
                rx = cosO * dx - sinO * dy;
                ry = sinO * dx + cosO * dy;
                ang = ry.atan2(rx) * 180.0 / std::f64::consts::PI;
                if ang < 0.0 {
                    ang += 360.0;
                }
                outerRing[kk].node = outerNode;
                outerRing[kk].w = ang / dtta;
                outerRing[kk].sign = dL;
                kk += 1;
            }
        }

        for _ii in 0..n0 {
            let mut done = true;
            for jj in 0..n0 - 1 {
                if innerRing[jj as usize].w > innerRing[(jj + 1) as usize].w {
                    innerRing.swap(jj as usize, (jj + 1) as usize);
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
                if outerRing[jj as usize].w > outerRing[(jj + 1) as usize].w {
                    outerRing.swap(jj as usize, (jj + 1) as usize);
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
        appendInt(&mut out, i64::from(age.format));
        out.push(' ');
        appendDefaultfloat(&mut out, age.innerAngle, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.outerAngle, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.ri, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.ro, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.totalArcLength, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.cx, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, age.cy, 17);
        out.push(' ');
        appendInt(&mut out, i64::from(n));
        out.push(' ');
        appendDefaultfloat(&mut out, innerRing[0].w, 17);
        out.push(' ');
        appendDefaultfloat(&mut out, outerRing[0].w, 17);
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
            let inner0 = innerRing[p0 as usize];
            let inner1 = innerRing[p1 as usize];
            let outer0 = outerRing[p0 as usize];
            let outer1 = outerRing[p1 as usize];
            appendInt(&mut out, i64::from(inner0.node + off));
            out.push(' ');
            appendDefaultfloat(&mut out, inner0.sign, 17);
            out.push(' ');
            appendInt(&mut out, i64::from(inner1.node + off));
            out.push(' ');
            appendDefaultfloat(&mut out, inner1.sign, 17);
            out.push(' ');
            appendInt(&mut out, i64::from(outer0.node + off));
            out.push(' ');
            appendDefaultfloat(&mut out, outer0.sign, 17);
            out.push(' ');
            appendInt(&mut out, i64::from(outer1.node + off));
            out.push(' ');
            appendDefaultfloat(&mut out, outer1.sign, 17);
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
    }
}
