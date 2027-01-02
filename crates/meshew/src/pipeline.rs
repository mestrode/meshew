// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh pipeline stages 0-12 transliterated from 'tangle.cpp'.
#![allow(unused_assignments)]
// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(
    clippy::needless_range_loop,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::collapsible_if
)]

use crate::age::validate_age_defs;
use crate::clean::clean_pslg;
use crate::compact::compact_triangles;
use crate::constraints::{enforce_constraints, split_unenforced_segments};
use crate::delaunay::build_delaunay;
use crate::jettison::jettison_unused;
use crate::pbc::{build_output_pairs, build_pbc_twin_from_cdt, extract_edges, verify_pbc_pairs};
use crate::refine::refine_quality;
use crate::regions::{assign_regions, remove_holes};
use crate::reorder::reorder_rcm;
use crate::shift::{apply_shift, undo_shift};
use meshew_io::console::{ConsoleSink, LineEvent};
use meshew_io::mesh::{Mesh, Options, TangleError};

#[doc(hidden)]
pub fn run_mesh_pipeline(
    mesh: &mut Mesh,
    opts: &Options,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    if mesh.vertices.len() < 3 {
        return Err(TangleError::Mesh(format!(
            "Error: nothing to mesh - the input has {} point(s); at least 3 are needed to form a triangle.",
            mesh.vertices.len()
        )));
    }

    let (shift_x, shift_y) = apply_shift(mesh);

    if opts.pslg {
        let mut clean_tol = if opts.clean_pslg {
            opts.clean_tol
        } else {
            -2.0
        };
        clean_pslg(mesh, &mut clean_tol, opts.quiet, sink);
    }

    validate_age_defs(mesh)?;

    let mut state = build_delaunay(mesh, sink);
    if !opts.quiet {
        sink.emit(LineEvent::InitialDelaunay {
            triangles: mesh.triangles.len(),
        });
    }

    mesh.rebuild_adjacency();
    if opts.pslg {
        let mut miss = enforce_constraints(mesh, opts.quiet, &state, sink);
        split_unenforced_segments(mesh, opts, &mut miss, &mut state, sink);
        if miss > 0 {
            return Err(TangleError::Mesh(format!(
                "Error: {} segment(s) could not be enforced after repeated splitting (listed above as UNENFORCED).\nThe mesh would be unusable, so no output is written. Try -C\n(optionally with a larger tolerance) or repair the input\ngeometry near the listed segments.",
                miss
            )));
        }
    }

    if opts.pslg {
        remove_holes(mesh, opts, &state);
    }

    build_pbc_twin_from_cdt(mesh, sink);

    {
        let mut region_areas = false;
        if opts.area_limit && !(opts.max_area > 0.0) {
            for r in &mesh.regions {
                if r.max_area > 0.0 {
                    region_areas = true;
                    break;
                }
            }
        }
        if opts.regions || region_areas {
            assign_regions(mesh, opts, &state);
        }
    }

    let n_input_verts = mesh.vertices.len() as i32;

    if opts.quality || opts.area_limit {
        refine_quality(mesh, opts, n_input_verts, &state, sink)?;
    }

    verify_pbc_pairs(mesh)?;

    compact_triangles(mesh);
    if mesh.triangles.is_empty() {
        return Err(TangleError::Mesh(
            "Error: no mesh was generated - the input encloses no area.\nCheck for points that are all collinear or coincident, or for\nboundary segments that do not enclose a region.".to_string(),
        ));
    }

    if opts.edges {
        extract_edges(mesh);
    }

    build_output_pairs(mesh);

    if opts.jettison {
        jettison_unused(mesh)?;
    }

    if opts.reorder && !mesh.vertices.is_empty() && !mesh.triangles.is_empty() {
        reorder_rcm(mesh, opts.quiet, sink);
    }

    undo_shift(mesh, shift_x, shift_y);

    if !opts.quiet {
        sink.emit(LineEvent::OutputCounts {
            vertices: mesh.vertices.len(),
            triangles: mesh.triangles.len(),
        });
    }
    Ok(())
}
