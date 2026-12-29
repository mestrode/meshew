// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! `.node` and `.poly` readers transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
// Stage 0 keeps the C++ index loops and cursor structure for source diffing.
#![allow(clippy::needless_range_loop, clippy::collapsible_if)]

use crate::file_io::{OpenMode, openWithRetry};
use crate::mesh::{
    Hole, Marker, Mesh, PBCDef, Point, Region, Segment, TangleError, cppIntCast, cppMax, cppMin,
    reportError,
};
use crate::strtod_impl::strtod;
use std::io::Read;

fn isStrtolSpace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn strtolPrefix(input: &[u8]) -> Option<(i64, usize)> {
    let mut cursor = 0;
    while input.get(cursor).is_some_and(|byte| isStrtolSpace(*byte)) {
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
    pub fn load(&mut self, filename: &str) -> bool {
        let Some(mut file) = openWithRetry(filename, OpenMode::Input, true) else {
            return false;
        };
        self.buf.clear();
        if file.read_to_end(&mut self.buf).is_err() {
            return false;
        }
        self.pos = 0;
        true
    }

    fn skipWs(&mut self) {
        while self
            .buf
            .get(self.pos)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.pos += 1;
        }
    }

    fn skipComments(&mut self) {
        self.skipWs();
        while self.buf.get(self.pos) == Some(&b'#') {
            while self.buf.get(self.pos).is_some_and(|byte| *byte != b'\n') {
                self.pos += 1;
            }
            self.skipWs();
        }
    }

    fn nextInt(&mut self, value: &mut i32) -> bool {
        self.skipWs();
        if self.pos >= self.buf.len() {
            return false;
        }
        let Some((parsed, consumed)) = strtolPrefix(&self.buf[self.pos..]) else {
            return false;
        };
        *value = parsed as i32;
        self.pos += consumed;
        true
    }

    fn nextDouble(&mut self, value: &mut f64) -> bool {
        self.skipWs();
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

    fn skipToEol(&mut self) {
        while self.buf.get(self.pos).is_some_and(|byte| *byte != b'\n') {
            self.pos += 1;
        }
        if self.pos < self.buf.len() {
            self.pos += 1;
        }
    }

    fn lineDouble(&mut self, value: &mut f64) -> bool {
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
                self.skipToEol();
                return true;
            }
        }
        self.skipToEol();
        false
    }
}

pub fn readNodeFile(
    filename: &str,
    pts: &mut Vec<Point>,
    nAttribs: &mut i32,
    nMarkers: &mut i32,
) -> Result<(), TangleError> {
    let mut scanner = TokScan::default();
    if !scanner.load(filename) {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    }
    scanner.skipComments();
    let mut n = 0;
    let mut dim = 0;
    scanner.nextInt(&mut n);
    scanner.nextInt(&mut dim);
    scanner.nextInt(nAttribs);
    scanner.nextInt(nMarkers);
    pts.resize(n as usize, Point::default());
    for i in 0..n as usize {
        scanner.skipComments();
        let mut idx = 0;
        let mut x = pts[i].x;
        let mut y = pts[i].y;
        scanner.nextInt(&mut idx);
        scanner.nextDouble(&mut x);
        scanner.nextDouble(&mut y);
        pts[i].id = idx;
        pts[i].x = x;
        pts[i].y = y;
        pts[i].attribs.resize(*nAttribs as usize, 0.0);
        for a in 0..*nAttribs as usize {
            let mut value = pts[i].attribs[a];
            scanner.nextDouble(&mut value);
            pts[i].attribs[a] = value;
        }
        if *nMarkers > 0 {
            let mut marker = pts[i].marker.as_raw();
            scanner.nextInt(&mut marker);
            pts[i].marker = Marker::from_raw(marker);
        } else {
            pts[i].marker = Marker::ZERO;
        }
        let mut lval = 0.0;
        if scanner.lineDouble(&mut lval) {
            pts[i].lfs = lval;
        }
    }
    Ok(())
}

