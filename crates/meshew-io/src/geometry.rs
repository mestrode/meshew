// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Interchange-side mesh topology helpers transliterated from `tangle.cpp`.

#![allow(non_snake_case)]

use std::collections::HashMap;

use crate::mesh::Mesh;

#[doc(hidden)]
pub fn edgeKey(a: i32, b: i32) -> (i32, i32) {
    if b < a { (b, a) } else { (a, b) }
}

/// The packed undirected-edge key: the normalized endpoint pair in one i64,
/// the smaller endpoint in the high half and the larger in the low half
/// (rung R3, ADR 0008). The vendor hashes the same pattern (vendor/tangle/
/// tangle.cpp, PairHash and the adjacency rebuild) and femm-qt's edge lookup
/// packs it identically, so this is the interop form.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeKey(i64);

impl EdgeKey {
    /// Wraps the raw packed key, preserving the exact bit pattern.
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// The raw packed key, bits unchanged.
    pub const fn as_raw(self) -> i64 {
        self.0
    }

    /// Packs the endpoint pair, normalizing the order exactly like the pair
    /// form of [edgeKey].
    pub fn from_pair(a: i32, b: i32) -> Self {
        let (mn, mx) = edgeKey(a, b);
        Self(((mn as i64) << 32) | (mx as u32 as i64))
    }

    /// The smaller endpoint: the high half, sign-extended.
    pub const fn min(self) -> i32 {
        (self.0 >> 32) as i32
    }

    /// The larger endpoint: the low half.
    pub const fn max(self) -> i32 {
        self.0 as u32 as i32
    }
}

impl Mesh {
    #[doc(hidden)]
    pub fn rebuildAdjacency(&mut self) {
        let nt = self.triangles.len() as i32;
        let mut edgeToTriEdge: HashMap<EdgeKey, i32> = HashMap::with_capacity(nt as usize * 2);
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
                let key = EdgeKey::from_pair(a, b);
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
    use crate::mesh::{Mesh, Point, Triangle};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    #[test]
    fn edge_keys_normalize_order() {
        assert_eq!(edgeKey(7, -2), (-2, 7));
        assert_eq!(edgeKey(-2, 7), (-2, 7));
    }

    #[test]
    fn adjacency_and_edge_lookup_cover_boundaries() {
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
        let v2t = vec![vec![0, 1], vec![0], vec![0, 1], vec![1]];
        assert!(mesh.hasEdge(0, 2, &v2t));
        assert!(!mesh.hasEdge(1, 3, &v2t));
    }
}
