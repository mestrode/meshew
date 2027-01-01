// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The FEMM reader's air-gap-element (AGE) machinery.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::FemState;
use crate::mesh::{AGEDef, Point, Segment, TangleError, cpp_int_cast, cpp_max};
use crate::number_format::defaultfloat6;
use crate::strtod_impl::strtod;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

fn cpp_lround(value: f64) -> i64 {
    let rounded = value.round();
    if !rounded.is_finite()
        || rounded < -9_223_372_036_854_775_808.0
        || rounded >= 9_223_372_036_854_775_808.0
    {
        i64::MIN
    } else {
        rounded as i64
    }
}

pub fn age_ring_problem(age: &AGEDef) -> String {
    let ni = age.inner_nodes.len();
    let no = age.outer_nodes.len();
    if ni < 1 || ni != no || age.n != ni as i32 {
        return format!("its inner and outer arcs carry different numbers of nodes ({ni} vs {no})");
    }
    if !(age.total_arc_length > 0.0) {
        return "it spans no angle".to_string();
    }
    let n = age.n;
    let dtta = age.total_arc_length / n as f64;
    let n0 = cpp_lround(360.0 / dtta);
    let n1 = cpp_lround(360.0 / age.total_arc_length);
    if n1 < 1 || n1.wrapping_mul(i64::from(n)) != n0 {
        return format!(
            "it spans {} degrees, which does not tile a full circle (360 / span must be a whole number of copies)",
            defaultfloat6(age.total_arc_length)
        );
    }
    String::new()
}

fn percent1e_round_trip(value: f64) -> f64 {
    let text = format!("{value:.1e}");
    strtod(text.as_bytes()).map_or(value, |(parsed, _)| parsed)
}

fn ring_mut(age: &mut AGEDef, outer: bool) -> &mut Vec<i32> {
    if outer {
        &mut age.outer_nodes
    } else {
        &mut age.inner_nodes
    }
}

fn dedup(nodes: &mut Vec<i32>) {
    if nodes.len() < 2 {
        return;
    }
    let mut out = Vec::with_capacity(nodes.len());
    out.push(nodes[0]);
    for i in 1..nodes.len() {
        if nodes[i] != nodes[i - 1] {
            out.push(nodes[i]);
        }
    }
    *nodes = out;
}

fn angle_sort(nodes: &mut [i32], pts: &[Point], cx: f64, cy: f64) {
    nodes.sort_by(|a, b| {
        let ang_a = (pts[*a as usize].y - cy).atan2(pts[*a as usize].x - cx);
        let ang_b = (pts[*b as usize].y - cy).atan2(pts[*b as usize].x - cx);
        ang_a.partial_cmp(&ang_b).unwrap_or(Ordering::Equal)
    });
}

#[derive(Default)]
pub(super) struct AGEInfo {
    bdry_idx: i32,
    total_arc_length: f64,
    total_arc_elements: i32,
    ri: f64,
    ro: f64,
    cx: f64,
    cy: f64,
    arc_indices: Vec<usize>,
}

/// Collects the air-gap-equation (AGE) arc info per periodic boundary property.
pub(super) fn build_age_info(state: &FemState, pts: &[Point]) -> BTreeMap<i32, AGEInfo> {
    let mut age_info_map: BTreeMap<i32, AGEInfo> = BTreeMap::new();
    for (i, arc) in state.arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= state.bdry_props.len() as i32 {
            continue;
        }
        let format = state.bdry_props[bdry_idx as usize].format;
        if format != state.fmt_periodic_age && format != state.fmt_antiperiod_age {
            continue;
        }
        let info = age_info_map.entry(bdry_idx).or_default();
        info.bdry_idx = bdry_idx;
        info.arc_indices.push(i);
        info.total_arc_length += arc.arc_length;
        info.total_arc_elements = info
            .total_arc_elements
            .wrapping_add(cpp_int_cast((arc.arc_length / arc.max_side_length).ceil()));

        let ax = pts[arc.n0 as usize].x;
        let ay = pts[arc.n0 as usize].y;
        let bx = pts[arc.n1 as usize].x;
        let by = pts[arc.n1 as usize].y;
        let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        if d > 1e-30 {
            let tta = arc.arc_length * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
            info.cx = ax + (d / 2.0) * tx + h * (-ty);
            info.cy = ay + (d / 2.0) * ty + h * tx;
            if info.ro == 0.0 {
                info.ri = radius;
                info.ro = radius;
            }
            if radius > info.ro {
                info.ro = radius;
            }
            if radius < info.ri {
                info.ri = radius;
            }
        }
    }
    age_info_map
}

/// Collects the arc indices belonging to any AGE boundary property.
pub(super) fn collect_age_arc_indices(age_info_map: &BTreeMap<i32, AGEInfo>) -> HashSet<usize> {
    let mut age_arc_indices = HashSet::new();
    for info in age_info_map.values() {
        for &ai in &info.arc_indices {
            age_arc_indices.insert(ai);
        }
    }
    age_arc_indices
}

/// Retunes the max_side_length of the arcs of each AGE property.
pub(super) fn tune_age_arcs(state: &mut FemState, age_info_map: &mut BTreeMap<i32, AGEInfo>) {
    for info in age_info_map.values_mut() {
        if info.total_arc_length <= 0.0 || info.arc_indices.len() < 2 {
            continue;
        }
        let mut my_max_side_length = info.total_arc_length / info.total_arc_elements as f64;
        info.total_arc_length /= 2.0;
        let alt_max_side_length =
            (360.0 / std::f64::consts::PI) * (info.ro - info.ri) / (info.ro + info.ri);
        if alt_max_side_length < my_max_side_length {
            my_max_side_length = alt_max_side_length;
        }
        my_max_side_length = percent1e_round_trip(my_max_side_length);
        for &ai in &info.arc_indices {
            state.arcs[ai].max_side_length = my_max_side_length;
        }
    }
}

