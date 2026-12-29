// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Bowyer-Watson Delaunay construction transliterated from `tangle.cpp`.
#![allow(unused_assignments)]
// Stage 0 preserves C++ index loops and test assertions.
#![allow(clippy::needless_range_loop, clippy::manual_range_contains)]

use std::collections::{HashMap, HashSet};

use crate::cpp_sort::cpp_sort_by;
use crate::geometry::{EPS_SCALE, PipelineState, locate_triangle};
use crate::predicates::{in_circle, orient2d};
use meshew_io::mesh::{Marker, Mesh, Point, Triangle, cpp_max, cpp_min};

#[derive(Clone, Copy)]
struct BndEdge {
    v0: i32,
    v1: i32,
    outer_tri: i32,
    outer_local_edge: i32,
}

pub(crate) fn dead_triangle() -> Triangle {
    Triangle {
        v: [-1, -1, -1],
        neighbors: [-1, -1, -1],
        region_attrib: 0.0,
        region_max_area: -1.0,
        marker: 0,
        generation: 0,
    }
}

#[doc(hidden)]
pub fn build_delaunay(mesh: &mut Mesh, state: &mut PipelineState) {
    let n = mesh.vertices.len() as i32;
    if n == 0 {
        mesh.triangles.clear();
        return;
    }

    {
        let pts = &mut mesh.vertices;
        let mut min_x = pts[0].x;
        let mut max_x = pts[0].x;
        let mut min_y = pts[0].y;
        let mut max_y = pts[0].y;
        for p in pts.iter() {
            min_x = cpp_min(min_x, p.x);
            max_x = cpp_max(max_x, p.x);
            min_y = cpp_min(min_y, p.y);
            max_y = cpp_max(max_y, p.y);
        }
        let dx = max_x - min_x;
        let dy = max_y - min_y;
        let d = cpp_max(dx, dy) * 10.0;
        let bbox_diag = (dx * dx + dy * dy).sqrt();
        state.eps = bbox_diag * EPS_SCALE;
        pts.push(Point {
            x: min_x - d,
            y: min_y - 3.0 * d,
            id: n,
            marker: Marker::ZERO,
            attribs: vec![],
            lfs: -1.0,
        });
        pts.push(Point {
            x: min_x + 3.0 * d,
            y: min_y - d,
            id: n + 1,
            marker: Marker::ZERO,
            attribs: vec![],
            lfs: -1.0,
        });
        pts.push(Point {
            x: min_x - d,
            y: min_y + 3.0 * d,
            id: n + 2,
            marker: Marker::ZERO,
            attribs: vec![],
            lfs: -1.0,
        });

        let tris = &mut mesh.triangles;
        tris.clear();
        tris.push(Triangle {
            v: [n, n + 1, n + 2],
            neighbors: [-1, -1, -1],
            region_attrib: 0.0,
            region_max_area: -1.0,
            marker: 0,
            generation: 0,
        });

        let mut order: Vec<i32> = (0..n).collect();
        cpp_sort_by(&mut order, |a, b| {
            pts[*a as usize].x < pts[*b as usize].x
                || (pts[*a as usize].x == pts[*b as usize].x
                    && pts[*a as usize].y < pts[*b as usize].y)
        });

        let mut last_tri = 0;
        let mut visit_epoch: Vec<i32> = vec![];
        let mut epoch = 0;
        let mut bad: Vec<i32> = vec![];
        let mut stk: Vec<i32> = vec![];
        let mut slots: Vec<i32> = vec![];
        let mut bad_epoch: Vec<i32> = vec![];
        let mut pidx_fan: Vec<(i32, (i32, i32))> = vec![];
        let mut skipped_pts = 0;

        for ii in 0..n {
            let pidx = order[ii as usize];
            let p = &pts[pidx as usize];
            let mut start_tri = -1;
            {
                let mut cur = last_tri.min(tris.len() as i32 - 1);
                for _step in 0..tris.len() as i32 * 2 {
                    let t = &tris[cur as usize];
                    if t.v[0] < 0 {
                        cur = 0;
                        continue;
                    }
                    let o0 = orient2d(&pts[t.v[0] as usize], &pts[t.v[1] as usize], p);
                    let o1 = orient2d(&pts[t.v[1] as usize], &pts[t.v[2] as usize], p);
                    let o2 = orient2d(&pts[t.v[2] as usize], &pts[t.v[0] as usize], p);
                    if o0 >= -state.eps && o1 >= -state.eps && o2 >= -state.eps {
                        start_tri = cur;
                        break;
                    }
                    let mut w: i32 = -1;
                    let mut wv = 0.0;
                    if o0 < wv {
                        wv = o0;
                        w = 0;
                    }
                    if o1 < wv {
                        wv = o1;
                        w = 1;
                    }
                    if o2 < wv {
                        wv = o2;
                        w = 2;
                    }
                    if w >= 0 && t.neighbors[w as usize] >= 0 {
                        cur = t.neighbors[w as usize];
                    } else {
                        break;
                    }
                }
                if start_tri < 0 {
                    for i in 0..tris.len() as i32 {
                        let t = &tris[i as usize];
                        if t.v[0] < 0 {
                            continue;
                        }
                        if orient2d(&pts[t.v[0] as usize], &pts[t.v[1] as usize], p) >= -state.eps
                            && orient2d(&pts[t.v[1] as usize], &pts[t.v[2] as usize], p)
                                >= -state.eps
                            && orient2d(&pts[t.v[2] as usize], &pts[t.v[0] as usize], p)
                                >= -state.eps
                        {
                            start_tri = i;
                            break;
                        }
                    }
                }
            }
            if start_tri < 0 {
                skipped_pts += 1;
                continue;
            }

            for _refine in 0..tris.len() as i32 {
                let t = &tris[start_tri as usize];
                let mut neg_edge = -1;
                for j in 0..3 {
                    if orient2d(&pts[t.v[j] as usize], &pts[t.v[(j + 1) % 3] as usize], p) < 0.0 {
                        neg_edge = j as i32;
                        break;
                    }
                }
                if neg_edge < 0 {
                    break;
                }
                let nb = t.neighbors[neg_edge as usize];
                if nb < 0 {
                    break;
                }
                start_tri = nb;
            }

            epoch += 1;
            visit_epoch.resize(tris.len(), 0);
            bad_epoch.resize(tris.len(), 0);
            bad.clear();
            stk.clear();
            stk.push(start_tri);
            while let Some(cur) = stk.pop() {
                if cur < 0 || cur >= tris.len() as i32 || visit_epoch[cur as usize] == epoch {
                    continue;
                }
                visit_epoch[cur as usize] = epoch;
                let t = &tris[cur as usize];
                if t.v[0] < 0 {
                    continue;
                }
                if in_circle(
                    &pts[t.v[0] as usize],
                    &pts[t.v[1] as usize],
                    &pts[t.v[2] as usize],
                    p,
                ) > 0.0
                {
                    bad.push(cur);
                    bad_epoch[cur as usize] = epoch;
                    for j in 0..3 {
                        if t.neighbors[j] >= 0 && visit_epoch[t.neighbors[j] as usize] != epoch {
                            stk.push(t.neighbors[j]);
                        }
                    }
                }
            }

            if bad.is_empty() {
                skipped_pts += 1;
                continue;
            }

            let mut poly: Vec<BndEdge> = vec![];
            for &bi in &bad {
                let t = &tris[bi as usize];
                for j in 0..3 {
                    let nb = t.neighbors[j];
                    if nb < 0 || bad_epoch[nb as usize] != epoch {
                        let mut oe = -1;
                        if nb >= 0 {
                            for k in 0..3 {
                                if tris[nb as usize].neighbors[k] == bi {
                                    oe = k as i32;
                                    break;
                                }
                            }
                        }
                        poly.push(BndEdge {
                            v0: t.v[j],
                            v1: t.v[(j + 1) % 3],
                            outer_tri: nb,
                            outer_local_edge: oe,
                        });
                    }
                }
            }

            let n_new = poly.len() as i32;
            cpp_sort_by(&mut bad, |a, b| a < b);
            slots.clear();
            for i in 0..n_new.min(bad.len() as i32) {
                slots.push(bad[i as usize]);
            }
            while slots.len() < n_new as usize {
                slots.push(tris.len() as i32);
                tris.push(dead_triangle());
            }
            for i in n_new..bad.len() as i32 {
                tris[bad[i as usize] as usize].v = [-1, -1, -1];
                tris[bad[i as usize] as usize].neighbors = [-1, -1, -1];
            }

            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                tris[s].v = [poly[i].v0, poly[i].v1, pidx];
                tris[s].neighbors = [-1, -1, -1];
                tris[s].region_attrib = 0.0;
                tris[s].region_max_area = -1.0;
                tris[s].marker = 0;
            }

            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                if poly[i].outer_tri < 0 {
                    continue;
                }
                for j in 0..3 {
                    let a = tris[s].v[j];
                    let b = tris[s].v[(j + 1) % 3];
                    if (a == poly[i].v0 && b == poly[i].v1) || (a == poly[i].v1 && b == poly[i].v0)
                    {
                        tris[s].neighbors[j] = poly[i].outer_tri;
                        if poly[i].outer_local_edge >= 0 {
                            tris[poly[i].outer_tri as usize].neighbors
                                [poly[i].outer_local_edge as usize] = s as i32;
                        }
                        break;
                    }
                }
            }

            pidx_fan.clear();
            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                for j in 0..3 {
                    let a = tris[s].v[j];
                    let b = tris[s].v[(j + 1) % 3];
                    if a != pidx && b != pidx {
                        continue;
                    }
                    let other = if a == pidx { b } else { a };
                    let mut found = -1;
                    for q in 0..pidx_fan.len() {
                        if pidx_fan[q].0 == other {
                            found = q as i32;
                            break;
                        }
                    }
                    if found >= 0 {
                        let (os, oe) = pidx_fan[found as usize].1;
                        tris[s].neighbors[j] = os;
                        tris[os as usize].neighbors[oe as usize] = s as i32;
                        pidx_fan.swap_remove(found as usize);
                    } else {
                        pidx_fan.push((other, (s as i32, j as i32)));
                    }
                }
            }
            last_tri = slots[0];
        }
        if skipped_pts > 0 {
            eprintln!(
                "Warning: {} point{} could not be inserted (duplicate or unlocatable); left unconnected.",
                skipped_pts,
                if skipped_pts == 1 { "" } else { "s" }
            );
        }

        let mut keep = vec![false; tris.len()];
        for i in 0..tris.len() {
            if tris[i].v[0] < 0 {
                continue;
            }
            if tris[i].v[0] >= n || tris[i].v[1] >= n || tris[i].v[2] >= n {
                continue;
            }
            keep[i] = true;
        }
        let mut remap = vec![-1; tris.len()];
        let mut new_tris: Vec<Triangle> = vec![];
        for i in 0..tris.len() {
            if keep[i] {
                remap[i] = new_tris.len() as i32;
                new_tris.push(tris[i].clone());
            }
        }
        for t in &mut new_tris {
            for j in 0..3 {
                t.neighbors[j] = if t.neighbors[j] >= 0 {
                    remap[t.neighbors[j] as usize]
                } else {
                    -1
                };
            }
        }
        *tris = new_tris;
        pts.truncate(n as usize);
    }

    mesh.rebuild_adjacency();
    let mut orphan_visit_epoch: Vec<i32> = vec![];
    let mut orphan_epoch = 0;
    for _retry in 0..10 {
        let n = mesh.vertices.len() as i32;
        let mut in_mesh = vec![false; n as usize];
        for t in &mesh.triangles {
            if t.v[0] >= 0 {
                for j in 0..3 {
                    if t.v[j] < n {
                        in_mesh[t.v[j] as usize] = true;
                    }
                }
            }
        }
        let mut orphans = vec![];
        for i in 0..n {
            if !in_mesh[i as usize] {
                orphans.push(i);
            }
        }
        if orphans.is_empty() {
            break;
        }

        for pidx in orphans {
            let (px, py) = {
                let p = &mesh.vertices[pidx as usize];
                (p.x, p.y)
            };
            let contain_tri = locate_triangle(mesh, px, py, 0, state);
            if contain_tri < 0 {
                continue;
            }
            let pts = &mut mesh.vertices;
            let tris = &mut mesh.triangles;
            let p = &pts[pidx as usize];
            let mut too_close = false;
            for j in 0..3 {
                let dx2 = pts[tris[contain_tri as usize].v[j] as usize].x - p.x;
                let dy2 = pts[tris[contain_tri as usize].v[j] as usize].y - p.y;
                if dx2 * dx2 + dy2 * dy2 < state.eps * state.eps {
                    too_close = true;
                    break;
                }
            }
            if too_close {
                continue;
            }

            orphan_epoch += 1;
            orphan_visit_epoch.resize(tris.len(), 0);
            let mut bad: Vec<i32> = vec![];
            let mut stk = vec![contain_tri];
            while let Some(cur) = stk.pop() {
                if cur < 0
                    || cur >= tris.len() as i32
                    || orphan_visit_epoch[cur as usize] == orphan_epoch
                {
                    continue;
                }
                orphan_visit_epoch[cur as usize] = orphan_epoch;
                let t = &tris[cur as usize];
                if t.v[0] < 0 {
                    continue;
                }
                if in_circle(
                    &pts[t.v[0] as usize],
                    &pts[t.v[1] as usize],
                    &pts[t.v[2] as usize],
                    p,
                ) > 0.0
                {
                    bad.push(cur);
                    for j in 0..3 {
                        if t.neighbors[j] >= 0
                            && orphan_visit_epoch[t.neighbors[j] as usize] != orphan_epoch
                        {
                            stk.push(t.neighbors[j]);
                        }
                    }
                }
            }
            if bad.is_empty() {
                bad.push(contain_tri);
            }

            let bad_set: HashSet<i32> = bad.iter().copied().collect();
            let mut poly: Vec<BndEdge> = vec![];
            for &bi in &bad {
                let t = &tris[bi as usize];
                for j in 0..3 {
                    let nb = t.neighbors[j];
                    if nb < 0 || !bad_set.contains(&nb) {
                        let mut oe = -1;
                        if nb >= 0 {
                            for k in 0..3 {
                                if tris[nb as usize].neighbors[k] == bi {
                                    oe = k as i32;
                                    break;
                                }
                            }
                        }
                        poly.push(BndEdge {
                            v0: t.v[j],
                            v1: t.v[(j + 1) % 3],
                            outer_tri: nb,
                            outer_local_edge: oe,
                        });
                    }
                }
            }

            let n_new = poly.len() as i32;
            cpp_sort_by(&mut bad, |a, b| a < b);
            let mut slots: Vec<i32> = vec![];
            for i in 0..n_new.min(bad.len() as i32) {
                slots.push(bad[i as usize]);
            }
            while slots.len() < n_new as usize {
                slots.push(tris.len() as i32);
                tris.push(dead_triangle());
            }
            for i in n_new..bad.len() as i32 {
                tris[bad[i as usize] as usize].v = [-1, -1, -1];
                tris[bad[i as usize] as usize].neighbors = [-1, -1, -1];
            }

            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                tris[s].v = [poly[i].v0, poly[i].v1, pidx];
                tris[s].neighbors = [-1, -1, -1];
                tris[s].region_attrib = 0.0;
                tris[s].region_max_area = -1.0;
                tris[s].marker = 0;
                if orient2d(
                    &pts[tris[s].v[0] as usize],
                    &pts[tris[s].v[1] as usize],
                    &pts[tris[s].v[2] as usize],
                ) < 0.0
                {
                    tris[s].v.swap(0, 1);
                }
            }

            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                if poly[i].outer_tri < 0 {
                    continue;
                }
                for j in 0..3 {
                    let a = tris[s].v[j];
                    let b = tris[s].v[(j + 1) % 3];
                    if (a == poly[i].v0 && b == poly[i].v1) || (a == poly[i].v1 && b == poly[i].v0)
                    {
                        tris[s].neighbors[j] = poly[i].outer_tri;
                        if poly[i].outer_local_edge >= 0 {
                            tris[poly[i].outer_tri as usize].neighbors
                                [poly[i].outer_local_edge as usize] = s as i32;
                        }
                        break;
                    }
                }
            }

            let mut pidx_edges: HashMap<i32, (i32, i32)> = HashMap::new();
            for i in 0..n_new as usize {
                let s = slots[i] as usize;
                for j in 0..3 {
                    let a = tris[s].v[j];
                    let b = tris[s].v[(j + 1) % 3];
                    if a != pidx && b != pidx {
                        continue;
                    }
                    let other = if a == pidx { b } else { a };
                    if let Some((os, oe)) = pidx_edges.remove(&other) {
                        tris[s].neighbors[j] = os;
                        tris[os as usize].neighbors[oe as usize] = s as i32;
                    } else {
                        pidx_edges.insert(other, (s as i32, j as i32));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64, id: i32) -> Point {
        Point {
            x,
            y,
            id,
            ..Point::default()
        }
    }

    #[test]
    fn empty_input_clears_triangles() {
        let mut mesh = Mesh::default();
        let mut state = PipelineState::default();
        build_delaunay(&mut mesh, &mut state);
        assert!(mesh.triangles.is_empty());
    }

    #[test]
    fn square_has_two_ccw_triangles_and_no_super_vertices() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0, 0),
                point(1.0, 0.0, 1),
                point(1.0, 1.0, 2),
                point(0.0, 1.0, 3),
            ],
            ..Mesh::default()
        };
        let mut state = PipelineState::default();
        build_delaunay(&mut mesh, &mut state);
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.triangles.len(), 2);
        assert_eq!(state.eps, (2.0f64.sqrt()) * EPS_SCALE);
        for t in &mesh.triangles {
            assert!(t.v.iter().all(|&v| v >= 0 && v < 4));
            assert!(
                orient2d(
                    &mesh.vertices[t.v[0] as usize],
                    &mesh.vertices[t.v[1] as usize],
                    &mesh.vertices[t.v[2] as usize],
                ) > 0.0
            );
        }
        let mut v2t = vec![vec![]; mesh.vertices.len()];
        for (ti, t) in mesh.triangles.iter().enumerate() {
            for &v in &t.v {
                v2t[v as usize].push(ti as i32);
            }
        }
        for t in &mesh.triangles {
            for j in 0..3 {
                assert!(mesh.has_edge(t.v[j], t.v[(j + 1) % 3], &v2t));
            }
        }
    }

    #[test]
    fn duplicate_coordinates_are_left_unconnected() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0, 0),
                point(1.0, 0.0, 1),
                point(0.0, 1.0, 2),
                point(0.0, 0.0, 3),
            ],
            ..Mesh::default()
        };
        let mut state = PipelineState::default();
        build_delaunay(&mut mesh, &mut state);
        assert_eq!(mesh.vertices.len(), 4);
        assert!(!mesh.triangles.iter().any(|t| t.v.contains(&3)));
    }
}
