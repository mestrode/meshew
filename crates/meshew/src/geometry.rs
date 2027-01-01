// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Geometry primitives transliterated from `tangle.cpp`.
#![allow(unused_assignments)]

use crate::predicates::{orient2d, orient2d_xy};
use meshew_io::mesh::{Mesh, Point, cpp_min};

pub(crate) const EPS_SCALE: f64 = 1e-10;
pub(crate) const CLOSE_ENOUGH: f64 = 1e-6;

/// Explicit replacement for the upstream mutable global EPS (R6). Born
/// in build_delaunay, where the Delaunay stage fixes the precision scale
/// from the bounding box; run_mesh_pipeline owns it and threads it
/// immutably through the stages.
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

pub(crate) fn tri_area(a: &Point, b: &Point, c: &Point) -> f64 {
    0.5 * orient2d(a, b, c).abs()
}

fn cpp_clamp(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if high < value {
        high
    } else {
        value
    }
}

/// The smallest interior angle of one triangle in degrees, with the
/// vendor's epsilon guard (a side shorter than "state.eps" reports
/// 0). Promoted from "pub(crate)" for the stats crate's weak spots
/// (issue #90): the displayed angle is the detector's own, never a
/// reimplementation.
pub fn min_angle(a: &Point, b: &Point, c: &Point, state: &PipelineState) -> f64 {
    let la = ((b.x - c.x) * (b.x - c.x) + (b.y - c.y) * (b.y - c.y)).sqrt();
    let lb = ((a.x - c.x) * (a.x - c.x) + (a.y - c.y) * (a.y - c.y)).sqrt();
    let lc = ((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)).sqrt();
    if la < state.eps || lb < state.eps || lc < state.eps {
        return 0.0;
    }
    let cos_a = cpp_clamp((lb * lb + lc * lc - la * la) / (2.0 * lb * lc), -1.0, 1.0);
    let cos_b = cpp_clamp((la * la + lc * lc - lb * lb) / (2.0 * la * lc), -1.0, 1.0);
    let cos_c = cpp_clamp((la * la + lb * lb - lc * lc) / (2.0 * la * lb), -1.0, 1.0);
    cpp_min(cpp_min(cos_a.acos(), cos_b.acos()), cos_c.acos()) * 180.0 / std::f64::consts::PI
}

/// Free-function form of the upstream `Mesh::locateTriangle` (`locate_triangle`
/// here, ADR 0007): the
/// body needs the exact predicates, which stay in the meshing core, and
/// inherent impls must live in the type's crate.
#[doc(hidden)]
pub fn locate_triangle(mesh: &Mesh, px: f64, py: f64, hint: i32, state: &PipelineState) -> i32 {
    if mesh.triangles.is_empty() {
        return -1;
    }
    let nt = mesh.triangles.len() as i32;
    let mut hint = hint;
    if hint < 0 || hint >= nt {
        hint = 0;
    }
    let mut cur = hint;
    for _step in 0..nt * 2 {
        let t = &mesh.triangles[cur as usize];
        if t.v[0] < 0 {
            cur = (cur + 1) % nt;
            continue;
        }
        let v0 = &mesh.vertices[t.v[0] as usize];
        let v1 = &mesh.vertices[t.v[1] as usize];
        let v2 = &mesh.vertices[t.v[2] as usize];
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
        let t = &mesh.triangles[i as usize];
        if t.v[0] < 0 {
            continue;
        }
        let v0 = &mesh.vertices[t.v[0] as usize];
        let v1 = &mesh.vertices[t.v[1] as usize];
        let v2 = &mesh.vertices[t.v[2] as usize];
        if orient2d_xy(v0.x, v0.y, v1.x, v1.y, px, py) >= -state.eps
            && orient2d_xy(v1.x, v1.y, v2.x, v2.y, px, py) >= -state.eps
            && orient2d_xy(v2.x, v2.y, v0.x, v0.y, px, py) >= -state.eps
        {
            return i;
        }
    }
    -1
}

pub(crate) fn lower_bound(values: &[f64], value: f64) -> usize {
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

pub(crate) fn upper_bound(values: &[f64], value: f64) -> usize {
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

#[allow(clippy::needless_bool)]
pub(crate) fn segs_cross(mesh: &Mesh, v1: i32, v2: i32, v3: i32, v4: i32) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::Triangle;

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
        assert_eq!(tri_area(&a, &b, &c).to_bits(), 2.0f64.to_bits());
        assert!((min_angle(&a, &b, &c, &PipelineState::default()) - 45.0).abs() < 1e-12);
    }

    #[test]
    fn triangle_location_covers_interior_and_miss() {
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
        mesh.rebuild_adjacency();
        let state = PipelineState::default();
        assert_eq!(locate_triangle(&mesh, 0.25, 0.75, 0, &state), 1);
        assert_eq!(locate_triangle(&mesh, 2.0, 2.0, 0, &state), -1);
    }

    #[test]
    fn binary_searches_cover_empty_exact_duplicate_and_out_of_range() {
        let empty: [f64; 0] = [];
        assert_eq!(lower_bound(&empty, 1.0), 0);
        assert_eq!(upper_bound(&empty, 1.0), 0);

        let values = [1.0, 2.0, 3.0];
        assert_eq!(lower_bound(&values, 2.0), 1);
        assert_eq!(upper_bound(&values, 2.0), 2);

        let duplicates = [1.0, 2.0, 2.0, 2.0, 3.0];
        assert_eq!(lower_bound(&duplicates, 2.0), 1);
        assert_eq!(upper_bound(&duplicates, 2.0), 4);

        assert_eq!(lower_bound(&values, 0.5), 0);
        assert_eq!(upper_bound(&values, 0.5), 0);
        assert_eq!(lower_bound(&values, 3.5), 3);
        assert_eq!(upper_bound(&values, 3.5), 3);
    }

    #[test]
    fn segs_cross_covers_crossing_touching_collinear_and_disjoint() {
        let mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(4.0, 4.0),
                point(0.0, 4.0),
                point(4.0, 0.0),
                point(2.0, 2.0),
                point(1.0, 1.0),
                point(3.0, 3.0),
                point(5.0, 6.0),
                point(6.0, 8.0),
            ],
            ..Mesh::default()
        };
        // Proper crossing: the two square diagonals intersect.
        assert!(segs_cross(&mesh, 0, 1, 2, 3));
        // Endpoint touching: a shared endpoint and a T-junction on the line.
        assert!(!segs_cross(&mesh, 0, 1, 1, 3));
        assert!(!segs_cross(&mesh, 0, 1, 4, 3));
        // Collinear overlap never crosses under the strict-sign rule.
        assert!(!segs_cross(&mesh, 0, 1, 5, 6));
        // Disjoint segments strictly on one side of the tested line.
        assert!(!segs_cross(&mesh, 0, 1, 7, 8));
    }
}
