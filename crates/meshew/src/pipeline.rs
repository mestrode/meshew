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

use std::collections::{BTreeSet, HashSet};

use crate::clean::clean_pslg;
use crate::constraints::enforce_constraints;
use crate::cpp_sort::cpp_sort_by;
use crate::delaunay::build_delaunay;
use crate::geometry::PipelineState;
use crate::insertion::insert_point_lawson;
use crate::pbc::{build_pbc_twin_from_cdt, extract_edges};
use crate::refine::refine_quality;
use crate::regions::{assign_regions, remove_holes};
use meshew_io::fem_reader::age_ring_problem;
use meshew_io::geometry::edge_key;
use meshew_io::mesh::{
    Mesh, Options, PBCNodePair, Point, Segment, TangleError, Triangle, cpp_max, cpp_min,
};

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
        let mut v2t = vec![Vec::<i32>::new(); mesh.vertices.len()];
        for i in 0..mesh.triangles.len() as i32 {
            let t = &mesh.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                v2t[t.v[j] as usize].push(i);
            }
        }
        let mut to_split = Vec::new();
        for i in 0..mesh.segments.len() {
            if mesh.has_edge(mesh.segments[i].v0, mesh.segments[i].v1, &v2t) {
                continue;
            }
            to_split.push(i);
        }
        if to_split.is_empty() {
            break;
        }

        let mut seg_edges = HashSet::new();
        for s in &mesh.segments {
            seg_edges.insert(edge_key(s.v0, s.v1));
        }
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
            build_delaunay(mesh, state);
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

fn build_output_pairs(mesh: &mut Mesh) {
    let mut seen = BTreeSet::new();
    for si in 0..mesh.segments.len() {
        let s = mesh.segments[si].clone();
        if s.pbc_type < 0 || s.pbc_partner < 0 {
            continue;
        }
        let p = mesh.segments[s.pbc_partner as usize].clone();
        let ends = [(s.v0, p.v1), (s.v1, p.v0)];
        for (a, b) in ends {
            let key = ((a.min(b), a.max(b)), s.pbc_type);
            if seen.insert(key) {
                mesh.pbc_pairs.push(PBCNodePair {
                    node_a: a,
                    node_b: b,
                    type_: s.pbc_type,
                });
            }
        }
    }
}

