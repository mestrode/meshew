// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Triangle compaction transliterated from 'tangle.cpp' (the
//! pipeline's dead-triangle squeeze between the PBC partner check and
//! the empty-mesh refusal; ADR 0021 amendment, issue #106). Pure
//! movement out of pipeline.rs; the body is unchanged.

// Stage 0 preserves C++ control flow and index loops.
#![allow(clippy::needless_range_loop)]

use meshew_io::mesh::Mesh;

pub(crate) fn compact_triangles(mesh: &mut Mesh) {
    let mut remap = vec![-1; mesh.triangles.len()];
    let mut live = Vec::with_capacity(mesh.triangles.len());
    for i in 0..mesh.triangles.len() {
        if mesh.triangles[i].v[0] >= 0 {
            remap[i] = live.len() as i32;
            live.push(mesh.triangles[i].clone());
        }
    }
    for t in &mut live {
        for j in 0..3 {
            if t.neighbors[j] >= 0 {
                t.neighbors[j] = remap[t.neighbors[j] as usize];
            }
        }
    }
    mesh.triangles = live;
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::Triangle;

    fn tri(v: [i32; 3], neighbors: [i32; 3]) -> Triangle {
        Triangle {
            v,
            neighbors,
            ..Triangle::default()
        }
    }

    #[test]
    fn dead_triangles_drop_and_neighbor_references_remap() {
        // triangle 1 is dead (v[0] < 0); the live triangles reference it
        // and each other, so the squeeze must remap live-to-live slots
        // and collapse the dead reference to -1.
        let mut mesh = Mesh {
            triangles: vec![
                tri([0, 1, 2], [2, -1, -1]),
                tri([-1, -1, -1], [-1, -1, -1]),
                tri([2, 3, 0], [1, -1, 0]),
            ],
            ..Mesh::default()
        };
        compact_triangles(&mut mesh);
        assert_eq!(mesh.triangles.len(), 2);
        // live order is preserved: old slot 0 first, old slot 2 second
        assert_eq!(mesh.triangles[0].v, [0, 1, 2]);
        assert_eq!(mesh.triangles[1].v, [2, 3, 0]);
        // old slot 2 -> live slot 1
        assert_eq!(mesh.triangles[0].neighbors, [1, -1, -1]);
        // old slot 1 (dead) -> -1, old slot 0 -> live slot 0
        assert_eq!(mesh.triangles[1].neighbors, [-1, -1, 0]);
    }
}
