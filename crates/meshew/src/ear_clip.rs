// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Ear-clipping triangulation of polygon boundaries, transliterated from
//! `tangle.cpp`; constraint enforcement uses it to re-triangulate the region
//! uncovered by crossed segments.

// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(clippy::needless_range_loop)]

use crate::predicates::orient2d;
use meshew_io::mesh::Mesh;

pub(crate) fn ear_clip(mesh: &Mesh, poly: &[i32]) -> Vec<[i32; 3]> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::Point;

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    fn mesh_of(vertices: &[(f64, f64)]) -> Mesh {
        Mesh {
            vertices: vertices.iter().map(|(x, y)| point(*x, *y)).collect(),
            ..Mesh::default()
        }
    }

    #[test]
    fn convex_square_pins_exact_triangle_order() {
        let mesh = mesh_of(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        assert_eq!(ear_clip(&mesh, &[0, 1, 2, 3]), vec![[3, 0, 1], [1, 2, 3]]);
    }

    #[test]
    fn concave_notch_pins_exact_triangle_order() {
        let mesh = mesh_of(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 1.0), (0.0, 4.0)]);
        assert_eq!(
            ear_clip(&mesh, &[0, 1, 2, 3, 4]),
            vec![[1, 2, 3], [0, 1, 3], [0, 3, 4]]
        );
    }

    #[test]
    fn collinear_vertex_on_an_edge_pins_exact_triangle_order() {
        let mesh = mesh_of(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert_eq!(
            ear_clip(&mesh, &[0, 1, 2, 3, 4]),
            vec![[4, 0, 1], [4, 1, 2], [2, 3, 4]]
        );
    }

    #[test]
    fn degenerate_collinear_polygon_clips_no_ear() {
        let mesh = mesh_of(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)]);
        assert_eq!(ear_clip(&mesh, &[0, 1, 2, 3]), Vec::<[i32; 3]>::new());
    }
}
