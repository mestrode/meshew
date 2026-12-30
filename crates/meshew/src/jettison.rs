// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Jettison of vertices on no triangle transliterated from 'tangle.cpp'
//! (the -j switch's pipeline tail stage; ADR 0021). Pure movement out of
//! pipeline.rs; the body is unchanged.

use meshew_io::mesh::{Mesh, TangleError};

#[doc(hidden)]
pub fn jettison_unused(mesh: &mut Mesh) -> Result<(), TangleError> {
    let mut used = vec![false; mesh.vertices.len()];
    for t in &mesh.triangles {
        used[t.v[0] as usize] = true;
        used[t.v[1] as usize] = true;
        used[t.v[2] as usize] = true;
    }
    let mut vremap = vec![-1; mesh.vertices.len()];
    let mut new_pts = Vec::new();
    for i in 0..mesh.vertices.len() {
        if used[i] {
            vremap[i] = new_pts.len() as i32;
            new_pts.push(mesh.vertices[i].clone());
        }
    }
    mesh.vertices = new_pts;
    for t in &mut mesh.triangles {
        t.v[0] = vremap[t.v[0] as usize];
        t.v[1] = vremap[t.v[1] as usize];
        t.v[2] = vremap[t.v[2] as usize];
    }
    for e in &mut mesh.edges {
        e.0 = vremap[e.0 as usize];
        e.1 = vremap[e.1 as usize];
    }

    let mut w = 0;
    let mut seg_remap = vec![-1; mesh.segments.len()];
    for i in 0..mesh.segments.len() {
        let mut s = mesh.segments[i].clone();
        let a = vremap[s.v0 as usize];
        let b = vremap[s.v1 as usize];
        if a < 0 || b < 0 {
            continue;
        }
        s.v0 = a;
        s.v1 = b;
        seg_remap[i] = w as i32;
        mesh.segments[w] = s;
        w += 1;
    }
    mesh.segments.truncate(w);
    for s in &mut mesh.segments {
        if s.pbc_partner >= 0 {
            s.pbc_partner = seg_remap[s.pbc_partner as usize];
        }
    }
    w = 0;
    for i in 0..mesh.pbc_pairs.len() {
        let mut p = mesh.pbc_pairs[i];
        let a = vremap[p.node_a as usize];
        let b = vremap[p.node_b as usize];
        if a < 0 || b < 0 {
            continue;
        }
        p.node_a = a;
        p.node_b = b;
        mesh.pbc_pairs[w] = p;
        w += 1;
    }
    mesh.pbc_pairs.truncate(w);

    for age in &mut mesh.age_defs {
        for ring in [&mut age.inner_nodes, &mut age.outer_nodes] {
            for nd in ring.iter_mut() {
                *nd = vremap[*nd as usize];
                if *nd < 0 {
                    return Err(TangleError::Mesh(format!(
                        "Error: air-gap boundary '{}' has a node that is on no element: the band must have mesh on both sides.",
                        age.name
                    )));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::{AGEDef, PBCNodePair, Point, Segment, TangleStatus, Triangle};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    #[test]
    fn unused_vertices_drop_and_every_list_compacts() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(0.5, 1.0),
                point(9.0, 9.0),
            ],
            triangles: vec![Triangle {
                v: [0, 1, 2],
                ..Triangle::default()
            }],
            segments: vec![
                Segment {
                    v0: 0,
                    v1: 1,
                    ..Segment::default()
                },
                Segment {
                    v0: 3,
                    v1: 1,
                    ..Segment::default()
                },
            ],
            edges: vec![(1, 2)],
            pbc_pairs: vec![PBCNodePair {
                node_a: 3,
                node_b: 1,
                type_: 1,
            }],
            ..Mesh::default()
        };
        mesh.segments[0].pbc_partner = 1;
        mesh.segments[1].pbc_partner = 0;
        jettison_unused(&mut mesh).expect("jettison");
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.vertices[2], point(0.5, 1.0));
        assert_eq!(mesh.triangles[0].v, [0, 1, 2]);
        assert_eq!(mesh.edges, vec![(1, 2)]);
        // the segment that lost an endpoint is dropped, not kept with -1
        assert_eq!(mesh.segments.len(), 1);
        assert_eq!(mesh.segments[0].v0, 0);
        assert_eq!(mesh.segments[0].v1, 1);
        // the dropped partner leaves no dangling index
        assert_eq!(mesh.segments[0].pbc_partner, -1);
        // the periodic pair that lost its unused node is dropped
        assert!(mesh.pbc_pairs.is_empty());
    }

    #[test]
    fn age_node_on_no_element_is_the_byte_stable_refusal() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(0.5, 1.0),
                point(9.0, 9.0),
            ],
            triangles: vec![Triangle {
                v: [0, 1, 2],
                ..Triangle::default()
            }],
            age_defs: vec![AGEDef {
                name: "ring".to_string(),
                inner_nodes: vec![0, 3],
                outer_nodes: vec![1, 2],
                ..AGEDef::default()
            }],
            ..Mesh::default()
        };
        let error = jettison_unused(&mut mesh).unwrap_err();
        assert_eq!(
            error.message(),
            "Error: air-gap boundary 'ring' has a node that is on no element: the band must have mesh on both sides."
        );
        assert_eq!(error.status(), TangleStatus::TangleErrMesh);
    }
}
