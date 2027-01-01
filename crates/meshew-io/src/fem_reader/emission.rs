// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The FEMM reader's segment/arc emission, PBC pairing and region defaults.

use super::FemState;
use crate::mesh::{Marker, Point, Region, Segment, TangleError, cpp_int_cast, cpp_max, cpp_min};
use std::collections::{BTreeMap, HashSet};

fn set_lfs(point: &mut Point, value: f64) {
    point.lfs = if point.lfs > 0.0 {
        cpp_min(point.lfs, value)
    } else {
        value
    };
}

/// Validates that every segment and arc endpoint references a parsed point.
pub(super) fn validate_point_refs(state: &FemState, pts: &[Point]) -> Result<(), TangleError> {
    for (i, segment) in state.fem_segs.iter().enumerate() {
        for v in [segment.n0, segment.n1] {
            if v < 0 || v >= pts.len() as i32 {
                return Err(TangleError::Parse(format!(
                    "Error: segment {i} references point {v} but [NumPoints] = {}",
                    pts.len()
                )));
            }
        }
    }
    for (i, arc) in state.arcs.iter().enumerate() {
        for v in [arc.n0, arc.n1] {
            if v < 0 || v >= pts.len() as i32 {
                return Err(TangleError::Parse(format!(
                    "Error: arc segment {i} references point {v} but [NumPoints] = {}",
                    pts.len()
                )));
            }
        }
    }
    Ok(())
}

/// Applies the smart-mesh and max_side_length segment LFS passes to `pts`.
pub(super) fn apply_segment_lfs(state: &FemState, pts: &mut [Point]) {
    const LINEFRACTION: f64 = 100.0;
    if state.do_smart_mesh != 0 && !state.fem_segs.is_empty() {
        let mut total_len = 0.0;
        for segment in &state.fem_segs {
            let dx = pts[segment.n0 as usize].x - pts[segment.n1 as usize].x;
            let dy = pts[segment.n0 as usize].y - pts[segment.n1 as usize].y;
            total_len += (dx * dx + dy * dy).sqrt();
        }
        let d_l = (total_len / state.fem_segs.len() as f64) / LINEFRACTION;
        for segment in &state.fem_segs {
            set_lfs(&mut pts[segment.n0 as usize], d_l);
            set_lfs(&mut pts[segment.n1 as usize], d_l);
        }
    }

    for segment in &state.fem_segs {
        if segment.max_side_length > 0.0 {
            set_lfs(&mut pts[segment.n0 as usize], segment.max_side_length);
            set_lfs(&mut pts[segment.n1 as usize], segment.max_side_length);
        }
    }
}

/// Emits the FEM segments into `segs`, returning their (first, count) ranges.
pub(super) fn emit_fem_segments_and_ranges(
    state: &FemState,
    segs: &mut Vec<Segment>,
) -> Vec<(i32, i32)> {
    let mut fem_seg_range = vec![(0_i32, 0_i32); state.fem_segs.len()];
    for (i, segment) in state.fem_segs.iter().enumerate() {
        let seg_lfs = if segment.max_side_length > 0.0 {
            segment.max_side_length
        } else {
            -1.0
        };
        fem_seg_range[i] = (segs.len() as i32, 1);
        segs.push(Segment {
            v0: segment.n0,
            v1: segment.n1,
            marker: segment.marker,
            lfs: seg_lfs,
            ..Segment::default()
        });
    }
    fem_seg_range
}

/// Computes the chord-count overrides for paired periodic arc boundaries.
pub(super) fn build_arc_chord_overrides(state: &FemState) -> Vec<i32> {
    let mut arc_chord_override = vec![0_i32; state.arcs.len()];
    let mut per_arcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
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
        if format == state.fmt_periodic || format == state.fmt_antiperiodic {
            per_arcs.entry(bdry_idx).or_default().push(i);
        }
    }
    for indices in per_arcs.values() {
        if indices.len() != 2 {
            continue;
        }
        let first = &state.arcs[indices[0]];
        let mut k = cpp_int_cast((first.arc_length / first.max_side_length).ceil());
        if k < 1 {
            k = 1;
        }
        arc_chord_override[indices[1]] = k;
    }
    arc_chord_override
}

