// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The FEMM reader's keyword-section parsers (the ADR 0016 per-section
//! functions).
#![allow(
    clippy::collapsible_if,
    clippy::explicit_counter_loop,
    clippy::needless_range_loop
)]

use super::cursor::{LineCursor, parse_double, parse_int, parse_nums, strip_key};
use super::{BdryProp, FemArc, FemSeg, FemState};
use crate::mesh::{Hole, Marker, Point, Region, cpp_int_cast};

/// Parses the [bdryprops] section into `state.bdry_props`.
pub(super) fn parse_bdry_props(lines: &mut LineCursor, state: &mut FemState, trimmed: &str) {
    state.n_bdry_props = parse_int(&strip_key(trimmed)).unwrap_or(state.n_bdry_props);
    state
        .bdry_props
        .resize_with(state.n_bdry_props as usize, BdryProp::default);
    let mut seen = 0;
    while seen < state.n_bdry_props {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        if line.contains("<BdryName>") || line.contains("<bdryname>") {
            if let Some(equal) = line.find('=') {
                let value = line[equal + 1..]
                    .trim_matches(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n' | '"'));
                if !value.is_empty() {
                    state.bdry_props[seen as usize].name = value.to_string();
                }
            }
        }
        if line.contains("<BdryType>") || line.contains("<bdrytype>") {
            if let Some(equal) = line.find('=') {
                if let Some(value) = parse_int(&line[equal + 1..]) {
                    state.bdry_props[seen as usize].format = value;
                }
            }
        }
        if line.contains("<innerangle>") || line.contains("<InnerAngle>") {
            if let Some(equal) = line.find('=') {
                if let Some(value) = parse_double(&line[equal + 1..]) {
                    state.bdry_props[seen as usize].inner_angle = value;
                }
            }
        }
        if line.contains("<outerangle>") || line.contains("<OuterAngle>") {
            if let Some(equal) = line.find('=') {
                if let Some(value) = parse_double(&line[equal + 1..]) {
                    state.bdry_props[seen as usize].outer_angle = value;
                }
            }
        }
        if line.contains("<EndBdry>") || line.contains("<endbdry>") {
            seen += 1;
        }
    }
}

/// Skips a counted property section ([pointprops], [blockprops],
/// [circuitprops], [conductorprops]): `n` records, each closed by
/// either end tag.
pub(super) fn skip_prop_section(lines: &mut LineCursor, n: i32, end_tags: (&str, &str)) {
    let mut seen = 0;
    while seen < n {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        if line.contains(end_tags.0) || line.contains(end_tags.1) {
            seen += 1;
        }
    }
}

/// Parses the [numpoints] section into `pts`.
#[allow(unused_variables, unused_assignments)]
pub(super) fn parse_points(
    lines: &mut LineCursor,
    state: &FemState,
    pts: &mut Vec<Point>,
    trimmed: &str,
) {
    let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
    pts.resize(n as usize, Point::default());
    for i in 0..n as usize {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        let mut values = [0.0; 6];
        let got = parse_nums(&line, &mut values, 6);
        let mut bmark = 0;
        let mut group = 0;
        let mut conductor = 0;
        let mut pt_lfs = -1.0;
        if got > 0 {
            pts[i].x = values[0];
        }
        if got > 1 {
            pts[i].y = values[1];
        }
        if got > 2 {
            bmark = cpp_int_cast(values[2]);
        }
        if got > 3 {
            group = cpp_int_cast(values[3]);
        }
        if state.has_conductors {
            if got > 4 {
                conductor = cpp_int_cast(values[4]);
            }
            if got > 5 {
                pt_lfs = values[5];
            }
        } else if got > 4 {
            pt_lfs = values[4];
        }
        pts[i].id = i as i32;
        pts[i].marker = Marker::from_parts(bmark, conductor);
        if pt_lfs > 0.0 {
            pts[i].lfs = pt_lfs;
        }
    }
}

/// Parses the [numsegments] section into `state.fem_segs`.
#[allow(unused_variables, unused_assignments)]
pub(super) fn parse_segments(lines: &mut LineCursor, state: &mut FemState, trimmed: &str) {
    let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
    state.fem_segs.resize_with(n as usize, FemSeg::default);
    for i in 0..n as usize {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        let mut values = [0.0; 7];
        let got = parse_nums(&line, &mut values, 7);
        let mut bmark = 0;
        let mut hidden = 0;
        let mut group = 0;
        let mut conductor = 0;
        state.fem_segs[i].n0 = 0;
        state.fem_segs[i].n1 = 0;
        state.fem_segs[i].max_side_length = 0.0;
        if got > 0 {
            state.fem_segs[i].n0 = cpp_int_cast(values[0]);
        }
        if got > 1 {
            state.fem_segs[i].n1 = cpp_int_cast(values[1]);
        }
        if got > 2 {
            state.fem_segs[i].max_side_length = values[2];
        }
        if got > 3 {
            bmark = cpp_int_cast(values[3]);
        }
        if got > 4 {
            hidden = cpp_int_cast(values[4]);
        }
        if got > 5 {
            group = cpp_int_cast(values[5]);
        }
        if state.has_conductors && got > 6 {
            conductor = cpp_int_cast(values[6]);
        }
        state.fem_segs[i].marker = Marker::from_parts_negated(bmark, conductor);
    }
}

/// Parses the [numarcsegments] section into `state.arcs`.
#[allow(unused_variables, unused_assignments)]
pub(super) fn parse_arcs(lines: &mut LineCursor, state: &mut FemState, trimmed: &str) {
    let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
    state.arcs.resize_with(n as usize, FemArc::default);
    for i in 0..n as usize {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        let mut values = [0.0; 9];
        let got = parse_nums(&line, &mut values, 9);
        let mut bmark = 0;
        let mut hidden = 0;
        let mut group = 0;
        let mut conductor = 0;
        state.arcs[i].n0 = 0;
        state.arcs[i].n1 = 0;
        state.arcs[i].arc_length = 0.0;
        state.arcs[i].max_side_length = 0.0;
        if got > 0 {
            state.arcs[i].n0 = cpp_int_cast(values[0]);
        }
        if got > 1 {
            state.arcs[i].n1 = cpp_int_cast(values[1]);
        }
        if got > 2 {
            state.arcs[i].arc_length = values[2];
        }
        if got > 3 {
            state.arcs[i].max_side_length = values[3];
        }
        if got > 4 {
            bmark = cpp_int_cast(values[4]);
        }
        if got > 5 {
            hidden = cpp_int_cast(values[5]);
        }
        if got > 6 {
            group = cpp_int_cast(values[6]);
        }
        if state.has_conductors && got > 7 {
            conductor = cpp_int_cast(values[7]);
        }
        state.arcs[i].marker = Marker::from_parts_negated(bmark, conductor);
    }
}

/// Parses the [numholes] section into `holes`.
pub(super) fn parse_holes(lines: &mut LineCursor, holes: &mut Vec<Hole>, trimmed: &str) {
    let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
    for _ in 0..n {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        let mut values = [0.0; 2];
        let got = parse_nums(&line, &mut values, 2);
        let mut hole = Hole::default();
        if got > 0 {
            hole.x = values[0];
        }
        if got > 1 {
            hole.y = values[1];
        }
        holes.push(hole);
    }
}

/// Parses the [numblocklabels] section into `regions`.
#[allow(unused_variables, unused_assignments)]
pub(super) fn parse_block_labels(
    lines: &mut LineCursor,
    state: &mut FemState,
    regions: &mut Vec<Region>,
    trimmed: &str,
) {
    let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
    let mut k = 0;
    for _ in 0..n {
        let Some(next) = lines.getline() else {
            break;
        };
        let line = next;
        let mut values = [0.0; 9];
        let got = parse_nums(&line, &mut values, 9);
        let mut x = 0.0;
        let mut y = 0.0;
        let mut diam = -1.0;
        let mut mag_dir = 0.0;
        let mut block_type = 0;
        let mut circ_idx = 0;
        let mut group = 0;
        let mut turns = 1;
        let mut is_ext = 0;
        if got > 0 {
            x = values[0];
        }
        if got > 1 {
            y = values[1];
        }
        if got > 2 {
            block_type = cpp_int_cast(values[2]);
        }
        if got > 3 {
            diam = values[3];
        }
        if got > 4 {
            circ_idx = cpp_int_cast(values[4]);
        }
        if got > 5 {
            mag_dir = values[5];
        }
        if got > 6 {
            group = cpp_int_cast(values[6]);
        }
        if got > 7 {
            turns = cpp_int_cast(values[7]);
        }
        if got > 8 {
            is_ext = cpp_int_cast(values[8]);
        }
        let mut region = Region {
            x,
            y,
            attrib: (k + 1) as f64,
            max_area: -1.0,
        };
        if diam > 0.0 {
            region.max_area = std::f64::consts::PI * diam * diam / 4.0;
        }
        regions.push(region);
        if is_ext != 0 {
            state.ext_region_indices.push(regions.len() as i32 - 1);
        }
        k += 1;
    }
}