pub fn readPolyFile(
    filename: &str,
    mesh: &mut Mesh,
    nAttribs: &mut i32,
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
    if !scanner.load(filename) {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    }
    scanner.skipComments();
    let mut nv = 0;
    let mut dim = 0;
    let mut nmark = 0;
    scanner.nextInt(&mut nv);
    scanner.nextInt(&mut dim);
    scanner.nextInt(nAttribs);
    scanner.nextInt(&mut nmark);

    let mut firstVertIdx = i32::MAX;
    if nv == 0 {
        let mut nodeFile = filename.to_string();
        if let Some(pos) = nodeFile.rfind(".poly") {
            nodeFile = format!("{}.node", &nodeFile[..pos]);
        }
        let mut nm2 = 0;
        if let Err(error) = readNodeFile(&nodeFile, pts, nAttribs, &mut nm2) {
            reportError(&error);
            return Err(TangleError::Parse(format!(
                "Poly file declares 0 nodes but companion .node ({nodeFile}) could not be read"
            )));
        }
        for point in pts.iter() {
            firstVertIdx = firstVertIdx.min(point.id);
        }
    } else {
        pts.resize(nv as usize, Point::default());
        for i in 0..nv as usize {
            scanner.skipComments();
            let mut idx = 0;
            let mut x = pts[i].x;
            let mut y = pts[i].y;
            scanner.nextInt(&mut idx);
            scanner.nextDouble(&mut x);
            scanner.nextDouble(&mut y);
            pts[i].id = idx;
            pts[i].x = x;
            pts[i].y = y;
            firstVertIdx = firstVertIdx.min(idx);
            pts[i].attribs.resize(*nAttribs as usize, 0.0);
            for a in 0..*nAttribs as usize {
                let mut value = pts[i].attribs[a];
                scanner.nextDouble(&mut value);
                pts[i].attribs[a] = value;
            }
            if nmark > 0 {
                let mut marker = pts[i].marker.as_raw();
                scanner.nextInt(&mut marker);
                pts[i].marker = Marker::from_raw(marker);
            } else {
                pts[i].marker = Marker::ZERO;
            }
            let mut lval = 0.0;
            if scanner.lineDouble(&mut lval) {
                pts[i].lfs = lval;
            }
        }
    }
    let base = if firstVertIdx == 0 { 0 } else { 1 };

    scanner.skipComments();
    let mut ns = 0;
    let mut smark = 0;
    scanner.nextInt(&mut ns);
    scanner.nextInt(&mut smark);
    segs.resize(ns as usize, Segment::default());
    for i in 0..ns as usize {
        scanner.skipComments();
        let mut idx = 0;
        let mut v0 = segs[i].v0;
        let mut v1 = segs[i].v1;
        scanner.nextInt(&mut idx);
        scanner.nextInt(&mut v0);
        scanner.nextInt(&mut v1);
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
            scanner.nextInt(&mut marker);
            segs[i].marker = Marker::from_raw(marker);
        } else {
            segs[i].marker = Marker::ZERO;
        }
        let mut lval = 0.0;
        if scanner.lineDouble(&mut lval) {
            segs[i].lfs = lval;
        }
    }

    scanner.skipComments();
    let mut nh = 0;
    scanner.nextInt(&mut nh);
    holes.resize(nh as usize, Hole::default());
    for i in 0..nh as usize {
        scanner.skipComments();
        let mut idx = 0;
        let mut x = holes[i].x;
        let mut y = holes[i].y;
        scanner.nextInt(&mut idx);
        scanner.nextDouble(&mut x);
        scanner.nextDouble(&mut y);
        holes[i].x = x;
        holes[i].y = y;
    }

    scanner.skipComments();
    let mut nr = 0;
    if scanner.nextInt(&mut nr) {
        regions.resize(nr as usize, Region::default());
        for i in 0..nr as usize {
            scanner.skipComments();
            let mut idx = 0;
            let mut x = regions[i].x;
            let mut y = regions[i].y;
            let mut attrib = regions[i].attrib;
            scanner.nextInt(&mut idx);
            scanner.nextDouble(&mut x);
            scanner.nextDouble(&mut y);
            scanner.nextDouble(&mut attrib);
            regions[i].x = x;
            regions[i].y = y;
            regions[i].attrib = attrib;
            regions[i].max_area = -1.0;
            let mut aval = 0.0;
            if scanner.lineDouble(&mut aval) {
                regions[i].max_area = aval;
            }
        }
    }

    let mut polyArcs: Vec<[i32; 3]> = Vec::new();
    let nPlainSegs = segs.len();
    scanner.skipComments();
    let mut nArcs = 0;
    let mut arcHasMarkers = 0;
    if scanner.nextInt(&mut nArcs) && scanner.nextInt(&mut arcHasMarkers) {
        for _ in 0..nArcs {
            scanner.skipComments();
            let arcFirst = segs.len();
            let mut idx = 0;
            let mut v0 = 0;
            let mut v1 = 0;
            let mut angle = 0.0;
            let mut maxSegAngle = 0.0;
            scanner.nextInt(&mut idx);
            scanner.nextInt(&mut v0);
            scanner.nextInt(&mut v1);
            scanner.nextDouble(&mut angle);
            scanner.nextDouble(&mut maxSegAngle);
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
            if arcHasMarkers != 0 {
                scanner.nextInt(&mut marker);
            }
            let mut arcLfs = -1.0;
            let mut lval = 0.0;
            if scanner.lineDouble(&mut lval) {
                arcLfs = lval;
            }

            angle = angle.abs();
            if angle < 1.0 || angle > 180.0 {
                eprintln!("Warning: arc {idx} angle {angle} deg clamped to [1,180]");
                angle = cppMax(1.0, cppMin(180.0, angle));
            }
            if maxSegAngle > 10.0 || maxSegAngle <= 0.01 {
                maxSegAngle = 10.0;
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
                    lfs: arcLfs,
                    ..Segment::default()
                });
                polyArcs.push([arcFirst as i32, 1, marker]);
                continue;
            }

            let tta = angle * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cppMax(0.0, radius * radius - d * d / 4.0).sqrt();
            let cx = ax + (d / 2.0) * tx + h * (-ty);
            let cy = ay + (d / 2.0) * ty + h * tx;

            let mut k = cppIntCast((angle / maxSegAngle).ceil());
            if k < 1 {
                k = 1;
            }
            if k == 1 {
                segs.push(Segment {
                    v0,
                    v1,
                    marker: Marker::from_raw(marker),
                    lfs: arcLfs,
                    ..Segment::default()
                });
            } else {
                let dtheta = angle * std::f64::consts::PI / (180.0 * k as f64);
                let cosD = dtheta.cos();
                let sinD = dtheta.sin();
                let mut px = ax;
                let mut py = ay;
                let mut prevIdx = v0;
                for j in 0..k {
                    let dx2 = px - cx;
                    let dy2 = py - cy;
                    px = cx + dx2 * cosD - dy2 * sinD;
                    py = cy + dx2 * sinD + dy2 * cosD;
                    if j < k - 1 {
                        let newIdx = pts.len() as i32;
                        pts.push(Point {
                            x: px,
                            y: py,
                            id: newIdx,
                            marker: Marker::from_raw(marker),
                            attribs: Vec::new(),
                            lfs: arcLfs,
                        });
                        segs.push(Segment {
                            v0: prevIdx,
                            v1: newIdx,
                            marker: Marker::from_raw(marker),
                            lfs: arcLfs,
                            ..Segment::default()
                        });
                        prevIdx = newIdx;
                    } else {
                        segs.push(Segment {
                            v0: prevIdx,
                            v1,
                            marker: Marker::from_raw(marker),
                            lfs: arcLfs,
                            ..Segment::default()
                        });
                    }
                }
            }
            polyArcs.push([arcFirst as i32, (segs.len() - arcFirst) as i32, marker]);
        }
    }

    scanner.skipComments();
    let mut nPBCs = 0;
    if scanner.nextInt(&mut nPBCs) {
        for _ in 0..nPBCs {
            scanner.skipComments();
            let mut idx = 0;
            let mut markerA = 0;
            let mut markerB = 0;
            let mut type_ = 0;
            scanner.nextInt(&mut idx);
            scanner.nextInt(&mut markerA);
            scanner.nextInt(&mut markerB);
            scanner.nextInt(&mut type_);
            if markerA != markerB {
                for seg in segs.iter_mut() {
                    if seg.marker.as_raw() == markerA {
                        seg.pbc_type = type_;
                        seg.pbc_side = 0;
                    } else if seg.marker.as_raw() == markerB {
                        seg.pbc_type = type_;
                        seg.pbc_side = 1;
                    }
                }
            } else {
                let mut plain = Vec::new();
                for (si, seg) in segs.iter().enumerate().take(nPlainSegs) {
                    if seg.marker.as_raw() == markerA {
                        plain.push(si);
                    }
                }
                let mut arcIdx = Vec::new();
                for (ai, arc) in polyArcs.iter().enumerate() {
                    if arc[2] == markerA {
                        arcIdx.push(ai);
                    }
                }
                if plain.len() == 2 && arcIdx.is_empty() {
                    segs[plain[0]].pbc_type = type_;
                    segs[plain[0]].pbc_side = 0;
                    segs[plain[1]].pbc_type = type_;
                    segs[plain[1]].pbc_side = 1;
                } else if !arcIdx.is_empty()
                    && arcIdx.len() == 2
                    && plain.is_empty()
                    && polyArcs[arcIdx[0]][1] == polyArcs[arcIdx[1]][1]
                {
                    for side in 0..2 {
                        let arc = polyArcs[arcIdx[side]];
                        for k2 in 0..arc[1] {
                            let index = (arc[0] + k2) as usize;
                            segs[index].pbc_type = type_;
                            segs[index].pbc_side = side as i32;
                        }
                    }
                } else {
                    return Err(TangleError::Parse(format!(
                        "Error: PBC declaration {idx} (marker {markerA}, type {type_}) must name exactly two segments or two equal-count arcs when both markers are the same; found {} segment(s) and {} arc(s).",
                        plain.len(),
                        arcIdx.len()
                    )));
                }
            }
            pbc_defs.push(PBCDef {
                marker_a: Marker::from_raw(markerA),
                marker_b: Marker::from_raw(markerB),
                type_,
            });
        }
    }

    Ok(())
}
