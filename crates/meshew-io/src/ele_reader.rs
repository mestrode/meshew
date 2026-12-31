// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The .ele result-file reader (issue #82, ADR 0022): a meshew-native
//! extension with no vendor counterpart — upstream tangle writes .ele
//! files but never reads them. Fills the interchange Mesh's triangles
//! over vertices a `read_node_file` call already loaded, for the post-hoc
//! statistics path. Parsing is self-contained on purpose: the .ele body
//! is three integers plus one optional g17 attribute per line, so it
//! needs none of the transliterated scanner machinery.

use std::fs;

use crate::mesh::{Mesh, TangleError, Triangle};

/// Reads a tangle-written .ele file into `mesh.triangles`.
///
/// The vertex references are positions in the companion .node file,
/// numbered from the same base as the .node id column (tangle writes
/// both 1-based by default and 0-based under -z); the base is taken
/// from the first loaded vertex's id. The optional attribute column
/// lands in `region_attrib`, mirroring `write_ele_file`.
pub fn read_ele_file(filename: &str, mesh: &mut Mesh) -> Result<(), TangleError> {
    let body = fs::read_to_string(filename)
        .map_err(|_| TangleError::NoFile(format!("Cannot open {filename}")))?;
    if mesh.vertices.is_empty() {
        return Err(TangleError::Parse(format!(
            "Cannot read {filename}: no vertices loaded; read the .node file first"
        )));
    }
    let offset = mesh.vertices[0].id;
    let n_vertices = mesh.vertices.len() as i32;

    let mut lines = body.lines().filter(|line| !line.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| parse_error(filename, "missing header"))?;
    let mut header_fields = header.split_whitespace();
    let n_triangles = parse_field(filename, header_fields.next(), "triangle count")?;
    let nodes_per_triangle = parse_field(filename, header_fields.next(), "nodes per triangle")?;
    let n_attribs = parse_field(filename, header_fields.next(), "attribute count")?;
    if nodes_per_triangle != 3 {
        return Err(TangleError::Parse(format!(
            "Cannot read {filename}: {nodes_per_triangle} nodes per triangle, expected 3"
        )));
    }

    mesh.triangles.clear();
    mesh.triangles.reserve(n_triangles.unsigned_abs() as usize);
    for line in lines.take(n_triangles.unsigned_abs() as usize) {
        let mut fields = line.split_whitespace();
        // The triangle id column defines nothing the reader needs: the
        // line order is the triangle position.
        let _id = fields.next();
        let mut v = [0; 3];
        for slot in &mut v {
            let raw = parse_field(filename, fields.next(), "vertex reference")?;
            let position = raw - offset;
            if position < 0 || position >= n_vertices {
                return Err(TangleError::Parse(format!(
                    "Cannot read {filename}: vertex reference {raw} is out of range"
                )));
            }
            *slot = position;
        }
        let mut triangle = Triangle {
            v,
            ..Triangle::default()
        };
        if n_attribs > 0
            && let Some(attrib) = fields.next()
        {
            triangle.region_attrib = attrib
                .parse::<f64>()
                .map_err(|_| parse_error(filename, "triangle attribute"))?;
        }
        mesh.triangles.push(triangle);
    }
    if mesh.triangles.len() != n_triangles.unsigned_abs() as usize {
        return Err(TangleError::Parse(format!(
            "Cannot read {filename}: header promises {n_triangles} triangles, found {}",
            mesh.triangles.len()
        )));
    }
    Ok(())
}

fn parse_field(filename: &str, raw: Option<&str>, what: &str) -> Result<i32, TangleError> {
    raw.ok_or_else(|| parse_error(filename, what))?
        .parse::<i32>()
        .map_err(|_| parse_error(filename, what))
}

fn parse_error(filename: &str, what: &str) -> TangleError {
    TangleError::Parse(format!("Cannot read {filename}: invalid {what}"))
}
