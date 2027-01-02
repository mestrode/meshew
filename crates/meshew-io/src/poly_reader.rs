// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! `.node` and `.poly` readers transliterated from `tangle.cpp`.
// Stage 0 keeps the C++ index loops and cursor structure for source diffing.
#![allow(clippy::needless_range_loop, clippy::collapsible_if)]

use crate::console::{ConsoleSink, LineEvent};
use crate::file_io::{OpenMode, open_with_retry};
use crate::mesh::{
    Hole, Marker, Mesh, PBCDef, Point, Region, Segment, TangleError, cpp_int_cast, cpp_max,
    cpp_min, report_error,
};
use crate::strtod_impl::strtod;
use std::io::Read;

fn is_strtol_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn strtol_prefix(input: &[u8]) -> Option<(i64, usize)> {
    let mut cursor = 0;
    while input.get(cursor).is_some_and(|byte| is_strtol_space(*byte)) {
        cursor += 1;
    }
    let negative = match input.get(cursor) {
        Some(b'-') => {
            cursor += 1;
            true
        }
        Some(b'+') => {
            cursor += 1;
            false
        }
        _ => false,
    };
    let digits = cursor;
    let mut magnitude = 0_u128;
    while let Some(byte) = input.get(cursor) {
        if !byte.is_ascii_digit() {
            break;
        }
        magnitude = magnitude
            .saturating_mul(10)
            .saturating_add(u128::from(byte - b'0'))
            .min(1_u128 << 127);
        cursor += 1;
    }
    if cursor == digits {
        return None;
    }
    let value = if negative {
        if magnitude >= (1_u128 << 63) {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else if magnitude > i64::MAX as u128 {
        i64::MAX
    } else {
        magnitude as i64
    };
    Some((value, cursor))
}

#[derive(Default)]
pub struct TokScan {
    buf: Vec<u8>,
    pos: usize,
}

impl TokScan {
    pub fn load(&mut self, filename: &str, sink: &mut dyn ConsoleSink) -> bool {
        let Some(mut file) = open_with_retry(filename, OpenMode::Input, true, sink) else {
            return false;
        };
        self.buf.clear();
        if file.read_to_end(&mut self.buf).is_err() {
            return false;
        }
        self.pos = 0;
        true
    }

    fn skip_ws(&mut self) {
        while self
            .buf
            .get(self.pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.pos += 1;
        }
    }

    fn skip_comments(&mut self) {
        self.skip_ws();
        while self.buf.get(self.pos) == Some(&b'#') {
            while self.buf.get(self.pos).is_some_and(|byte| *byte != b'\n') {
                self.pos += 1;
            }
            self.skip_ws();
        }
    }

    fn next_int(&mut self, value: &mut i32) -> bool {
        self.skip_ws();
        if self.pos >= self.buf.len() {
            return false;
        }
        let Some((parsed, consumed)) = strtol_prefix(&self.buf[self.pos..]) else {
            return false;
        };
        *value = parsed as i32;
        self.pos += consumed;
        true
    }

    fn next_double(&mut self, value: &mut f64) -> bool {
        self.skip_ws();
        if self.pos >= self.buf.len() {
            return false;
        }
        let Some((parsed, consumed)) = strtod(&self.buf[self.pos..]) else {
            return false;
        };
        *value = parsed;
        self.pos += consumed;
        true
    }

    fn skip_to_eol(&mut self) {
        while self.buf.get(self.pos).is_some_and(|byte| *byte != b'\n') {
            self.pos += 1;
        }
        if self.pos < self.buf.len() {
            self.pos += 1;
        }
    }

    fn line_double(&mut self, value: &mut f64) -> bool {
        while self
            .buf
            .get(self.pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
        {
            self.pos += 1;
        }
        if self.pos < self.buf.len() && self.buf[self.pos] != b'\n' {
            if let Some((parsed, consumed)) = strtod(&self.buf[self.pos..]) {
                *value = parsed;
                self.pos += consumed;
                self.skip_to_eol();
                return true;
            }
        }
        self.skip_to_eol();
        false
    }
}

pub fn read_node_file(
    filename: &str,
    mesh: &mut Mesh,
    n_attribs: &mut i32,
    n_markers: &mut i32,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    let Mesh { vertices: pts, .. } = mesh;
    read_node_points(filename, pts, n_attribs, n_markers, sink)
}

/// The .node body over a bare point vector: the public reader fills the
/// interchange Mesh; the .poly companion-node read reuses this body on
/// the points the .poly reader already owns.
fn read_node_points(
    filename: &str,
    pts: &mut Vec<Point>,
    n_attribs: &mut i32,
    n_markers: &mut i32,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    let mut scanner = TokScan::default();
    if !scanner.load(filename, sink) {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    }
    scanner.skip_comments();
    let mut n = 0;
    let mut dim = 0;
    scanner.next_int(&mut n);
    scanner.next_int(&mut dim);
    scanner.next_int(n_attribs);
    scanner.next_int(n_markers);
    pts.resize(n as usize, Point::default());
    for i in 0..n as usize {
        scanner.skip_comments();
        let mut idx = 0;
        let mut x = pts[i].x;
        let mut y = pts[i].y;
        scanner.next_int(&mut idx);
        scanner.next_double(&mut x);
        scanner.next_double(&mut y);
        pts[i].id = idx;
        pts[i].x = x;
        pts[i].y = y;
        pts[i].attribs.resize(*n_attribs as usize, 0.0);
        for a in 0..*n_attribs as usize {
            let mut value = pts[i].attribs[a];
            scanner.next_double(&mut value);
            pts[i].attribs[a] = value;
        }
        if *n_markers > 0 {
            let mut marker = pts[i].marker.as_raw();
            scanner.next_int(&mut marker);
            pts[i].marker = Marker::from_raw(marker);
        } else {
            pts[i].marker = Marker::ZERO;
        }
        let mut lval = 0.0;
        if scanner.line_double(&mut lval) {
            pts[i].lfs = lval;
        }
    }
    Ok(())
}

pub fn read_poly_file(
    filename: &str,
    mesh: &mut Mesh,
    n_attribs: &mut i32,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    let Mesh {
        vertices: pts,
        segments: segs,
        holes,
        regions,
        pbc_defs,
        ..
    } = mesh;

    let mut scanner = TokScan::default();
    if !scanner.load(filename, sink) {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    }
    scanner.skip_comments();
    let mut nv = 0;
    let mut dim = 0;
    let mut nmark = 0;
    scanner.next_int(&mut nv);
    scanner.next_int(&mut dim);
    scanner.next_int(n_attribs);
    scanner.next_int(&mut nmark);

    let mut first_vert_idx = i32::MAX;
    if nv == 0 {
        let mut node_file = filename.to_string();
        if let Some(pos) = node_file.rfind(".poly") {
            node_file = format!("{}.node", &node_file[..pos]);
        }
        let mut nm2 = 0;
        if let Err(error) = read_node_points(&node_file, pts, n_attribs, &mut nm2, sink) {
            report_error(&error);
            return Err(TangleError::Parse(format!(
                "Poly file declares 0 nodes but companion .node ({node_file}) could not be read"
            )));
        }
        for point in pts.iter() {
            first_vert_idx = first_vert_idx.min(point.id);
        }
    } else {
        pts.resize(nv as usize, Point::default());
        for i in 0..nv as usize {
            scanner.skip_comments();
            let mut idx = 0;
            let mut x = pts[i].x;
            let mut y = pts[i].y;
            scanner.next_int(&mut idx);
            scanner.next_double(&mut x);
            scanner.next_double(&mut y);
            pts[i].id = idx;
            pts[i].x = x;
            pts[i].y = y;
            first_vert_idx = first_vert_idx.min(idx);
            pts[i].attribs.resize(*n_attribs as usize, 0.0);
            for a in 0..*n_attribs as usize {
                let mut value = pts[i].attribs[a];
                scanner.next_double(&mut value);
                pts[i].attribs[a] = value;
            }
            if nmark > 0 {
                let mut marker = pts[i].marker.as_raw();
                scanner.next_int(&mut marker);
                pts[i].marker = Marker::from_raw(marker);
            } else {
                pts[i].marker = Marker::ZERO;
            }
            let mut lval = 0.0;
            if scanner.line_double(&mut lval) {
                pts[i].lfs = lval;
            }
        }
    }
    let base = if first_vert_idx == 0 { 0 } else { 1 };

    scanner.skip_comments();
    let mut ns = 0;
    let mut smark = 0;
    scanner.next_int(&mut ns);
    scanner.next_int(&mut smark);
    segs.resize(ns as usize, Segment::default());
    for i in 0..ns as usize {
        scanner.skip_comments();
        let mut idx = 0;
        let mut v0 = segs[i].v0;
        let mut v1 = segs[i].v1;
        scanner.next_int(&mut idx);
        scanner.next_int(&mut v0);
        scanner.next_int(&mut v1);
        segs[i].v0 = v0 - base;
        segs[i].v1 = v1 - base;
        for v in [segs[i].v0, segs[i].v1] {
            if v < 0 || v >= pts.len() as i32 {
                return Err(TangleError::Parse(format!(
                    "Error: segment {idx} references vertex {} but the file has {} vertices (numbered from {base})",
                    v + base,
                    pts.len()
                )));
            }
        }
        if smark > 0 {
            let mut marker = segs[i].marker.as_raw();
            scanner.next_int(&mut marker);
            segs[i].marker = Marker::from_raw(marker);
        } else {
            segs[i].marker = Marker::ZERO;
        }
        let mut lval = 0.0;
        if scanner.line_double(&mut lval) {
            segs[i].lfs = lval;
        }
    }

    scanner.skip_comments();
    let mut nh = 0;
    scanner.next_int(&mut nh);
    holes.resize(nh as usize, Hole::default());
    for i in 0..nh as usize {
        scanner.skip_comments();
        let mut idx = 0;
        let mut x = holes[i].x;
        let mut y = holes[i].y;
        scanner.next_int(&mut idx);
        scanner.next_double(&mut x);
        scanner.next_double(&mut y);
        holes[i].x = x;
        holes[i].y = y;
    }

    scanner.skip_comments();
    let mut nr = 0;
    if scanner.next_int(&mut nr) {
        regions.resize(nr as usize, Region::default());
        for i in 0..nr as usize {
            scanner.skip_comments();
            let mut idx = 0;
            let mut x = regions[i].x;
            let mut y = regions[i].y;
            let mut attrib = regions[i].attrib;
            scanner.next_int(&mut idx);
            scanner.next_double(&mut x);
            scanner.next_double(&mut y);
            scanner.next_double(&mut attrib);
            regions[i].x = x;
            regions[i].y = y;
            regions[i].attrib = attrib;
            regions[i].max_area = -1.0;
            let mut aval = 0.0;
            if scanner.line_double(&mut aval) {
                regions[i].max_area = aval;
            }
        }
    }

    let mut poly_arcs: Vec<[i32; 3]> = Vec::new();
    let n_plain_segs = segs.len();
    scanner.skip_comments();
    let mut n_arcs = 0;
    let mut arc_has_markers = 0;
    if scanner.next_int(&mut n_arcs) && scanner.next_int(&mut arc_has_markers) {
        for _ in 0..n_arcs {
            scanner.skip_comments();
            let arc_first = segs.len();
            let mut idx = 0;
            let mut v0 = 0;
            let mut v1 = 0;
            let mut angle = 0.0;
            let mut max_seg_angle = 0.0;
            scanner.next_int(&mut idx);
            scanner.next_int(&mut v0);
            scanner.next_int(&mut v1);
            scanner.next_double(&mut angle);
            scanner.next_double(&mut max_seg_angle);
            v0 -= base;
            v1 -= base;
            for v in [v0, v1] {
                if v < 0 || v >= pts.len() as i32 {
                    return Err(TangleError::Parse(format!(
                        "Error: arc {idx} references vertex {} but the file has {} vertices (numbered from {base})",
                        v + base,
                        pts.len()
                    )));
                }
            }
            let mut marker = 0;
            if arc_has_markers != 0 {
                scanner.next_int(&mut marker);
            }
            let mut arc_lfs = -1.0;
            let mut lval = 0.0;
            if scanner.line_double(&mut lval) {
                arc_lfs = lval;
            }

            angle = angle.abs();
            if angle < 1.0 || angle > 180.0 {
                sink.emit(LineEvent::ArcAngleClamped { idx, angle });
                angle = cpp_max(1.0, cpp_min(180.0, angle));
            }
            if max_seg_angle > 10.0 || max_seg_angle <= 0.01 {
                max_seg_angle = 10.0;
            }

            let ax = pts[v0 as usize].x;
            let ay = pts[v0 as usize].y;
            let bx = pts[v1 as usize].x;
            let by = pts[v1 as usize].y;
            let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
            if d < 1e-30 {
                segs.push(Segment {
                    v0,
                    v1,
                    marker: Marker::from_raw(marker),
                    lfs: arc_lfs,
                    ..Segment::default()
                });
                poly_arcs.push([arc_first as i32, 1, marker]);
                continue;
            }

            let tta = angle * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
            let cx = ax + (d / 2.0) * tx + h * (-ty);
            let cy = ay + (d / 2.0) * ty + h * tx;

            let mut k = cpp_int_cast((angle / max_seg_angle).ceil());
            if k < 1 {
                k = 1;
            }
            if k == 1 {
                segs.push(Segment {
                    v0,
                    v1,
                    marker: Marker::from_raw(marker),
                    lfs: arc_lfs,
                    ..Segment::default()
                });
            } else {
                let dtheta = angle * std::f64::consts::PI / (180.0 * k as f64);
                let cos_d = dtheta.cos();
                let sin_d = dtheta.sin();
                let mut px = ax;
                let mut py = ay;
                let mut prev_idx = v0;
                for j in 0..k {
                    let dx2 = px - cx;
                    let dy2 = py - cy;
                    px = cx + dx2 * cos_d - dy2 * sin_d;
                    py = cy + dx2 * sin_d + dy2 * cos_d;
                    if j < k - 1 {
                        let new_idx = pts.len() as i32;
                        pts.push(Point {
                            x: px,
                            y: py,
                            id: new_idx,
                            marker: Marker::from_raw(marker),
                            attribs: Vec::new(),
                            lfs: arc_lfs,
                        });
                        segs.push(Segment {
                            v0: prev_idx,
                            v1: new_idx,
                            marker: Marker::from_raw(marker),
                            lfs: arc_lfs,
                            ..Segment::default()
                        });
                        prev_idx = new_idx;
                    } else {
                        segs.push(Segment {
                            v0: prev_idx,
                            v1,
                            marker: Marker::from_raw(marker),
                            lfs: arc_lfs,
                            ..Segment::default()
                        });
                    }
                }
            }
            poly_arcs.push([arc_first as i32, (segs.len() - arc_first) as i32, marker]);
        }
    }

    scanner.skip_comments();
    let mut n_pbcs = 0;
    if scanner.next_int(&mut n_pbcs) {
        for _ in 0..n_pbcs {
            scanner.skip_comments();
            let mut idx = 0;
            let mut marker_a = 0;
            let mut marker_b = 0;
            let mut type_ = 0;
            scanner.next_int(&mut idx);
            scanner.next_int(&mut marker_a);
            scanner.next_int(&mut marker_b);
            scanner.next_int(&mut type_);
            if marker_a != marker_b {
                for seg in segs.iter_mut() {
                    if seg.marker.as_raw() == marker_a {
                        seg.pbc_type = type_;
                        seg.pbc_side = 0;
                    } else if seg.marker.as_raw() == marker_b {
                        seg.pbc_type = type_;
                        seg.pbc_side = 1;
                    }
                }
            } else {
                let mut plain = Vec::new();
                for (si, seg) in segs.iter().enumerate().take(n_plain_segs) {
                    if seg.marker.as_raw() == marker_a {
                        plain.push(si);
                    }
                }
                let mut arc_idx = Vec::new();
                for (ai, arc) in poly_arcs.iter().enumerate() {
                    if arc[2] == marker_a {
                        arc_idx.push(ai);
                    }
                }
                if plain.len() == 2 && arc_idx.is_empty() {
                    segs[plain[0]].pbc_type = type_;
                    segs[plain[0]].pbc_side = 0;
                    segs[plain[1]].pbc_type = type_;
                    segs[plain[1]].pbc_side = 1;
                } else if !arc_idx.is_empty()
                    && arc_idx.len() == 2
                    && plain.is_empty()
                    && poly_arcs[arc_idx[0]][1] == poly_arcs[arc_idx[1]][1]
                {
                    for side in 0..2 {
                        let arc = poly_arcs[arc_idx[side]];
                        for k2 in 0..arc[1] {
                            let index = (arc[0] + k2) as usize;
                            segs[index].pbc_type = type_;
                            segs[index].pbc_side = side as i32;
                        }
                    }
                } else {
                    return Err(TangleError::Parse(format!(
                        "Error: PBC declaration {idx} (marker {marker_a}, type {type_}) must name exactly two segments or two equal-count arcs when both markers are the same; found {} segment(s) and {} arc(s).",
                        plain.len(),
                        arc_idx.len()
                    )));
                }
            }
            pbc_defs.push(PBCDef {
                marker_a: Marker::from_raw(marker_a),
                marker_b: Marker::from_raw(marker_b),
                type_,
            });
        }
    }

    Ok(())
}