fn jettison_unused(mesh: &mut Mesh) -> Result<(), TangleError> {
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

fn reorder_rcm(mesh: &mut Mesh, quiet: bool) {
    if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
        return;
    }
    let nv = mesh.vertices.len() as i32;
    let ne = mesh.triangles.len();

    let mut numcon = vec![0_i32; nv as usize];
    let mut total_edges = 0_i32;
    for t in &mesh.triangles {
        for j in 0..3 {
            numcon[t.v[j] as usize] += 1;
            numcon[t.v[(j + 1) % 3] as usize] += 1;
            total_edges += 1;
        }
    }

    let mut con = Vec::with_capacity(nv as usize);
    for i in 0..nv as usize {
        con.push(Vec::with_capacity(numcon[i] as usize));
    }
    for t in &mesh.triangles {
        for j in 0..3 {
            let n0 = t.v[j];
            let n1 = t.v[(j + 1) % 3];
            con[n0 as usize].push(n1);
            con[n1 as usize].push(n0);
        }
    }
    debug_assert_eq!(
        con.iter().map(Vec::len).sum::<usize>(),
        2 * total_edges as usize
    );

    for i in 0..nv as usize {
        cpp_sort_by(&mut con[i], |a, b| a < b);
        let mut k = 0;
        for j in 0..numcon[i] as usize {
            if j == 0 || con[i][j] != con[i][j - 1] {
                let value = con[i][j];
                con[i][k] = value;
                k += 1;
            }
        }
        con[i].truncate(k);
        numcon[i] = k as i32;
    }

    for i in 0..nv as usize {
        let mut list = std::mem::take(&mut con[i]);
        cpp_sort_by(&mut list, |a, b| numcon[*a as usize] < numcon[*b as usize]);
        con[i] = list;
    }

    let mut start_node = 0;
    for i in 1..nv as usize {
        if numcon[i] < numcon[start_node] {
            start_node = i;
        }
    }

    let mut newnum = vec![-1; nv as usize];
    let mut order = vec![-1; nv as usize];
    newnum[start_node] = 0;
    order[0] = start_node as i32;
    let mut n = 1_i32;
    let mut cur = 0_i32;
    while n < nv {
        if cur < n {
            let n0 = order[cur as usize];
            for i in 0..numcon[n0 as usize] as usize {
                let next = con[n0 as usize][i];
                if newnum[next as usize] < 0 {
                    newnum[next as usize] = n;
                    order[n as usize] = next;
                    n += 1;
                }
            }
            cur += 1;
        } else {
            let mut best = -1;
            for i in 0..nv as usize {
                if newnum[i] < 0 && (best < 0 || numcon[i] < numcon[best as usize]) {
                    best = i as i32;
                }
            }
            if best < 0 {
                break;
            }
            newnum[best as usize] = n;
            order[n as usize] = best;
            n += 1;
        }
    }

    for i in 0..nv as usize {
        newnum[i] = nv - 1 - newnum[i];
    }

    for t in &mut mesh.triangles {
        for j in 0..3 {
            t.v[j] = newnum[t.v[j] as usize];
        }
    }
    for e in &mut mesh.edges {
        e.0 = newnum[e.0 as usize];
        e.1 = newnum[e.1 as usize];
    }
    for s in &mut mesh.segments {
        s.v0 = newnum[s.v0 as usize];
        s.v1 = newnum[s.v1 as usize];
    }
    for p in &mut mesh.pbc_pairs {
        p.node_a = newnum[p.node_a as usize];
        p.node_b = newnum[p.node_b as usize];
    }
    for age in &mut mesh.age_defs {
        for nd in &mut age.inner_nodes {
            *nd = newnum[*nd as usize];
        }
        for nd in &mut age.outer_nodes {
            *nd = newnum[*nd as usize];
        }
    }

    for i in 0..nv as usize {
        while newnum[i] != i as i32 {
            let j = newnum[i] as usize;
            newnum.swap(i, j);
            mesh.vertices.swap(i, j);
        }
    }

    {
        let max_score = if nv > 0 { 3 * (nv - 1) } else { 0 };
        let mut cnt = vec![0_i32; (max_score + 2) as usize];
        for t in &mesh.triangles {
            let score = t.v[0] + t.v[1] + t.v[2];
            cnt[(score + 1) as usize] += 1;
        }
        for k in 1..=max_score + 1 {
            cnt[k as usize] += cnt[(k - 1) as usize];
        }
        let mut sorted = vec![Triangle::default(); ne];
        for t in &mesh.triangles {
            let score = t.v[0] + t.v[1] + t.v[2];
            let slot = cnt[score as usize] as usize;
            sorted[slot] = t.clone();
            cnt[score as usize] += 1;
        }
        mesh.triangles = sorted;
    }

    if !quiet {
        let mut bw = 0;
        let mut rowmin: Vec<i32> = (0..nv).collect();
        for t in &mesh.triangles {
            for j in 0..3 {
                let a = t.v[j];
                let b = t.v[(j + 1) % 3];
                if b < rowmin[a as usize] {
                    rowmin[a as usize] = b;
                }
                if a < rowmin[b as usize] {
                    rowmin[b as usize] = a;
                }
                let d = (a - b).abs();
                if d > bw {
                    bw = d;
                }
            }
        }
        let mut profile = 0_i64;
        for i in 0..nv as usize {
            profile += i as i64 - rowmin[i] as i64;
        }
        eprintln!(
            "  Reverse Cuthill-McKee: bandwidth={} profile={}",
            bw + 1,
            profile
        );
    }
}

#[doc(hidden)]
pub fn run_mesh_pipeline(
    mesh: &mut Mesh,
    opts: &Options,
    state: &mut PipelineState,
) -> Result<(), TangleError> {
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

    build_delaunay(mesh, state);
    if !opts.quiet {
        eprintln!("Initial Delaunay: {} triangles", mesh.triangles.len());
    }

    mesh.rebuild_adjacency();
    if opts.pslg {
        let mut miss = enforce_constraints(mesh, opts.quiet, state);
        split_unenforced_segments(mesh, opts, &mut miss, state);
        if miss > 0 {
            return Err(TangleError::Mesh(format!(
                "Error: {} segment(s) could not be enforced after repeated splitting (listed above as UNENFORCED).\nThe mesh would be unusable, so no output is written. Try -C\n(optionally with a larger tolerance) or repair the input\ngeometry near the listed segments.",
                miss
            )));
        }
    }

    if opts.pslg {
        remove_holes(mesh, opts, state);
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
            assign_regions(mesh, opts, state);
        }
    }

    let n_input_verts = mesh.vertices.len() as i32;

    if opts.quality || opts.area_limit {
        refine_quality(mesh, opts, n_input_verts, state)?;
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
