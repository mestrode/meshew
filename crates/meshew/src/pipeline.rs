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

use crate::clean::clean_pslg;
use crate::constraints::enforce_constraints;
use crate::delaunay::build_delaunay;
use crate::geometry::PipelineState;
use crate::insertion::insert_point_lawson;
use crate::jettison::jettison_unused;
use crate::pbc::{build_output_pairs, build_pbc_twin_from_cdt, extract_edges};
use crate::refine::refine_quality;
use crate::regions::{assign_regions, remove_holes};
use crate::reorder::reorder_rcm;
use crate::v2t::V2t;
use meshew_io::fem_reader::age_ring_problem;
use meshew_io::geometry::edge_key;
use meshew_io::mesh::{Mesh, Options, Point, Segment, TangleError, cpp_max, cpp_min};

fn split_unenforced_segments(
    mesh: &mut Mesh,
    opts: &Options,
    miss: &mut i32,
    state: &mut PipelineState,
) {
    for _split_round in 0..10 {
        if *miss <= 0 {
            break;
        }
        let v2t = V2t::build(mesh);
        let mut to_split = Vec::new();
        for i in 0..mesh.segments.len() {
            if v2t.has_edge(mesh, mesh.segments[i].v0, mesh.segments[i].v1) {
                continue;
            }
            to_split.push(i);
        }
        if to_split.is_empty() {
            break;
        }

        let mut seg_edges = mesh.segment_edge_set();
        let mut full_rebuild = false;
        let mut ins_affected = Vec::new();
        for ii in (0..to_split.len()).rev() {
            let si = to_split[ii];
            let seg = mesh.segments[si].clone();
            let mx = (mesh.vertices[seg.v0 as usize].x + mesh.vertices[seg.v1 as usize].x) / 2.0;
            let my = (mesh.vertices[seg.v0 as usize].y + mesh.vertices[seg.v1 as usize].y) / 2.0;
            let bm = mesh.vertices[seg.v0 as usize]
                .marker
                .max(mesh.vertices[seg.v1 as usize].marker);
            let mut mid_idx = -1;
            if !full_rebuild {
                let mid = Point {
                    x: mx,
                    y: my,
                    id: mesh.vertices.len() as i32,
                    marker: bm,
                    attribs: vec![],
                    lfs: -1.0,
                };
                ins_affected.clear();
                mid_idx = insert_point_lawson(
                    mesh,
                    &mid,
                    -1,
                    &seg_edges,
                    &mut ins_affected,
                    None,
                    0.0,
                    state,
                );
            }
            if mid_idx < 0 {
                full_rebuild = true;
                mid_idx = mesh.vertices.len() as i32;
                mesh.vertices.push(Point {
                    x: mx,
                    y: my,
                    id: mid_idx,
                    marker: bm,
                    attribs: vec![],
                    lfs: -1.0,
                });
            }
            let v0 = seg.v0;
            let v1 = seg.v1;
            let mk = seg.marker;
            let slfs = seg.lfs;
            let spt = seg.pbc_type;
            let sps = seg.pbc_side;
            mesh.segments[si] = Segment {
                v0,
                v1: mid_idx,
                marker: mk,
                lfs: slfs,
                pbc_type: spt,
                no_split: false,
                pbc_side: sps,
                pbc_partner: -1,
            };
            mesh.segments.insert(
                si + 1,
                Segment {
                    v0: mid_idx,
                    v1,
                    marker: mk,
                    lfs: slfs,
                    pbc_type: spt,
                    no_split: false,
                    pbc_side: sps,
                    pbc_partner: -1,
                },
            );
            seg_edges.remove(&edge_key(v0, v1));
            seg_edges.insert(edge_key(v0, mid_idx));
            seg_edges.insert(edge_key(mid_idx, v1));
        }
        if !opts.quiet {
            eprintln!(
                "  Split {} unenforced segments, {}",
                to_split.len(),
                if full_rebuild {
                    "rebuilding..."
                } else {
                    "re-enforcing..."
                }
            );
        }

        if full_rebuild {
            mesh.triangles.clear();
            *state = build_delaunay(mesh);
            mesh.rebuild_adjacency();
        }
        *miss = enforce_constraints(mesh, opts.quiet, state);
    }
}

fn compact_triangles(mesh: &mut Mesh) {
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

#[doc(hidden)]
pub fn run_mesh_pipeline(mesh: &mut Mesh, opts: &Options) -> Result<(), TangleError> {
    if mesh.vertices.len() < 3 {
        return Err(TangleError::Mesh(format!(
            "Error: nothing to mesh - the input has {} point(s); at least 3 are needed to form a triangle.",
            mesh.vertices.len()
        )));
    }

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

    if opts.pslg {
        let mut clean_tol = if opts.clean_pslg {
            opts.clean_tol
        } else {
            -2.0
        };
        clean_pslg(mesh, &mut clean_tol, opts.quiet);
    }

    for age in &mesh.age_defs {
        let why = age_ring_problem(age);
        if !why.is_empty() {
            return Err(TangleError::Mesh(format!(
                "Error: air-gap boundary '{}' cannot form a sliding band after merging near-duplicate nodes: {}.",
                age.name, why
            )));
        }
    }

    let mut state = build_delaunay(mesh);
    if !opts.quiet {
        eprintln!("Initial Delaunay: {} triangles", mesh.triangles.len());
    }

    mesh.rebuild_adjacency();
    if opts.pslg {
        let mut miss = enforce_constraints(mesh, opts.quiet, &state);
        split_unenforced_segments(mesh, opts, &mut miss, &mut state);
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

    build_pbc_twin_from_cdt(mesh);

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
        refine_quality(mesh, opts, n_input_verts, &state)?;
    }

    {
        let mut bad = 0;
        for si in 0..mesh.segments.len() {
            let s = &mesh.segments[si];
            if s.pbc_type < 0 {
                continue;
            }
            let ok = s.pbc_partner >= 0
                && (s.pbc_partner as usize) < mesh.segments.len()
                && mesh.segments[s.pbc_partner as usize].pbc_partner == si as i32
                && mesh.pbc_twin.contains_key(&s.v0)
                && mesh.pbc_twin.contains_key(&s.v1);
            if !ok {
                bad += 1;
            }
        }
        if bad > 0 {
            return Err(TangleError::Mesh(format!(
                "Error: {} (anti)periodic boundary segment(s) have no matching partner after refinement: the two sides of a periodic boundary were not meshed identically, so the boundary cannot be paired.",
                bad
            )));
        }
    }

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
        reorder_rcm(mesh, opts.quiet);
    }

    for p in &mut mesh.vertices {
        p.x += shift_x;
        p.y += shift_y;
    }

    if !opts.quiet {
        eprintln!(
            "Output: {} vertices, {} triangles",
            mesh.vertices.len(),
            mesh.triangles.len()
        );
    }
    Ok(())
}
