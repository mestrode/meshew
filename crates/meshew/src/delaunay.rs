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
use meshew_io::console::{ConsoleSink, LineEvent};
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

/// Scratch state for the Bowyer-Watson construction phases.
///
/// Carries the local Vecs and scalars that were previously scattered through
/// the `build_delaunay` body, so each phase method can be named and reviewed
/// in isolation. Stage-0 transliteration: names mirror the C++ originals.
struct DelaunayState {
    order: Vec<i32>,
    last_tri: i32,
    visit_epoch: Vec<i32>,
    epoch: i32,
    bad: Vec<i32>,
    stk: Vec<i32>,
    slots: Vec<i32>,
    bad_epoch: Vec<i32>,
    pidx_fan: Vec<(i32, (i32, i32))>,
    poly: Vec<BndEdge>,
    skipped_pts: i32,
}

impl DelaunayState {
    fn new(n: i32) -> Self {
        DelaunayState {
            order: (0..n).collect(),
            last_tri: 0,
            visit_epoch: vec![],
            epoch: 0,
            bad: vec![],
            stk: vec![],
            slots: vec![],
            bad_epoch: vec![],
            pidx_fan: vec![],
            poly: vec![],
            skipped_pts: 0,
        }
    }

    /// Phase 1: bounding box, super-triangle vertices and initial triangle,
    /// plus the x/y sort order of the real points. Returns `eps`.
    fn init_super_triangle(
        &mut self,
        pts: &mut Vec<Point>,
        tris: &mut Vec<Triangle>,
        n: i32,
    ) -> f64 {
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
        let eps = bbox_diag * EPS_SCALE;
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

        tris.clear();
        tris.push(Triangle {
            v: [n, n + 1, n + 2],
            neighbors: [-1, -1, -1],
            region_attrib: 0.0,
            region_max_area: -1.0,
            marker: 0,
            generation: 0,
        });

        cpp_sort_by(&mut self.order, |a, b| {
            pts[*a as usize].x < pts[*b as usize].x
                || (pts[*a as usize].x == pts[*b as usize].x
                    && pts[*a as usize].y < pts[*b as usize].y)
        });
        eps
    }

    /// Phase 2: locate the triangle containing `pidx`, walking from
    /// `last_tri` with a linear-scan fallback. Returns -1 when not found.
    fn locate_start_tri(&self, pts: &[Point], tris: &[Triangle], pidx: i32, eps: f64) -> i32 {
        let p = &pts[pidx as usize];
        let mut start_tri = -1;
        let mut cur = self.last_tri.min(tris.len() as i32 - 1);
        for _step in 0..tris.len() as i32 * 2 {
            let t = &tris[cur as usize];
            if t.v[0] < 0 {
                cur = 0;
                continue;
            }
            let o0 = orient2d(&pts[t.v[0] as usize], &pts[t.v[1] as usize], p);
            let o1 = orient2d(&pts[t.v[1] as usize], &pts[t.v[2] as usize], p);
            let o2 = orient2d(&pts[t.v[2] as usize], &pts[t.v[0] as usize], p);
            if o0 >= -eps && o1 >= -eps && o2 >= -eps {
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
                if orient2d(&pts[t.v[0] as usize], &pts[t.v[1] as usize], p) >= -eps
                    && orient2d(&pts[t.v[1] as usize], &pts[t.v[2] as usize], p) >= -eps
                    && orient2d(&pts[t.v[2] as usize], &pts[t.v[0] as usize], p) >= -eps
                {
                    start_tri = i;
                    break;
                }
            }
        }
        start_tri
    }

    /// Phase 3: walk from `start_tri` across negative edges until the triangle
    /// containing `pidx` is reached. Returns the containing triangle index.
    fn walk_to_containing(
        &self,
        pts: &[Point],
        tris: &[Triangle],
        pidx: i32,
        mut start_tri: i32,
    ) -> i32 {
        let p = &pts[pidx as usize];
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
        start_tri
    }

    /// Phase 4: find the cavity of triangles whose circumcircle contains
    /// `pidx`, extract the boundary polygon, and retriangulate the cavity
    /// with new triangles fanned to `pidx`. Returns false when the cavity
    /// is empty (point skipped).
    fn cavity_and_retriangulate(
        &mut self,
        pts: &[Point],
        tris: &mut Vec<Triangle>,
        pidx: i32,
        start_tri: i32,
    ) -> bool {
        let p = &pts[pidx as usize];
        self.epoch += 1;
        self.visit_epoch.resize(tris.len(), 0);
        self.bad_epoch.resize(tris.len(), 0);
        self.bad.clear();
        self.stk.clear();
        self.stk.push(start_tri);
        while let Some(cur) = self.stk.pop() {
            if cur < 0 || cur >= tris.len() as i32 || self.visit_epoch[cur as usize] == self.epoch {
                continue;
            }
            self.visit_epoch[cur as usize] = self.epoch;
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
                self.bad.push(cur);
                self.bad_epoch[cur as usize] = self.epoch;
                for j in 0..3 {
                    if t.neighbors[j] >= 0
                        && self.visit_epoch[t.neighbors[j] as usize] != self.epoch
                    {
                        self.stk.push(t.neighbors[j]);
                    }
                }
            }
        }

        if self.bad.is_empty() {
            return false;
        }

        self.poly.clear();
        for &bi in &self.bad {
            let t = &tris[bi as usize];
            for j in 0..3 {
                let nb = t.neighbors[j];
                if nb < 0 || self.bad_epoch[nb as usize] != self.epoch {
                    let mut oe = -1;
                    if nb >= 0 {
                        for k in 0..3 {
                            if tris[nb as usize].neighbors[k] == bi {
                                oe = k as i32;
                                break;
                            }
                        }
                    }
                    self.poly.push(BndEdge {
                        v0: t.v[j],
                        v1: t.v[(j + 1) % 3],
                        outer_tri: nb,
                        outer_local_edge: oe,
                    });
                }
            }
        }

