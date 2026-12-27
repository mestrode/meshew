// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Geometry primitives and mesh adjacency transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
#![allow(unused_assignments)]

use std::collections::HashMap;

use crate::mesh::{Mesh, Point, cppMin};
use crate::predicates::{orient2d, orient2d_xy};

pub(crate) const EPS_SCALE: f64 = 1e-10;
pub(crate) const CLOSE_ENOUGH: f64 = 1e-6;

/// Explicit replacement for the upstream mutable global EPS (R6).
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub struct PipelineState {
    pub eps: f64,
}

impl Default for PipelineState {
    fn default() -> Self {
        Self { eps: EPS_SCALE }
    }
}

pub(crate) fn triArea(a: &Point, b: &Point, c: &Point) -> f64 {
    0.5 * orient2d(a, b, c).abs()
}

fn cppClamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if high < value {
        high
    } else {
        value
    }
}

pub(crate) fn minAngle(a: &Point, b: &Point, c: &Point, state: &PipelineState) -> f64 {
    let la = ((b.x - c.x) * (b.x - c.x) + (b.y - c.y) * (b.y - c.y)).sqrt();
    let lb = ((a.x - c.x) * (a.x - c.x) + (a.y - c.y) * (a.y - c.y)).sqrt();
    let lc = ((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)).sqrt();
    if la < state.eps || lb < state.eps || lc < state.eps {
        return 0.0;
    }
    let cosA = cppClamp((lb * lb + lc * lc - la * la) / (2.0 * lb * lc), -1.0, 1.0);
    let cosB = cppClamp((la * la + lc * lc - lb * lb) / (2.0 * la * lc), -1.0, 1.0);
    let cosC = cppClamp((la * la + lb * lb - lc * lc) / (2.0 * la * lb), -1.0, 1.0);
    cppMin(cppMin(cosA.acos(), cosB.acos()), cosC.acos()) * 180.0 / std::f64::consts::PI
}

#[doc(hidden)]
pub fn edgeKey(a: i32, b: i32) -> (i32, i32) {
    if b < a { (b, a) } else { (a, b) }
}

impl Mesh {
    #[doc(hidden)]
    pub fn rebuildAdjacency(&mut self) {
        let nt = self.triangles.len() as i32;
        let mut edgeToTriEdge: HashMap<i64, i32> = HashMap::with_capacity(nt as usize * 2);
        for t in &mut self.triangles {
            t.neighbors = [-1, -1, -1];
        }
        for i in 0..nt {
            if self.triangles[i as usize].v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                let a = self.triangles[i as usize].v[j];
                let b = self.triangles[i as usize].v[(j + 1) % 3];
                let (mn, mx) = edgeKey(a, b);
                let key = ((mn as i64) << 32) | (mx as u32 as i64);
                if let Some(packed) = edgeToTriEdge.remove(&key) {
                    let ot = packed >> 2;
                    let oe = (packed & 3) as usize;
                    self.triangles[i as usize].neighbors[j] = ot;
                    self.triangles[ot as usize].neighbors[oe] = i;
                } else {
                    edgeToTriEdge.insert(key, (i << 2) | j as i32);
                }
            }
        }
    }

    #[doc(hidden)]
    pub fn locateTriangle(&self, px: f64, py: f64, hint: i32, state: &PipelineState) -> i32 {
        if self.triangles.is_empty() {
            return -1;
        }
        let nt = self.triangles.len() as i32;
        let mut hint = hint;
        if hint < 0 || hint >= nt {
            hint = 0;
        }
        let mut cur = hint;
        for _step in 0..nt * 2 {
            let t = &self.triangles[cur as usize];
            if t.v[0] < 0 {
                cur = (cur + 1) % nt;
                continue;
            }
            let v0 = &self.vertices[t.v[0] as usize];
            let v1 = &self.vertices[t.v[1] as usize];
            let v2 = &self.vertices[t.v[2] as usize];
            let o0 = orient2d_xy(v0.x, v0.y, v1.x, v1.y, px, py);
            let o1 = orient2d_xy(v1.x, v1.y, v2.x, v2.y, px, py);
            let o2 = orient2d_xy(v2.x, v2.y, v0.x, v0.y, px, py);
            if o0 >= -state.eps && o1 >= -state.eps && o2 >= -state.eps {
                return cur;
            }
            let mut worst = -1;
            let mut wv = 0.0;
            if o0 < wv {
                wv = o0;
                worst = 0;
            }
            if o1 < wv {
                wv = o1;
                worst = 1;
            }
            if o2 < wv {
                wv = o2;
                worst = 2;
            }
            if worst >= 0 && t.neighbors[worst as usize] >= 0 {
                cur = t.neighbors[worst as usize];
            } else {
                break;
            }
        }
        for i in 0..nt {
            let t = &self.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            let v0 = &self.vertices[t.v[0] as usize];
            let v1 = &self.vertices[t.v[1] as usize];
            let v2 = &self.vertices[t.v[2] as usize];
            if orient2d_xy(v0.x, v0.y, v1.x, v1.y, px, py) >= -state.eps
                && orient2d_xy(v1.x, v1.y, v2.x, v2.y, px, py) >= -state.eps
                && orient2d_xy(v2.x, v2.y, v0.x, v0.y, px, py) >= -state.eps
            {
                return i;
            }
        }
        -1
    }

    #[doc(hidden)]
    pub fn hasEdge(&self, u: i32, v: i32, v2t: &[Vec<i32>]) -> bool {
        for &ti in &v2t[u as usize] {
            let t = &self.triangles[ti as usize];
            if t.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                if (t.v[j] == u && t.v[(j + 1) % 3] == v) || (t.v[j] == v && t.v[(j + 1) % 3] == u)
                {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Triangle;

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    #[test]
    fn geometry_helpers_match_direct_evaluation() {
        let a = point(0.0, 0.0);
        let b = point(2.0, 0.0);
        let c = point(0.0, 2.0);
        assert_eq!(triArea(&a, &b, &c).to_bits(), 2.0f64.to_bits());
        assert!((minAngle(&a, &b, &c, &PipelineState::default()) - 45.0).abs() < 1e-12);
        assert_eq!(edgeKey(7, -2), (-2, 7));
        assert_eq!(edgeKey(-2, 7), (-2, 7));
    }

    #[test]
    fn adjacency_location_and_edge_lookup_cover_boundaries() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(1.0, 1.0),
                point(0.0, 1.0),
            ],
            triangles: vec![
                Triangle {
                    v: [0, 1, 2],
                    ..Triangle::default()
                },
                Triangle {
                    v: [0, 2, 3],
                    ..Triangle::default()
                },
            ],
            ..Mesh::default()
        };
        mesh.rebuildAdjacency();
        assert_eq!(mesh.triangles[0].neighbors, [-1, -1, 1]);
        assert_eq!(mesh.triangles[1].neighbors, [0, -1, -1]);
        let state = PipelineState::default();
        assert_eq!(mesh.locateTriangle(0.25, 0.75, 0, &state), 1);
        assert_eq!(mesh.locateTriangle(2.0, 2.0, 0, &state), -1);
        let v2t = vec![vec![0, 1], vec![0], vec![0, 1], vec![1]];
        assert!(mesh.hasEdge(0, 2, &v2t));
        assert!(!mesh.hasEdge(1, 3, &v2t));
    }
}