/// Builds the AGE definitions into `age_defs`, validating concentricity,
/// radii and angle spans.
pub(super) fn build_age_defs(
    state: &FemState,
    age_info_map: &BTreeMap<i32, AGEInfo>,
    fem_arc_range: &[(i32, i32)],
    pts: &[Point],
    segs: &[Segment],
    age_defs: &mut Vec<AGEDef>,
) -> Result<(), TangleError> {
    for (bdry_idx, info) in age_info_map {
        if info.total_arc_length <= 0.0 || info.arc_indices.len() < 2 {
            continue;
        }
        let mid_r = (info.ri + info.ro) / 2.0;
        let mut age = AGEDef {
            name: state.bdry_props[*bdry_idx as usize].name.clone(),
            format: if state.bdry_props[*bdry_idx as usize].format == state.fmt_periodic_age {
                0
            } else {
                1
            },
            inner_angle: state.bdry_props[*bdry_idx as usize].inner_angle,
            outer_angle: state.bdry_props[*bdry_idx as usize].outer_angle,
            ri: info.ri,
            ro: info.ro,
            total_arc_length: info.total_arc_length,
            cx: info.cx,
            cy: info.cy,
            n: 0,
            inner_nodes: Vec::new(),
            outer_nodes: Vec::new(),
        };

        for &ai in &info.arc_indices {
            let (first_seg, n_chords) = fem_arc_range[ai];
            let ax = pts[state.arcs[ai].n0 as usize].x;
            let ay = pts[state.arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let is_outer = radius > mid_r;
            let ring = ring_mut(&mut age, is_outer);
            ring.push(segs[first_seg as usize].v0);
            for j in 0..n_chords {
                if j < n_chords - 1 {
                    ring.push(segs[(first_seg + j) as usize].v1);
                }
            }
        }

        age.inner_nodes.clear();
        age.outer_nodes.clear();
        for &ai in &info.arc_indices {
            let (first_seg, n_chords) = fem_arc_range[ai];
            let ax = pts[state.arcs[ai].n0 as usize].x;
            let ay = pts[state.arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let is_outer = radius > mid_r;
            let ring = ring_mut(&mut age, is_outer);
            ring.push(segs[first_seg as usize].v0);
            for j in 0..n_chords - 1 {
                ring.push(segs[(first_seg + j) as usize].v1);
            }
        }

        dedup(&mut age.inner_nodes);
        dedup(&mut age.outer_nodes);
        angle_sort(&mut age.inner_nodes, pts, info.cx, info.cy);
        angle_sort(&mut age.outer_nodes, pts, info.cx, info.cy);
        age.n = age.inner_nodes.len() as i32;

        let mut why: Option<&str> = None;
        let mut detail = String::new();
        let tol = 1e-6 * cpp_max(info.ro, 1e-300);
        let mut inner_span = 0.0;
        let mut outer_span = 0.0;
        for &ai in &info.arc_indices {
            let ax = pts[state.arcs[ai].n0 as usize].x;
            let ay = pts[state.arcs[ai].n0 as usize].y;
            let bx = pts[state.arcs[ai].n1 as usize].x;
            let by = pts[state.arcs[ai].n1 as usize].y;
            let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
            if d < 1e-30 {
                continue;
            }
            let tta = state.arcs[ai].arc_length * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
            let acx = ax + (d / 2.0) * tx + h * (-ty);
            let acy = ay + (d / 2.0) * ty + h * tx;
            if (acx - info.cx).hypot(acy - info.cy) > tol {
                why = Some("is assigned to arcs that are not concentric");
                detail = format!(
                    " (centres ({}, {}) and ({}, {}))",
                    defaultfloat6(acx),
                    defaultfloat6(acy),
                    defaultfloat6(info.cx),
                    defaultfloat6(info.cy)
                );
                break;
            }
            if (radius - info.ri).abs() > tol && (radius - info.ro).abs() > tol {
                why = Some("is assigned to arcs at more than two radii");
                detail = format!(
                    " ({}, {}, {})",
                    defaultfloat6(info.ri),
                    defaultfloat6(radius),
                    defaultfloat6(info.ro)
                );
                break;
            }
            if radius > mid_r {
                outer_span += state.arcs[ai].arc_length;
            } else {
                inner_span += state.arcs[ai].arc_length;
            }
        }
        if why.is_none() && (inner_span - outer_span).abs() > 1e-6 * cpp_max(inner_span, outer_span)
        {
            why = Some("has inner and outer arcs covering different angles");
            detail = format!(
                " ({} vs {} degrees)",
                defaultfloat6(inner_span),
                defaultfloat6(outer_span)
            );
        }
        let mut ring = String::new();
        if why.is_none() {
            ring = age_ring_problem(&age);
            if !ring.is_empty() {
                why = Some("cannot form a sliding band:");
            }
        }
        if let Some(reason) = why {
            return Err(TangleError::Parse(format!(
                "Error: air-gap boundary '{}' {}{}{}.\n{detail}",
                age.name,
                reason,
                if ring.is_empty() { "" } else { " " },
                ring
            )));
        }
        age_defs.push(age);
    }
    Ok(())
}
