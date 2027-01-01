// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Coordinate shift round trip transliterated from 'tangle.cpp' (the
//! pipeline's bounding-box centering before meshing and its undo before
//! output; ADR 0021 amendment, issue #106). Pure movement out of
//! pipeline.rs; the body is unchanged.

use meshew_io::mesh::{Mesh, cpp_max, cpp_min};

pub(crate) fn apply_shift(mesh: &mut Mesh) -> (f64, f64) {
    let mut shift_x = 0.0;
    let mut shift_y = 0.0;
    if !mesh.vertices.is_empty() {
        let mut min_x = mesh.vertices[0].x;
        let mut max_x = min_x;
        let mut min_y = mesh.vertices[0].y;
        let mut max_y = min_y;
        for p in &mesh.vertices {
            min_x = cpp_min(min_x, p.x);
            max_x = cpp_max(max_x, p.x);
            min_y = cpp_min(min_y, p.y);
            max_y = cpp_max(max_y, p.y);
        }
        shift_x = (min_x + max_x) * 0.5;
        shift_y = (min_y + max_y) * 0.5;
        for p in &mut mesh.vertices {
            p.x -= shift_x;
            p.y -= shift_y;
        }
        for h in &mut mesh.holes {
            h.x -= shift_x;
            h.y -= shift_y;
        }
        for r in &mut mesh.regions {
            r.x -= shift_x;
            r.y -= shift_y;
        }
    }
    (shift_x, shift_y)
}

pub(crate) fn undo_shift(mesh: &mut Mesh, shift_x: f64, shift_y: f64) {
    for p in &mut mesh.vertices {
        p.x += shift_x;
        p.y += shift_y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::{Hole, Point, Region};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    fn hole(x: f64, y: f64) -> Hole {
        Hole { x, y }
    }

    fn region(x: f64, y: f64) -> Region {
        Region {
            x,
            y,
            attrib: 1.0,
            max_area: 0.0,
        }
    }

    /// A mesh whose bounding box is not centered at the origin, with a
    /// hole and a region that must travel with the vertices.
    fn offset_mesh() -> Mesh {
        Mesh {
            vertices: vec![point(11.0, 7.0), point(13.0, 7.0), point(11.0, 9.0)],
            holes: vec![hole(12.0, 8.0)],
            regions: vec![region(12.0, 7.5)],
            ..Mesh::default()
        }
    }

    #[test]
    fn shift_round_trip_covers_vertices_holes_and_regions() {
        let mut mesh = offset_mesh();
        let (shift_x, shift_y) = apply_shift(&mut mesh);
        // the bounding box (11..13, 7..9) centers on (12, 8)
        assert_eq!((shift_x, shift_y), (12.0, 8.0));
        assert_eq!(mesh.vertices[0], point(-1.0, -1.0));
        assert_eq!(mesh.vertices[1], point(1.0, -1.0));
        assert_eq!(mesh.vertices[2], point(-1.0, 1.0));
        assert_eq!(mesh.holes[0], hole(0.0, 0.0));
        assert_eq!(mesh.regions[0], region(0.0, -0.5));
        undo_shift(&mut mesh, shift_x, shift_y);
        // the round trip restores the vertices bit-exactly (R7)
        assert_eq!(mesh.vertices[0], point(11.0, 7.0));
        assert_eq!(mesh.vertices[1], point(13.0, 7.0));
        assert_eq!(mesh.vertices[2], point(11.0, 9.0));
        // the undo is vertex-only: holes and regions stay shifted
        assert_eq!(mesh.holes[0], hole(0.0, 0.0));
        assert_eq!(mesh.regions[0], region(0.0, -0.5));
    }

    #[test]
    fn empty_mesh_shifts_nothing_and_reports_zero() {
        let mut mesh = Mesh::default();
        let (shift_x, shift_y) = apply_shift(&mut mesh);
        assert_eq!((shift_x, shift_y), (0.0, 0.0));
        undo_shift(&mut mesh, shift_x, shift_y);
        assert!(mesh.vertices.is_empty());
    }
}
