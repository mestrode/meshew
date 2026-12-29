// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Constrained Delaunay enforcement transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
#![allow(unused_assignments)]
// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(
    clippy::needless_range_loop,
    clippy::needless_bool,
    clippy::neg_cmp_op_on_partial_ord
)]

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::cpp_sort::cppSortBy;
use crate::geometry::{EPS_SCALE, PipelineState};
use crate::predicates::orient2d;
use meshew_io::geometry::edgeKey;
use meshew_io::mesh::{Mesh, Segment, cppMax, cppMin};

fn buildV2T(mesh: &Mesh) -> Vec<Vec<i32>> {
    let mut v2t = vec![vec![]; mesh.vertices.len()];
    for i in 0..mesh.triangles.len() as i32 {
        if mesh.triangles[i as usize].v[0] < 0 {
            continue;
        }
        for j in 0..3 {
            v2t[mesh.triangles[i as usize].v[j] as usize].push(i);
        }
    }
    v2t
}

fn earClip(mesh: &Mesh, poly: &[i32]) -> Vec<[i32; 3]> {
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

fn v2tDrop(v2t: &mut [Vec<i32>], tri: i32, oldV: &[i32; 3]) {
    for &w in oldV {
        if w < 0 || w >= v2t.len() as i32 {
            continue;
        }
        v2t[w as usize].retain(|&value| value != tri);
    }
}

fn v2tAddCurrent(mesh: &Mesh, v2t: &mut [Vec<i32>], tri: i32) {
    let tv = mesh.triangles[tri as usize].v;
    for j in 0..3 {
        let w = tv[j];
        if w >= 0 && w < v2t.len() as i32 {
            v2t[w as usize].push(tri);
        }
    }
}

fn lowerBound(values: &[f64], value: f64) -> usize {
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

fn upperBound(values: &[f64], value: f64) -> usize {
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

fn segsCross(mesh: &Mesh, v1: i32, v2: i32, v3: i32, v4: i32) -> bool {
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
    crossedSet: &mut BTreeSet<i32>,
    stk: &mut Vec<i32>,
) {
    if ti < 0 {
        return;
    }
    let t = &mesh.triangles[ti as usize];
    if t.v[0] < 0 || crossedSet.contains(&ti) {
        return;
    }
    for j in 0..3 {
        if segsCross(mesh, su, sv, t.v[j], t.v[(j + 1) % 3]) {
            crossedSet.insert(ti);
            stk.push(ti);
            return;
        }
    }
}

#[derive(Clone, Copy)]
struct BndEdge {
    v0: i32,
    v1: i32,
    outerTri: i32,
}

#[doc(hidden)]
pub fn enforceConstraints(mesh: &mut Mesh, quiet: bool, state: &PipelineState) -> i32 {
    if mesh.segments.is_empty() {
        return 0;
    }

    let mut v2t = buildV2T(mesh);

    {
        let mut xorder: Vec<i32> = (0..mesh.vertices.len() as i32).collect();
        cppSortBy(&mut xorder, |a, b| {
            mesh.vertices[*a as usize].x < mesh.vertices[*b as usize].x
        });
        let mut xsorted = vec![0.0; xorder.len()];
        for i in 0..xorder.len() {
            xsorted[i] = mesh.vertices[xorder[i] as usize].x;
        }

        let mut newSegs: Vec<Segment> = vec![];
        for seg in &mesh.segments {
            let su = seg.v0;
            let sv = seg.v1;
            let sx = mesh.vertices[su as usize].x;
            let sy = mesh.vertices[su as usize].y;
            let dx = mesh.vertices[sv as usize].x - sx;
            let dy = mesh.vertices[sv as usize].y - sy;
            let len2 = dx * dx + dy * dy;
            if len2 < state.eps * state.eps {
                newSegs.push(seg.clone());
                continue;
            }
            let EPS2len2 = state.eps * state.eps * len2;
            let bxlo = cppMin(sx, sx + dx) - state.eps;
            let bxhi = cppMax(sx, sx + dx) + state.eps;
            let bylo = cppMin(sy, sy + dy) - state.eps;
            let byhi = cppMax(sy, sy + dy) + state.eps;
            let ilo = lowerBound(&xsorted, bxlo) as i32;
            let ihi = upperBound(&xsorted, bxhi) as i32;
            let mut onSeg: Vec<(f64, i32)> = vec![];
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
                if cross * cross > EPS2len2 {
                    continue;
                }
                let t = (dx * px + dy * py) / len2;
                if t <= EPS_SCALE || t >= 1.0 - EPS_SCALE {
                    continue;
                }
                onSeg.push((t, i));
            }
            if onSeg.is_empty() {
                newSegs.push(seg.clone());
            } else {
                cppSortBy(&mut onSeg, |a, b| a.0 < b.0 || (!(b.0 < a.0) && a.1 < b.1));
                let mut prev = su;
                for &(_t, vi) in &onSeg {
                    newSegs.push(Segment {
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
                newSegs.push(Segment {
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
        if newSegs.len() != mesh.segments.len() {
            if !quiet {
                eprintln!(
                    "  Split {} segments into {} sub-segments (collinear vertices)",
                    mesh.segments.len(),
                    newSegs.len()
                );
            }
            mesh.segments = newSegs;
        }
    }

    {
        mesh.rebuildAdjacency();
        v2t = buildV2T(mesh);
        let mut segSet = HashSet::new();
        for s in &mesh.segments {
            segSet.insert(edgeKey(s.v0, s.v1));
        }
        let mut anyFixed = true;
        let mut flipPasses = 2 * mesh.segments.len() as i32 + 16;
        while anyFixed && {
            let old = flipPasses;
            flipPasses -= 1;
            old > 0
        } {
            anyFixed = false;
            'nextSeg: for seg in &mesh.segments {
                let su2 = seg.v0;
                let sv2 = seg.v1;
                if mesh.hasEdge(su2, sv2, &v2t) {
                    continue;
                }
                let suTris = v2t[su2 as usize].clone();
                for &ti in &suTris {
                    if mesh.hasEdge(su2, sv2, &v2t) {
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
                        let hasSv = mesh.triangles[nb as usize].v.contains(&sv2);
                        if !hasSv {
                            continue;
                        }
                        let tv = mesh.triangles[ti as usize].v;
                        let tnv = mesh.triangles[nb as usize].v;
                        let a = tv[j];
                        let b = tv[(j + 1) % 3];
                        if a == su2 || b == su2 || a == sv2 || b == sv2 {
                            continue;
                        }
                        if segSet.contains(&edgeKey(a, b)) {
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
                        let mut N_pa = -1;
                        let mut N_bp = -1;
                        for k in 0..3 {
                            let e0 = tv[k];
                            let e1 = tv[(k + 1) % 3];
                            if (e0 == p && e1 == a) || (e0 == a && e1 == p) {
                                N_pa = mesh.triangles[ti as usize].neighbors[k];
                            }
                            if (e0 == b && e1 == p) || (e0 == p && e1 == b) {
                                N_bp = mesh.triangles[ti as usize].neighbors[k];
                            }
                        }
                        let mut N_aq = -1;
                        let mut N_qb = -1;
                        for k in 0..3 {
                            let e0 = tnv[k];
                            let e1 = tnv[(k + 1) % 3];
                            if (e0 == a && e1 == q) || (e0 == q && e1 == a) {
                                N_aq = mesh.triangles[nb as usize].neighbors[k];
                            }
                            if (e0 == q && e1 == b) || (e0 == b && e1 == q) {
                                N_qb = mesh.triangles[nb as usize].neighbors[k];
                            }
                        }
                        let oVti = tv;
                        let oVnb = tnv;
                        mesh.triangles[ti as usize].v = [p, a, q];
                        mesh.triangles[ti as usize].neighbors = [N_pa, N_aq, nb];
                        mesh.triangles[nb as usize].v = [p, q, b];
                        mesh.triangles[nb as usize].neighbors = [ti, N_qb, N_bp];
                        if N_aq >= 0 {
                            for k in 0..3 {
                                if mesh.triangles[N_aq as usize].neighbors[k] == nb {
                                    mesh.triangles[N_aq as usize].neighbors[k] = ti;
                                    break;
                                }
                            }
                        }
                        if N_bp >= 0 {
                            for k in 0..3 {
                                if mesh.triangles[N_bp as usize].neighbors[k] == ti {
                                    mesh.triangles[N_bp as usize].neighbors[k] = nb;
                                    break;
                                }
                            }
                        }
                        v2tDrop(&mut v2t, ti, &oVti);
                        v2tDrop(&mut v2t, nb, &oVnb);
                        v2tAddCurrent(mesh, &mut v2t, ti);
                        v2tAddCurrent(mesh, &mut v2t, nb);
                        anyFixed = true;
                        continue 'nextSeg;
                    }
                }
            }
        }
    }

    for seg in &mesh.segments {
        let su = seg.v0;
        let sv = seg.v1;
        if mesh.hasEdge(su, sv, &v2t) {
            continue;
        }

        let mut crossedSet: BTreeSet<i32> = BTreeSet::new();
        {
            let mut stk: Vec<i32> = vec![];
            for vi in [su, sv] {
                for &ti in &v2t[vi as usize] {
                    consider(mesh, su, sv, ti, &mut crossedSet, &mut stk);
                }
            }
            while let Some(ti) = stk.pop() {
                let t = &mesh.triangles[ti as usize];
                for j in 0..3 {
                    consider(mesh, su, sv, t.neighbors[j], &mut crossedSet, &mut stk);
                }
            }
        }
        for vi in [su, sv] {
            for &ti in &v2t[vi as usize] {
                let t = &mesh.triangles[ti as usize];
                if t.v[0] < 0 {
                    continue;
                }
                for j in 0..3 {
                    if crossedSet.contains(&t.neighbors[j]) {
                        for k in 0..3 {
                            let a = t.v[k];
                            let b = t.v[(k + 1) % 3];
                            if segsCross(mesh, su, sv, a, b) {
                                crossedSet.insert(ti);
                                break;
                            }
                        }
                        break;
                    }
                }
            }
        }

        if !crossedSet.is_empty() {
            let mut bndEdges: Vec<BndEdge> = vec![];
            for &ti in &crossedSet {
                let t = &mesh.triangles[ti as usize];
                for j in 0..3 {
                    let nb = t.neighbors[j];
                    if nb < 0 || !crossedSet.contains(&nb) {
                        bndEdges.push(BndEdge {
                            v0: t.v[j],
                            v1: t.v[(j + 1) % 3],
                            outerTri: nb,
                        });
                    }
                }
            }

            let mut adjMap: BTreeMap<i32, Vec<(i32, i32)>> = BTreeMap::new();
            for i in 0..bndEdges.len() {
                adjMap
                    .entry(bndEdges[i].v0)
                    .or_default()
                    .push((bndEdges[i].v1, i as i32));
            }
            for (&v, edges) in adjMap.iter_mut() {
                if edges.len() > 1 {
                    cppSortBy(edges, |a, b| {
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
            let mut usedEdges: BTreeSet<i32> = BTreeSet::new();
            let startV = bndEdges[0].v0;
            let mut curV = startV;
            let mut prevV = -1;
            let mut chainOK = true;
            for _iter in 0..bndEdges.len() as i32 + 1 {
                poly.push(curV);
                let outs = adjMap.entry(curV).or_default().clone();
                let mut bestIdx = -1;
                if outs.len() == 1 && !usedEdges.contains(&outs[0].1) {
                    bestIdx = 0;
                } else if prevV >= 0 {
                    let inDx = mesh.vertices[curV as usize].x - mesh.vertices[prevV as usize].x;
                    let inDy = mesh.vertices[curV as usize].y - mesh.vertices[prevV as usize].y;
                    let inAngle = inDy.atan2(inDx);
                    let mut bestTurn = 1e30;
                    for k in 0..outs.len() {
                        if usedEdges.contains(&outs[k].1) {
                            continue;
                        }
                        let ox =
                            mesh.vertices[outs[k].0 as usize].x - mesh.vertices[curV as usize].x;
                        let oy =
                            mesh.vertices[outs[k].0 as usize].y - mesh.vertices[curV as usize].y;
                        let outAngle = oy.atan2(ox);
                        let mut turn = outAngle - inAngle;
                        while turn <= 0.0 {
                            turn += 2.0 * std::f64::consts::PI;
                        }
                        if turn < bestTurn
                            || (turn == bestTurn
                                && bestIdx >= 0
                                && outs[k].0 < outs[bestIdx as usize].0)
                        {
                            bestTurn = turn;
                            bestIdx = k as i32;
                        }
                    }
                } else {
                    for k in 0..outs.len() {
                        if !usedEdges.contains(&outs[k].1) {
                            bestIdx = k as i32;
                            break;
                        }
                    }
                }
                if bestIdx < 0 {
                    chainOK = false;
                    break;
                }
                usedEdges.insert(outs[bestIdx as usize].1);
                prevV = curV;
                curV = outs[bestIdx as usize].0;
                if curV == startV && poly.len() > 2 {
                    break;
                }
            }
            if poly.len() >= 3 && curV != startV {
                chainOK = false;
            }

            let mut newTris: Vec<[i32; 3]> = vec![];
            if chainOK && poly.len() >= 3 {
                let mut suIdx = -1;
                let mut svIdx = -1;
                for i in 0..poly.len() {
                    if poly[i] == su {
                        suIdx = i as i32;
                    }
                    if poly[i] == sv {
                        svIdx = i as i32;
                    }
                }
                if suIdx >= 0 && svIdx >= 0 {
                    let n = poly.len() as i32;
                    let mut poly1 = vec![];
                    let mut poly2 = vec![];
                    let mut i = suIdx;
                    loop {
                        poly1.push(poly[i as usize]);
                        if i == svIdx {
                            break;
                        }
                        i = (i + 1) % n;
                    }
                    let mut i = svIdx;
                    loop {
                        poly2.push(poly[i as usize]);
                        if i == suIdx {
                            break;
                        }
                        i = (i + 1) % n;
                    }
                    let t1 = earClip(mesh, &poly1);
                    let t2 = earClip(mesh, &poly2);
                    if t1.len() as i32 == (poly1.len() as i32 - 2).max(0)
                        && t2.len() as i32 == (poly2.len() as i32 - 2).max(0)
                    {
                        newTris.extend(t1);
                        newTris.extend(t2);
                    }
                } else {
                    let tt = earClip(mesh, &poly);
                    if tt.len() as i32 == (poly.len() as i32 - 2).max(0) {
                        newTris = tt;
                    }
                }
            }

            if !newTris.is_empty() {
                let onPoly: BTreeSet<i32> = poly.iter().copied().collect();
                let mut enclosed: BTreeSet<i32> = BTreeSet::new();
                for &ti in &crossedSet {
                    for j in 0..3 {
                        let v = mesh.triangles[ti as usize].v[j];
                        if !onPoly.contains(&v) {
                            enclosed.insert(v);
                        }
                    }
                }
                'enclosed: for v in enclosed {
                    let mut placed = false;
                    let mut k = 0usize;
                    while k < newTris.len() && !placed {
                        let a = newTris[k][0];
                        let b = newTris[k][1];
                        let c = newTris[k][2];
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
                            newTris[k] = [a, b, v];
                            newTris.push([b, c, v]);
                            newTris.push([c, a, v]);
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
                            for m in 0..newTris.len() {
                                if k2 >= 0 {
                                    break;
                                }
                                if m == k {
                                    continue;
                                }
                                for j in 0..3 {
                                    if newTris[m][j] == e1 && newTris[m][(j + 1) % 3] == e0 {
                                        k2 = m as i32;
                                        ap2 = newTris[m][(j + 2) % 3];
                                        break;
                                    }
                                }
                            }
                            if k2 < 0 {
                                break;
                            }
                            newTris[k] = [e0, v, ap];
                            newTris[k2 as usize] = [e1, v, ap2];
                            newTris.push([v, e1, ap]);
                            newTris.push([v, e0, ap2]);
                            placed = true;
                        } else {
                            break;
                        }
                    }
                    if !placed {
                        newTris.clear();
                        break 'enclosed;
                    }
                }
            }

            if !newTris.is_empty() {
                let mut crossedVec: Vec<i32> = crossedSet.iter().copied().collect();
                cppSortBy(&mut crossedVec, |a, b| a < b);
                let mut oldCrossedV2 = Vec::with_capacity(crossedVec.len());
                for &ct in &crossedVec {
                    oldCrossedV2.push(mesh.triangles[ct as usize].v);
                }
                let totalNew = newTris.len() as i32;
                let totalOld = crossedVec.len() as i32;
                let mut slots = vec![];
                for i in 0..totalOld.min(totalNew) {
                    slots.push(crossedVec[i as usize]);
                }
                while slots.len() < totalNew as usize {
                    slots.push(mesh.triangles.len() as i32);
                    mesh.triangles.push(crate::delaunay::deadTriangle());
                }
                for i in totalNew..totalOld {
                    mesh.triangles[crossedVec[i as usize] as usize].v = [-1, -1, -1];
                    mesh.triangles[crossedVec[i as usize] as usize].neighbors = [-1, -1, -1];
                }
                for i in 0..totalNew as usize {
                    let s = slots[i] as usize;
                    mesh.triangles[s].v = newTris[i];
                    mesh.triangles[s].neighbors = [-1, -1, -1];
                }

                let mut edgeMap2: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
                for i in 0..totalNew as usize {
                    let s = slots[i] as usize;
                    for j in 0..3 {
                        let tv = mesh.triangles[s].v;
                        let key = edgeKey(tv[j], tv[(j + 1) % 3]);
                        if let Some((os, oe)) = edgeMap2.remove(&key) {
                            mesh.triangles[s].neighbors[j] = os;
                            mesh.triangles[os as usize].neighbors[oe as usize] = s as i32;
                        } else {
                            edgeMap2.insert(key, (s as i32, j as i32));
                        }
                    }
                }

                for be in &bndEdges {
                    let key = edgeKey(be.v0, be.v1);
                    if let Some(&(s, j)) = edgeMap2.get(&key) {
                        mesh.triangles[s as usize].neighbors[j as usize] = be.outerTri;
                        if be.outerTri >= 0 {
                            for k in 0..3 {
                                let ot = &mut mesh.triangles[be.outerTri as usize];
                                if crossedSet.contains(&ot.neighbors[k]) {
                                    let e0 = ot.v[k];
                                    let e1 = ot.v[(k + 1) % 3];
                                    if edgeKey(e0, e1) == key {
                                        ot.neighbors[k] = s;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }

                for i in 0..crossedVec.len() {
                    v2tDrop(&mut v2t, crossedVec[i], &oldCrossedV2[i]);
                }
                for i in 0..totalNew {
                    v2tAddCurrent(mesh, &mut v2t, slots[i as usize]);
                }
            }
        }
    }

    let mut miss = 0;
    v2t = buildV2T(mesh);
    for s in &mesh.segments {
        if !mesh.hasEdge(s.v0, s.v1, &v2t) {
            miss += 1;
            if !quiet {
                eprintln!(
                    "  UNENFORCED: v{} ({},{})->v{} ({},{}) len={}",
                    s.v0,
                    mesh.vertices[s.v0 as usize].x,
                    mesh.vertices[s.v0 as usize].y,
                    s.v1,
                    mesh.vertices[s.v1 as usize].x,
                    mesh.vertices[s.v1 as usize].y,
                    ((mesh.vertices[s.v1 as usize].x - mesh.vertices[s.v0 as usize].x)
                        * (mesh.vertices[s.v1 as usize].x - mesh.vertices[s.v0 as usize].x)
                        + (mesh.vertices[s.v1 as usize].y - mesh.vertices[s.v0 as usize].y)
                            * (mesh.vertices[s.v1 as usize].y - mesh.vertices[s.v0 as usize].y))
                        .sqrt()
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
