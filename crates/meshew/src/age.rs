// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Air-gap boundary (AGE) validation transliterated from 'tangle.cpp'
//! (the pipeline's age_ring_problem loop before the initial Delaunay;
//! ADR 0021 amendment, issue #106). Pure movement out of pipeline.rs;
//! the body is unchanged.

use meshew_io::fem_reader::age_ring_problem;
use meshew_io::mesh::{Mesh, TangleError};

pub(crate) fn validate_age_defs(mesh: &Mesh) -> Result<(), TangleError> {
    for age in &mesh.age_defs {
        let why = age_ring_problem(age);
        if !why.is_empty() {
            return Err(TangleError::Mesh(format!(
                "Error: air-gap boundary '{}' cannot form a sliding band after merging near-duplicate nodes: {}.",
                age.name, why
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::{AGEDef, TangleStatus};

    /// A quarter-circle ring with two node pairs: the arc spans 90
    /// degrees, so four copies tile the full circle.
    fn quarter_ring() -> AGEDef {
        AGEDef {
            name: "ring".to_string(),
            n: 2,
            inner_nodes: vec![0, 1],
            outer_nodes: vec![2, 3],
            total_arc_length: 90.0,
            ..AGEDef::default()
        }
    }

    #[test]
    fn tiling_ring_passes_validation() {
        let mut mesh = Mesh::default();
        mesh.age_defs.push(quarter_ring());
        assert!(validate_age_defs(&mesh).is_ok());
    }

    #[test]
    fn mismatched_ring_node_counts_refuse_with_the_byte_stable_text() {
        let mut mesh = Mesh::default();
        let mut age = quarter_ring();
        age.outer_nodes = vec![2];
        mesh.age_defs.push(age);
        let error = validate_age_defs(&mesh).unwrap_err();
        assert_eq!(
            error.message(),
            "Error: air-gap boundary 'ring' cannot form a sliding band after merging near-duplicate nodes: its inner and outer arcs carry different numbers of nodes (2 vs 1)."
        );
        assert_eq!(error.status(), TangleStatus::TangleErrMesh);
    }

    #[test]
    fn non_tiling_arc_span_refuses_with_the_byte_stable_text() {
        let mut mesh = Mesh::default();
        let mut age = quarter_ring();
        age.total_arc_length = 100.0;
        mesh.age_defs.push(age);
        let error = validate_age_defs(&mesh).unwrap_err();
        assert_eq!(
            error.message(),
            "Error: air-gap boundary 'ring' cannot form a sliding band after merging near-duplicate nodes: it spans 100 degrees, which does not tile a full circle (360 / span must be a whole number of copies)."
        );
        assert_eq!(error.status(), TangleStatus::TangleErrMesh);
    }
}
