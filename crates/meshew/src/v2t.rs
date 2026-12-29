// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The vertex-to-triangle adjacency (V2T) behind one interface (ADR 0011):
//! the glossary domain token as a module. The carrier stays `Vec<Vec<i32>>`
//! per the R3 container policy (ADR 0008); the build loop and the
//! dead-triangle invariant (`v[0] < 0` triangles are never listed) live here
//! once instead of being copied at every call site (vendor anchor:
//! `buildV2T` in vendor/tangle/tangle.cpp).
// Stage 0 preserves the C++ index loops.
#![allow(clippy::needless_range_loop)]

use meshew_io::mesh::Mesh;

/// The vertex-to-triangle adjacency: for each vertex, the incident
/// triangles. Dead triangles (`v[0] < 0`) are never listed.
pub(crate) struct V2t(Vec<Vec<i32>>);

impl V2t {
    /// Builds the adjacency from the mesh's live triangles.
    pub(crate) fn build(mesh: &Mesh) -> Self {
        let mut v2t = vec![vec![]; mesh.vertices.len()];
        for i in 0..mesh.triangles.len() as i32 {
            if mesh.triangles[i as usize].v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                v2t[mesh.triangles[i as usize].v[j] as usize].push(i);
            }
        }
        Self(v2t)
    }

    /// The triangles incident to vertex `vi`.
    pub(crate) fn tris_at(&self, vi: usize) -> &[i32] {
        &self.0[vi]
    }

    /// Removes `tri` from the lists of its `old_v` vertices.
    pub(crate) fn drop(&mut self, tri: i32, old_v: &[i32; 3]) {
        for &w in old_v {
            if w < 0 || w >= self.0.len() as i32 {
                continue;
            }
            self.0[w as usize].retain(|&value| value != tri);
        }
    }

    /// Adds `tri` under its current vertices.
    pub(crate) fn add_current(&mut self, mesh: &Mesh, tri: i32) {
        let tv = mesh.triangles[tri as usize].v;
        for j in 0..3 {
            let w = tv[j];
            if w >= 0 && w < self.0.len() as i32 {
                self.0[w as usize].push(tri);
            }
        }
    }

    /// True when a live triangle contains the undirected edge `u`-`v`.
    pub(crate) fn has_edge(&self, mesh: &Mesh, u: i32, v: i32) -> bool {
        for &ti in &self.0[u as usize] {
            let t = &mesh.triangles[ti as usize];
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
    use meshew_io::mesh::{Point, Triangle};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    fn square() -> Mesh {
        Mesh {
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
        }
    }

    #[test]
    fn build_lists_incident_triangles_and_skips_dead_ones() {
        let mut mesh = square();
        mesh.triangles[1].v[0] = -1; // dead triangle
        let v2t = V2t::build(&mesh);
        assert_eq!(v2t.tris_at(0), &[0]);
        assert_eq!(v2t.tris_at(1), &[0]);
        assert_eq!(v2t.tris_at(2), &[0]);
        assert!(v2t.tris_at(3).is_empty());
    }

    #[test]
    fn edge_lookup_covers_boundaries() {
        let mesh = square();
        let v2t = V2t::build(&mesh);
        assert!(v2t.has_edge(&mesh, 0, 2));
        assert!(!v2t.has_edge(&mesh, 1, 3));
    }

    #[test]
    fn drop_and_add_current_move_a_triangle_between_vertices() {
        let mut mesh = square();
        let mut v2t = V2t::build(&mesh);
        assert_eq!(v2t.tris_at(0), &[0, 1]);
        // Triangle 1 moves from [0, 2, 3] to [1, 2, 3].
        v2t.drop(1, &[0, 2, 3]);
        mesh.triangles[1].v = [1, 2, 3];
        v2t.add_current(&mesh, 1);
        assert_eq!(v2t.tris_at(0), &[0]);
        assert_eq!(v2t.tris_at(1), &[0, 1]);
        assert!(v2t.has_edge(&mesh, 1, 3));
    }
}