/// Discretizes the arcs into `pts`/`segs`, returning their (first, count) ranges.
pub(super) fn discretize_arcs_and_ranges(
    state: &FemState,
    pts: &mut Vec<Point>,
    segs: &mut Vec<Segment>,
    age_arc_indices: &HashSet<usize>,
    arc_chord_override: &[i32],
) -> Vec<(i32, i32)> {
    let mut fem_arc_range = vec![(0_i32, 0_i32); state.arcs.len()];
    for ai in 0..state.arcs.len() {
        let arc = &state.arcs[ai];
        let first_seg = segs.len() as i32;
        let is_age = age_arc_indices.contains(&ai);
        let ax = pts[arc.n0 as usize].x;
        let ay = pts[arc.n0 as usize].y;
        let bx = pts[arc.n1 as usize].x;
        let by = pts[arc.n1 as usize].y;
        let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        if d < 1e-30 {
            segs.push(Segment {
                v0: arc.n0,
                v1: arc.n1,
                marker: arc.marker,
                lfs: -1.0,
                pbc_type: -1,
                no_split: is_age,
                pbc_side: -1,
                pbc_partner: -1,
            });
            fem_arc_range[ai] = (first_seg, 1);
            continue;
        }

        let tta = arc.arc_length * std::f64::consts::PI / 180.0;
        let radius = d / (2.0 * (tta / 2.0).sin());
        let tx = (bx - ax) / d;
        let ty = (by - ay) / d;
        let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
        let cx = ax + (d / 2.0) * tx + h * (-ty);
        let cy = ay + (d / 2.0) * ty + h * tx;

        let mut k = cpp_int_cast((arc.arc_length / arc.max_side_length).ceil());
        if arc_chord_override[ai] > 0 {
            k = arc_chord_override[ai];
        }
        if k < 1 {
            k = 1;
        }
        if k == 1 {
            segs.push(Segment {
                v0: arc.n0,
                v1: arc.n1,
                marker: arc.marker,
                lfs: -1.0,
                pbc_type: -1,
                no_split: is_age,
                pbc_side: -1,
                pbc_partner: -1,
            });
        } else {
            let dtheta = arc.arc_length * std::f64::consts::PI / (180.0 * k as f64);
            let cos_d = dtheta.cos();
            let sin_d = dtheta.sin();
            let mut px = ax;
            let mut py = ay;
            let mut prev_idx = arc.n0;
            for j in 0..k {
                let dx = px - cx;
                let dy = py - cy;
                px = cx + dx * cos_d - dy * sin_d;
                py = cy + dx * sin_d + dy * cos_d;
                if j < k - 1 {
                    let new_idx = pts.len() as i32;
                    pts.push(Point {
                        x: px,
                        y: py,
                        id: new_idx,
                        marker: Marker::ZERO,
                        attribs: Vec::new(),
                        lfs: -1.0,
                    });
                    segs.push(Segment {
                        v0: prev_idx,
                        v1: new_idx,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: is_age,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                    prev_idx = new_idx;
                } else {
                    segs.push(Segment {
                        v0: prev_idx,
                        v1: arc.n1,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: is_age,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                }
            }
        }
        if is_age {
            pts[arc.n0 as usize].lfs = -1.0;
            pts[arc.n1 as usize].lfs = -1.0;
        }
        fem_arc_range[ai] = (first_seg, segs.len() as i32 - first_seg);
    }
    fem_arc_range
}

/// Pairs the segments and arcs of periodic boundary properties, setting
/// the PBC fields on the emitted segments.
pub(super) fn pair_periodic_boundaries(
    state: &FemState,
    fem_seg_range: &[(i32, i32)],
    fem_arc_range: &[(i32, i32)],
    segs: &mut [Segment],
) -> Result<(), TangleError> {
    let mut pbc_fem_segs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let mut pbc_fem_arcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, segment) in state.fem_segs.iter().enumerate() {
        let bmark = segment.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= state.bdry_props.len() as i32 {
            continue;
        }
        let format = state.bdry_props[bdry_idx as usize].format;
        if format == state.fmt_periodic || format == state.fmt_antiperiodic {
            pbc_fem_segs.entry(bdry_idx).or_default().push(i);
        }
    }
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
        if format == state.fmt_periodic || format == state.fmt_antiperiodic {
            pbc_fem_arcs.entry(bdry_idx).or_default().push(i);
        }
    }

    for (bdry_idx, indices) in &pbc_fem_segs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} segments; it must be on exactly two, one per side.",
                state.bdry_props[*bdry_idx as usize].name,
                indices.len()
            )));
        }
        let type_ = if state.bdry_props[*bdry_idx as usize].format == state.fmt_periodic {
            0
        } else {
            1
        };
        let (s0, n0) = fem_seg_range[indices[0]];
        let (s1, n1) = fem_seg_range[indices[1]];
        if n0 != 1 || n1 != 1 {
            continue;
        }
        segs[s0 as usize].pbc_type = type_;
        segs[s0 as usize].pbc_side = 0;
        segs[s1 as usize].pbc_type = type_;
        segs[s1 as usize].pbc_side = 1;
    }

    for (bdry_idx, indices) in &pbc_fem_arcs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} arcs; it must be on exactly two, one per side.",
                state.bdry_props[*bdry_idx as usize].name,
                indices.len()
            )));
        }
        let type_ = if state.bdry_props[*bdry_idx as usize].format == state.fmt_periodic {
            0
        } else {
            1
        };
        let (s0, n0) = fem_arc_range[indices[0]];
        let (s1, n1) = fem_arc_range[indices[1]];
        if n0 != n1 {
            return Err(TangleError::Parse(format!(
                "Error: the two arcs of periodic boundary '{}' are divided into different numbers of segments ({n0} vs {n1}), so they cannot be paired.",
                state.bdry_props[*bdry_idx as usize].name
            )));
        }
        for j in 0..n0 {
            segs[(s0 + j) as usize].pbc_type = type_;
            segs[(s0 + j) as usize].pbc_side = 0;
            segs[(s1 + j) as usize].pbc_type = type_;
            segs[(s1 + j) as usize].pbc_side = 1;
        }
    }
    Ok(())
}

/// Applies the bounding-box default max_area to `regions`.
pub(super) fn apply_default_region_area(state: &FemState, regions: &mut [Region], pts: &[Point]) {
    const BBOXFRACTION: f64 = 100.0;
    if !pts.is_empty() {
        let mut min_x = pts[0].x;
        let mut max_x = min_x;
        let mut min_y = pts[0].y;
        let mut max_y = min_y;
        for point in pts.iter() {
            min_x = cpp_min(min_x, point.x);
            max_x = cpp_max(max_x, point.x);
            min_y = cpp_min(min_y, point.y);
            max_y = cpp_max(max_y, point.y);
        }
        let diag_len =
            ((max_x - min_x) * (max_x - min_x) + (max_y - min_y) * (max_y - min_y)).sqrt();
        let default_area = if state.do_smart_mesh != 0 {
            (diag_len / BBOXFRACTION).powf(2.0)
        } else {
            diag_len * diag_len
        };
        for region in regions.iter_mut() {
            if region.max_area <= 0.0 || region.max_area > default_area {
                region.max_area = default_area;
            }
        }
    }
}
