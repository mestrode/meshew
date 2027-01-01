// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Constrained Delaunay enforcement transliterated from `tangle.cpp`.
#![allow(unused_assignments)]
// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(
    clippy::needless_range_loop,
    clippy::needless_bool,
    clippy::neg_cmp_op_on_partial_ord
)]

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::cpp_sort::cpp_sort_by;
use crate::delaunay::build_delaunay;
use crate::geometry::{EPS_SCALE, PipelineState};
use crate::insertion::insert_point_lawson;
use crate::predicates::orient2d;
use crate::v2t::V2t;
use meshew_io::geometry::edge_key;
use meshew_io::mesh::{Mesh, Options, Point, Segment, cpp_max, cpp_min};
use meshew_io::number_format::defaultfloat6;

fn ear_clip(mesh: &Mesh, poly: &[i32]) -> Vec<[i32; 3]> {
    let mut result = vec![];
    let mut p = poly.to_vec();
    while p.len() > 3 {
        let mut clipped = false;
        let n = p.len() as i32;
        for i in 0..n as usize {
            let prev = p[(i + n as usize - 1) % n as usize];
            let cur = p[i];
            let next = p[(i + 1) % n as usize];
            if orient2d(
                &mesh.vertices[prev as usize],
                &mesh.vertices[cur as usize],
                &mesh.vertices[next as usize],
            ) <= 0.0
            {
                continue;
            }
            let mut blocked = false;
            for k in 0..n as usize {
                if blocked {
                    break;
                }
                if k == (i + n as usize - 1) % n as usize || k == i || k == (i + 1) % n as usize {
                    continue;
                }
                let vi = p[k];
                if orient2d(
                    &mesh.vertices[prev as usize],
                    &mesh.vertices[cur as usize],
                    &mesh.vertices[vi as usize],
                ) > 0.0
                    && orient2d(
                        &mesh.vertices[cur as usize],
                        &mesh.vertices[next as usize],
                        &mesh.vertices[vi as usize],
                    ) > 0.0
                    && orient2d(
                        &mesh.vertices[next as usize],
                        &mesh.vertices[prev as usize],
                        &mesh.vertices[vi as usize],
                    ) >= 0.0
                {
                    blocked = true;
                }
            }
            if blocked {
                continue;
            }
            result.push([prev, cur, next]);
            p.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if p.len() == 3 {
        let o = orient2d(
            &mesh.vertices[p[0] as usize],
            &mesh.vertices[p[1] as usize],
            &mesh.vertices[p[2] as usize],
        );
        if o > 0.0 {
            result.push([p[0], p[1], p[2]]);
        } else if o < 0.0 {
            result.push([p[0], p[2], p[1]]);
        }
    }
    result
}

fn lower_bound(values: &[f64], value: f64) -> usize {
    let mut first = 0;
    let mut last = values.len();
    while first < last {
        let mid = first + (last - first) / 2;
        if values[mid] < value {
            first = mid + 1;
        } else {
            last = mid;
        }
    }
    first
}

fn upper_bound(values: &[f64], value: f64) -> usize {
    let mut first = 0;
    let mut last = values.len();
    while first < last {
        let mid = first + (last - first) / 2;
        if value < values[mid] {
            last = mid;
        } else {
            first = mid + 1;
        }
    }
    first
}

fn segs_cross(mesh: &Mesh, v1: i32, v2: i32, v3: i32, v4: i32) -> bool {
    let d1 = orient2d(
        &mesh.vertices[v1 as usize],
        &mesh.vertices[v2 as usize],
        &mesh.vertices[v3 as usize],
    );
    let d2 = orient2d(
        &mesh.vertices[v1 as usize],
        &mesh.vertices[v2 as usize],
        &mesh.vertices[v4 as usize],
    );
    if d1 * d2 >= 0.0 {
        return false;
    }
    let d3 = orient2d(
        &mesh.vertices[v3 as usize],
        &mesh.vertices[v4 as usize],
        &mesh.vertices[v1 as usize],
    );
    let d4 = orient2d(
        &mesh.vertices[v3 as usize],
        &mesh.vertices[v4 as usize],
        &mesh.vertices[v2 as usize],
    );
    if d3 * d4 >= 0.0 {
        return false;
    }
    true
}

fn consider(
    mesh: &Mesh,
    su: i32,
    sv: i32,
    ti: i32,
    crossed_set: &mut BTreeSet<i32>,
    stk: &mut Vec<i32>,
) {
    if ti < 0 {
        return;
    }
    let t = &mesh.triangles[ti as usize];
    if t.v[0] < 0 || crossed_set.contains(&ti) {
        return;
    }
    for j in 0..3 {
        if segs_cross(mesh, su, sv, t.v[j], t.v[(j + 1) % 3]) {
            crossed_set.insert(ti);
            stk.push(ti);
            return;
        }
    }
}

#[derive(Clone, Copy)]
struct BndEdge {
    v0: i32,
    v1: i32,
    outer_tri: i32,
}

#[doc(hidden)]
pub fn enforce_constraints(mesh: &mut Mesh, quiet: bool, state: &PipelineState) -> i32 {
    if mesh.segments.is_empty() {
        return 0;
    }

    let mut v2t = V2t::build(mesh);

    {
        let mut xorder: Vec<i32> = (0..mesh.vertices.len() as i32).collect();
        cpp_sort_by(&mut xorder, |a, b| {
            mesh.vertices[*a as usize].x < mesh.vertices[*b as usize].x
        });
        let mut xsorted = vec![0.0; xorder.len()];
        for i in 0..xorder.len() {
            xsorted[i] = mesh.vertices[xorder[i] as usize].x;
        }

        let mut new_segs: Vec<Segment> = vec![];
        for seg in &mesh.segments {
            let su = seg.v0;
            let sv = seg.v1;
            let sx = mesh.vertices[su as usize].x;
            let sy = mesh.vertices[su as usize].y;
            let dx = mesh.vertices[sv as usize].x - sx;
            let dy = mesh.vertices[sv as usize].y - sy;
            let len2 = dx * dx + dy * dy;
            if len2 < state.eps * state.eps {
                new_segs.push(seg.clone());
                continue;
            }
            let eps2len2 = state.eps * state.eps * len2;
            let bxlo = cpp_min(sx, sx + dx) - state.eps;
            let bxhi = cpp_max(sx, sx + dx) + state.eps;
            let bylo = cpp_min(sy, sy + dy) - state.eps;
            let byhi = cpp_max(sy, sy + dy) + state.eps;
            let ilo = lower_bound(&xsorted, bxlo) as i32;
            let ihi = upper_bound(&xsorted, bxhi) as i32;
            let mut on_seg: Vec<(f64, i32)> = vec![];
            for ii in ilo..ihi {
                let i = xorder[ii as usize];
                if i == su || i == sv {
                    continue;
                }
                let vy = mesh.vertices[i as usize].y;
                if vy < bylo || vy > byhi {
                    continue;
                }
                let px = mesh.vertices[i as usize].x - sx;
                let py = vy - sy;
                let cross = dx * py - dy * px;
                if cross * cross > eps2len2 {
                    continue;
                }
                let t = (dx * px + dy * py) / len2;
                if t <= EPS_SCALE || t >= 1.0 - EPS_SCALE {
                    continue;
                }
                on_seg.push((t, i));
            }
            if on_seg.is_empty() {
                new_segs.push(seg.clone());
            } else {
                cpp_sort_by(&mut on_seg, |a, b| a.0 < b.0 || (!(b.0 < a.0) && a.1 < b.1));
                let mut prev = su;
                for &(_t, vi) in &on_seg {
                    new_segs.push(Segment {
                        v0: prev,
                        v1: vi,
                        marker: seg.marker,
                        lfs: seg.lfs,
                        pbc_type: seg.pbc_type,
                        no_split: seg.no_split,
                        pbc_side: seg.pbc_side,
                        pbc_partner: -1,
                    });
                    prev = vi;
                }
                new_segs.push(Segment {
                    v0: prev,
                    v1: sv,
                    marker: seg.marker,
                    lfs: seg.lfs,
                    pbc_type: seg.pbc_type,
                    no_split: seg.no_split,
                    pbc_side: seg.pbc_side,
                    pbc_partner: -1,
                });
            }
        }
        if new_segs.len() != mesh.segments.len() {
            if !quiet {
                eprintln!(
                    "  Split {} segments into {} sub-segments (collinear vertices)",
                    mesh.segments.len(),
                    new_segs.len()
                );
            }
            mesh.segments = new_segs;
        }
    }

    {
        mesh.rebuild_adjacency();
        v2t = V2t::build(mesh);
        let seg_set = mesh.segment_edge_set();
        let mut any_fixed = true;
        let mut flip_passes = 2 * mesh.segments.len() as i32 + 16;
        while any_fixed && {
            let old = flip_passes;
            flip_passes -= 1;
            old > 0
        } {
            any_fixed = false;
            'nextSeg: for seg in &mesh.segments {
                let su2 = seg.v0;
                let sv2 = seg.v1;
                if v2t.has_edge(mesh, su2, sv2) {
                    continue;
                }
                let su_tris = v2t.tris_at(su2 as usize).to_vec();
                for &ti in &su_tris {
                    if v2t.has_edge(mesh, su2, sv2) {
                        break;
                    }
                    if mesh.triangles[ti as usize].v[0] < 0 {
                        continue;
                    }
                    for j in 0..3 {
                        let nb = mesh.triangles[ti as usize].neighbors[j];
                        if nb < 0 {
                            continue;
                        }
                        let has_sv = mesh.triangles[nb as usize].v.contains(&sv2);
                        if !has_sv {
                            continue;
                        }
                        let tv = mesh.triangles[ti as usize].v;
                        let tnv = mesh.triangles[nb as usize].v;
                        let a = tv[j];
                        let b = tv[(j + 1) % 3];
                        if a == su2 || b == su2 || a == sv2 || b == sv2 {
                            continue;
                        }
                        if seg_set.contains(&edge_key(a, b)) {
                            continue;
                        }
                        let p = su2;
                        let q = sv2;
                        let o1 = orient2d(
                            &mesh.vertices[p as usize],
                            &mesh.vertices[a as usize],
                            &mesh.vertices[q as usize],
                        );
                        let o2 = orient2d(
                            &mesh.vertices[p as usize],
                            &mesh.vertices[q as usize],
                            &mesh.vertices[b as usize],
                        );
                        if o1 < 0.0 || o2 < 0.0 {
                            continue;
                        }
                        let mut n_pa = -1;
                        let mut n_bp = -1;
                        for k in 0..3 {
                            let e0 = tv[k];
                            let e1 = tv[(k + 1) % 3];
                            if (e0 == p && e1 == a) || (e0 == a && e1 == p) {
                                n_pa = mesh.triangles[ti as usize].neighbors[k];
                            }
                            if (e0 == b && e1 == p) || (e0 == p && e1 == b) {
                                n_bp = mesh.triangles[ti as usize].neighbors[k];
                            }
                        }
                        let mut n_aq = -1;
                        let mut n_qb = -1;
                        for k in 0..3 {
                            let e0 = tnv[k];
                            let e1 = tnv[(k + 1) % 3];
                            if (e0 == a && e1 == q) || (e0 == q && e1 == a) {
                                n_aq = mesh.triangles[nb as usize].neighbors[k];
                            }
                            if (e0 == q && e1 == b) || (e0 == b && e1 == q) {
                                n_qb = mesh.triangles[nb as usize].neighbors[k];
                            }
                        }
                        let o_vti = tv;
                        let o_vnb = tnv;
                        mesh.triangles[ti as usize].v = [p, a, q];
                        mesh.triangles[ti as usize].neighbors = [n_pa, n_aq, nb];
                        mesh.triangles[nb as usize].v = [p, q, b];
                        mesh.triangles[nb as usize].neighbors = [ti, n_qb, n_bp];
                        if n_aq >= 0 {
                            for k in 0..3 {
                                if mesh.triangles[n_aq as usize].neighbors[k] == nb {
                                    mesh.triangles[n_aq as usize].neighbors[k] = ti;
                                    break;
                                }
                            }
                        }
                        if n_bp >= 0 {
                            for k in 0..3 {
                                if mesh.triangles[n_bp as usize].neighbors[k] == ti {
                                    mesh.triangles[n_bp as usize].neighbors[k] = nb;
                                    break;
                                }
                            }
                        }
                        v2t.drop(ti, &o_vti);
                        v2t.drop(nb, &o_vnb);
                        v2t.add_current(mesh, ti);
                        v2t.add_current(mesh, nb);
                        any_fixed = true;
                        continue 'nextSeg;
                    }
                }
            }
        }
    }

    for seg in &mesh.segments {
        let su = seg.v0;
        let sv = seg.v1;
        if v2t.has_edge(mesh, su, sv) {
            continue;
        }

        let mut crossed_set: BTreeSet<i32> = BTreeSet::new();
        {
            let mut stk: Vec<i32> = vec![];
            for vi in [su, sv] {
                for &ti in v2t.tris_at(vi as usize) {
                    consider(mesh, su, sv, ti, &mut crossed_set, &mut stk);
                }
            }
            while let Some(ti) = stk.pop() {
                let t = &mesh.triangles[ti as usize];
                for j in 0..3 {
                    consider(mesh, su, sv, t.neighbors[j], &mut crossed_set, &mut stk);
                }
            }
        }
        for vi in [su, sv] {
            for &ti in v2t.tris_at(vi as usize) {
                let t = &mesh.triangles[ti as usize];
                if t.v[0] < 0 {
                    continue;
                }
                for j in 0..3 {
                    if crossed_set.contains(&t.neighbors[j]) {
                        for k in 0..3 {
                            let a = t.v[k];
                            let b = t.v[(k + 1) % 3];
                            if segs_cross(mesh, su, sv, a, b) {
                                crossed_set.insert(ti);
                                break;
                            }
                        }
                        break;
                    }
                }
            }
        }

        if !crossed_set.is_empty() {
            let mut bnd_edges: Vec<BndEdge> = vec![];
            for &ti in &crossed_set {
                let t = &mesh.triangles[ti as usize];
                for j in 0..3 {
                    let nb = t.neighbors[j];
                    if nb < 0 || !crossed_set.contains(&nb) {
                        bnd_edges.push(BndEdge {
                            v0: t.v[j],
                            v1: t.v[(j + 1) % 3],
                            outer_tri: nb,
                        });
                    }
                }
            }

            let mut adj_map: BTreeMap<i32, Vec<(i32, i32)>> = BTreeMap::new();
            for i in 0..bnd_edges.len() {
                adj_map
                    .entry(bnd_edges[i].v0)
                    .or_default()
                    .push((bnd_edges[i].v1, i as i32));
            }
            for (&v, edges) in adj_map.iter_mut() {
                if edges.len() > 1 {
                    cpp_sort_by(edges, |a, b| {
                        let ax = mesh.vertices[a.0 as usize].x - mesh.vertices[v as usize].x;
                        let ay = mesh.vertices[a.0 as usize].y - mesh.vertices[v as usize].y;
                        let bx = mesh.vertices[b.0 as usize].x - mesh.vertices[v as usize].x;
                        let by = mesh.vertices[b.0 as usize].y - mesh.vertices[v as usize].y;
                        let aa = ay.atan2(ax);
                        let ba = by.atan2(bx);
                        if aa != ba { aa < ba } else { a.0 < b.0 }
                    });
                }
            }

            let mut poly: Vec<i32> = vec![];
            let mut used_edges: HashSet<i32> = HashSet::new();
            let start_v = bnd_edges[0].v0;
            let mut cur_v = start_v;
            let mut prev_v = -1;
            let mut chain_ok = true;
            for _iter in 0..bnd_edges.len() as i32 + 1 {
                poly.push(cur_v);
                let outs = adj_map.entry(cur_v).or_default().clone();
                let mut best_idx = -1;
                if outs.len() == 1 && !used_edges.contains(&outs[0].1) {
                    best_idx = 0;
                } else if prev_v >= 0 {
                    let in_dx = mesh.vertices[cur_v as usize].x - mesh.vertices[prev_v as usize].x;
                    let in_dy = mesh.vertices[cur_v as usize].y - mesh.vertices[prev_v as usize].y;
                    let in_angle = in_dy.atan2(in_dx);
                    let mut best_turn = 1e30;
                    for k in 0..outs.len() {
                        if used_edges.contains(&outs[k].1) {
                            continue;
                        }
                        let ox =
                            mesh.vertices[outs[k].0 as usize].x - mesh.vertices[cur_v as usize].x;
                        let oy =
                            mesh.vertices[outs[k].0 as usize].y - mesh.vertices[cur_v as usize].y;
                        let out_angle = oy.atan2(ox);
                        let mut turn = out_angle - in_angle;
                        while turn <= 0.0 {
                            turn += 2.0 * std::f64::consts::PI;
                        }
                        if turn < best_turn
                            || (turn == best_turn
                                && best_idx >= 0
                                && outs[k].0 < outs[best_idx as usize].0)
                        {
                            best_turn = turn;
                            best_idx = k as i32;
                        }
                    }
                } else {
                    for k in 0..outs.len() {
                        if !used_edges.contains(&outs[k].1) {
                            best_idx = k as i32;
                            break;
                        }
                    }
                }
                if best_idx < 0 {
                    chain_ok = false;
                    break;
                }
                used_edges.insert(outs[best_idx as usize].1);
                prev_v = cur_v;
                cur_v = outs[best_idx as usize].0;
                if cur_v == start_v && poly.len() > 2 {
                    break;
                }
            }
            if poly.len() >= 3 && cur_v != start_v {
                chain_ok = false;
            }

            let mut new_tris: Vec<[i32; 3]> = vec![];
            if chain_ok && poly.len() >= 3 {
                let mut su_idx = -1;
                let mut sv_idx = -1;
                for i in 0..poly.len() {
                    if poly[i] == su {
                        su_idx = i as i32;
                    }
                    if poly[i] == sv {
                        sv_idx = i as i32;
                    }
                }
                if su_idx >= 0 && sv_idx >= 0 {
                    let n = poly.len() as i32;
                    let mut poly1 = vec![];
                    let mut poly2 = vec![];
                    let mut i = su_idx;
                    loop {
                        poly1.push(poly[i as usize]);
                        if i == sv_idx {
                            break;
                        }
                        i = (i + 1) % n;
                    }
                    let mut i = sv_idx;
                    loop {
                        poly2.push(poly[i as usize]);
                        if i == su_idx {
                            break;
                        }
                        i = (i + 1) % n;
                    }
                    let t1 = ear_clip(mesh, &poly1);
                    let t2 = ear_clip(mesh, &poly2);
                    if t1.len() as i32 == (poly1.len() as i32 - 2).max(0)
                        && t2.len() as i32 == (poly2.len() as i32 - 2).max(0)
                    {
                        new_tris.extend(t1);
                        new_tris.extend(t2);
                    }
                } else {
                    let tt = ear_clip(mesh, &poly);
                    if tt.len() as i32 == (poly.len() as i32 - 2).max(0) {
                        new_tris = tt;
                    }
                }
            }

            if !new_tris.is_empty() {
                let on_poly: HashSet<i32> = poly.iter().copied().collect();
                let mut enclosed: BTreeSet<i32> = BTreeSet::new();
                for &ti in &crossed_set {
                    for j in 0..3 {
                        let v = mesh.triangles[ti as usize].v[j];
                        if !on_poly.contains(&v) {
                            enclosed.insert(v);
                        }
                    }
                }
                'enclosed: for v in enclosed {
                    let mut placed = false;
                    let mut k = 0usize;
                    while k < new_tris.len() && !placed {
                        let a = new_tris[k][0];
                        let b = new_tris[k][1];
                        let c = new_tris[k][2];
                        let o = [
                            orient2d(
                                &mesh.vertices[a as usize],
                                &mesh.vertices[b as usize],
                                &mesh.vertices[v as usize],
                            ),
                            orient2d(
                                &mesh.vertices[b as usize],
                                &mesh.vertices[c as usize],
                                &mesh.vertices[v as usize],
                            ),
                            orient2d(
                                &mesh.vertices[c as usize],
                                &mesh.vertices[a as usize],
                                &mesh.vertices[v as usize],
                            ),
                        ];
                        if o[0] < 0.0 || o[1] < 0.0 || o[2] < 0.0 {
                            k += 1;
                            continue;
                        }
                        let nz = i32::from(o[0] == 0.0)
                            + i32::from(o[1] == 0.0)
                            + i32::from(o[2] == 0.0);
                        if nz == 0 {
                            new_tris[k] = [a, b, v];
                            new_tris.push([b, c, v]);
                            new_tris.push([c, a, v]);
                            placed = true;
                        } else if nz == 1 {
                            let (e0, e1, ap) = if o[0] == 0.0 {
                                (a, b, c)
                            } else if o[1] == 0.0 {
                                (b, c, a)
                            } else {
                                (c, a, b)
                            };
                            if (e0 == su && e1 == sv) || (e0 == sv && e1 == su) {
                                break;
                            }
                            let mut k2 = -1;
                            let mut ap2 = -1;
                            for m in 0..new_tris.len() {
                                if k2 >= 0 {
                                    break;
                                }
                                if m == k {
                                    continue;
                                }
                                for j in 0..3 {
                                    if new_tris[m][j] == e1 && new_tris[m][(j + 1) % 3] == e0 {
                                        k2 = m as i32;
                                        ap2 = new_tris[m][(j + 2) % 3];
                                        break;
                                    }
                                }
                            }
                            if k2 < 0 {
                                break;
                            }
                            new_tris[k] = [e0, v, ap];
                            new_tris[k2 as usize] = [e1, v, ap2];
                            new_tris.push([v, e1, ap]);
                            new_tris.push([v, e0, ap2]);
                            placed = true;
                        } else {
                            break;
                        }
                    }
                    if !placed {
                        new_tris.clear();
                        break 'enclosed;
                    }
                }
            }

            if !new_tris.is_empty() {
                let mut crossed_vec: Vec<i32> = crossed_set.iter().copied().collect();
                cpp_sort_by(&mut crossed_vec, |a, b| a < b);
                let mut old_crossed_v2 = Vec::with_capacity(crossed_vec.len());
                for &ct in &crossed_vec {
                    old_crossed_v2.push(mesh.triangles[ct as usize].v);
                }
                let total_new = new_tris.len() as i32;
                let total_old = crossed_vec.len() as i32;
                let mut slots = vec![];
                for i in 0..total_old.min(total_new) {
                    slots.push(crossed_vec[i as usize]);
                }
                while slots.len() < total_new as usize {
                    slots.push(mesh.triangles.len() as i32);
                    mesh.triangles.push(crate::delaunay::dead_triangle());
                }
                for i in total_new..total_old {
                    mesh.triangles[crossed_vec[i as usize] as usize].v = [-1, -1, -1];
                    mesh.triangles[crossed_vec[i as usize] as usize].neighbors = [-1, -1, -1];
                }
                for i in 0..total_new as usize {
                    let s = slots[i] as usize;
                    mesh.triangles[s].v = new_tris[i];
                    mesh.triangles[s].neighbors = [-1, -1, -1];
                }

                let mut edge_map2: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
                for i in 0..total_new as usize {
                    let s = slots[i] as usize;
                    for j in 0..3 {
                        let tv = mesh.triangles[s].v;
                        let key = edge_key(tv[j], tv[(j + 1) % 3]);
                        if let Some((os, oe)) = edge_map2.remove(&key) {
                            mesh.triangles[s].neighbors[j] = os;
                            mesh.triangles[os as usize].neighbors[oe as usize] = s as i32;
                        } else {
                            edge_map2.insert(key, (s as i32, j as i32));
                        }
                    }
                }

                for be in &bnd_edges {
                    let key = edge_key(be.v0, be.v1);
                    if let Some(&(s, j)) = edge_map2.get(&key) {
                        mesh.triangles[s as usize].neighbors[j as usize] = be.outer_tri;
                        if be.outer_tri >= 0 {
                            for k in 0..3 {
                                let ot = &mut mesh.triangles[be.outer_tri as usize];
                                if crossed_set.contains(&ot.neighbors[k]) {
                                    let e0 = ot.v[k];
                                    let e1 = ot.v[(k + 1) % 3];
                                    if edge_key(e0, e1) == key {
                                        ot.neighbors[k] = s;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }

                for i in 0..crossed_vec.len() {
                    v2t.drop(crossed_vec[i], &old_crossed_v2[i]);
                }
                for i in 0..total_new {
                    v2t.add_current(mesh, slots[i as usize]);
                }
            }
        }
    }

    let mut miss = 0;
    v2t = V2t::build(mesh);
    for s in &mesh.segments {
        if !v2t.has_edge(mesh, s.v0, s.v1) {
            miss += 1;
            if !quiet {
                let v0p = &mesh.vertices[s.v0 as usize];
                let v1p = &mesh.vertices[s.v1 as usize];
                eprintln!(
                    "  UNENFORCED: v{} ({},{})->v{} ({},{}) len={}",
                    s.v0,
                    defaultfloat6(v0p.x),
                    defaultfloat6(v0p.y),
                    s.v1,
                    defaultfloat6(v1p.x),
                    defaultfloat6(v1p.y),
                    defaultfloat6(
                        ((v1p.x - v0p.x) * (v1p.x - v0p.x) + (v1p.y - v0p.y) * (v1p.y - v0p.y))
                            .sqrt(),
                    )
                );
            }
        }
    }
    if !quiet && miss > 0 {
        eprintln!(
            "Warning: {} of {} segments could not be enforced.",
            miss,
            mesh.segments.len()
        );
    }
    miss
}

pub(crate) fn split_unenforced_segments(
    mesh: &mut Mesh,
    opts: &Options,
    miss: &mut i32,
    state: &mut PipelineState,
) {
    for _split_round in 0..10 {
        if *miss <= 0 {
            break;
        }
        let v2t = V2t::build(mesh);
        let mut to_split = Vec::new();
        for i in 0..mesh.segments.len() {
            if v2t.has_edge(mesh, mesh.segments[i].v0, mesh.segments[i].v1) {
                continue;
            }
            to_split.push(i);
        }
        if to_split.is_empty() {
            break;
        }

        let mut seg_edges = mesh.segment_edge_set();
        let mut full_rebuild = false;
        let mut ins_affected = Vec::new();
        for ii in (0..to_split.len()).rev() {
            let si = to_split[ii];
            let seg = mesh.segments[si].clone();
            let mx = (mesh.vertices[seg.v0 as usize].x + mesh.vertices[seg.v1 as usize].x) / 2.0;
            let my = (mesh.vertices[seg.v0 as usize].y + mesh.vertices[seg.v1 as usize].y) / 2.0;
            let bm = mesh.vertices[seg.v0 as usize]
                .marker
                .max(mesh.vertices[seg.v1 as usize].marker);
            let mut mid_idx = -1;
            if !full_rebuild {
                let mid = Point {
                    x: mx,
                    y: my,
                    id: mesh.vertices.len() as i32,
                    marker: bm,
                    attribs: vec![],
                    lfs: -1.0,
                };
                ins_affected.clear();
                mid_idx = insert_point_lawson(
                    mesh,
                    &mid,
                    -1,
                    &seg_edges,
                    &mut ins_affected,
                    None,
                    0.0,
                    state,
                );
            }
            if mid_idx < 0 {
                full_rebuild = true;
                mid_idx = mesh.vertices.len() as i32;
                mesh.vertices.push(Point {
                    x: mx,
                    y: my,
                    id: mid_idx,
                    marker: bm,
                    attribs: vec![],
                    lfs: -1.0,
                });
            }
            let v0 = seg.v0;
            let v1 = seg.v1;
            let mk = seg.marker;
            let slfs = seg.lfs;
            let spt = seg.pbc_type;
            let sps = seg.pbc_side;
            mesh.segments[si] = Segment {
                v0,
                v1: mid_idx,
                marker: mk,
                lfs: slfs,
                pbc_type: spt,
                no_split: false,
                pbc_side: sps,
                pbc_partner: -1,
            };
            mesh.segments.insert(
                si + 1,
                Segment {
                    v0: mid_idx,
                    v1,
                    marker: mk,
                    lfs: slfs,
                    pbc_type: spt,
                    no_split: false,
                    pbc_side: sps,
                    pbc_partner: -1,
                },
            );
            seg_edges.remove(&edge_key(v0, v1));
            seg_edges.insert(edge_key(v0, mid_idx));
            seg_edges.insert(edge_key(mid_idx, v1));
        }
        if !opts.quiet {
            eprintln!(
                "  Split {} unenforced segments, {}",
                to_split.len(),
                if full_rebuild {
                    "rebuilding..."
                } else {
                    "re-enforcing..."
                }
            );
        }

        if full_rebuild {
            mesh.triangles.clear();
            *state = build_delaunay(mesh);
            mesh.rebuild_adjacency();
        }
        *miss = enforce_constraints(mesh, opts.quiet, state);
    }
}