        let n_new = self.poly.len() as i32;
        cpp_sort_by(&mut self.bad, |a, b| a < b);
        self.slots.clear();
        for i in 0..n_new.min(self.bad.len() as i32) {
            self.slots.push(self.bad[i as usize]);
        }
        while self.slots.len() < n_new as usize {
            self.slots.push(tris.len() as i32);
            tris.push(dead_triangle());
        }
        for i in n_new..self.bad.len() as i32 {
            tris[self.bad[i as usize] as usize].v = [-1, -1, -1];
            tris[self.bad[i as usize] as usize].neighbors = [-1, -1, -1];
        }

        for i in 0..n_new as usize {
            let s = self.slots[i] as usize;
            tris[s].v = [self.poly[i].v0, self.poly[i].v1, pidx];
            tris[s].neighbors = [-1, -1, -1];
            tris[s].region_attrib = 0.0;
            tris[s].region_max_area = -1.0;
            tris[s].marker = 0;
        }
        true
    }

    /// Phase 5: stitch neighbor pointers between the new triangles, the
    /// outer triangles across the cavity boundary, and the fan around
    /// `pidx`.
    fn stitch_neighbors(&mut self, tris: &mut [Triangle], pidx: i32) {
        let n_new = self.poly.len() as i32;
        for i in 0..n_new as usize {
            let s = self.slots[i] as usize;
            if self.poly[i].outer_tri < 0 {
                continue;
            }
            for j in 0..3 {
                let a = tris[s].v[j];
                let b = tris[s].v[(j + 1) % 3];
                if (a == self.poly[i].v0 && b == self.poly[i].v1)
                    || (a == self.poly[i].v1 && b == self.poly[i].v0)
                {
                    tris[s].neighbors[j] = self.poly[i].outer_tri;
                    if self.poly[i].outer_local_edge >= 0 {
                        tris[self.poly[i].outer_tri as usize].neighbors
                            [self.poly[i].outer_local_edge as usize] = s as i32;
                    }
                    break;
                }
            }
        }

        self.pidx_fan.clear();
        for i in 0..n_new as usize {
            let s = self.slots[i] as usize;
            for j in 0..3 {
                let a = tris[s].v[j];
                let b = tris[s].v[(j + 1) % 3];
                if a != pidx && b != pidx {
                    continue;
                }
                let other = if a == pidx { b } else { a };
                let mut found = -1;
                for q in 0..self.pidx_fan.len() {
                    if self.pidx_fan[q].0 == other {
                        found = q as i32;
                        break;
                    }
                }
                if found >= 0 {
                    let (os, oe) = self.pidx_fan[found as usize].1;
                    tris[s].neighbors[j] = os;
                    tris[os as usize].neighbors[oe as usize] = s as i32;
                    self.pidx_fan.swap_remove(found as usize);
                } else {
                    self.pidx_fan.push((other, (s as i32, j as i32)));
                }
            }
        }
    }

    /// Phase 6: drop triangles that still reference super-triangle vertices,
    /// remap neighbor indices, and truncate the super-triangle points.
    fn strip_super_triangle(&self, pts: &mut Vec<Point>, tris: &mut Vec<Triangle>, n: i32) {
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
}

#[doc(hidden)]
pub fn build_delaunay(mesh: &mut Mesh, sink: &mut dyn ConsoleSink) -> PipelineState {
    let n = mesh.vertices.len() as i32;
    if n == 0 {
        mesh.triangles.clear();
        return PipelineState::default();
    }

    let mut ds = DelaunayState::new(n);
    let eps = {
        let pts = &mut mesh.vertices;
        let tris = &mut mesh.triangles;
        ds.init_super_triangle(pts, tris, n)
    };
    let state = PipelineState { eps };

    {
        let pts = &mut mesh.vertices;
        let tris = &mut mesh.triangles;
        for ii in 0..n {
            let pidx = ds.order[ii as usize];
            let start_tri = ds.locate_start_tri(pts, tris, pidx, eps);
            if start_tri < 0 {
                ds.skipped_pts += 1;
                continue;
            }
            let start_tri = ds.walk_to_containing(pts, tris, pidx, start_tri);
            if !ds.cavity_and_retriangulate(pts, tris, pidx, start_tri) {
                ds.skipped_pts += 1;
                continue;
            }
            ds.stitch_neighbors(tris, pidx);
            ds.last_tri = ds.slots[0];
        }
        if ds.skipped_pts > 0 {
            sink.emit(LineEvent::PointsNotInserted {
                count: ds.skipped_pts,
            });
        }
        ds.strip_super_triangle(pts, tris, n);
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
            let contain_tri = locate_triangle(mesh, px, py, 0, &state);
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
                if dx2 * dx2 + dy2 * dy2 < eps * eps {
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
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2t::V2t;
    use meshew_io::console::NullSink;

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
        build_delaunay(&mut mesh, &mut NullSink);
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
        let state = build_delaunay(&mut mesh, &mut NullSink);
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
        let v2t = V2t::build(&mesh);
        for t in &mesh.triangles {
            for j in 0..3 {
                assert!(v2t.has_edge(&mesh, t.v[j], t.v[(j + 1) % 3]));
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
        build_delaunay(&mut mesh, &mut NullSink);
        assert_eq!(mesh.vertices.len(), 4);
        assert!(!mesh.triangles.iter().any(|t| t.v.contains(&3)));
    }
}
