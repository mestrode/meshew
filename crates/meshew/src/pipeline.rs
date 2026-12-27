// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh pipeline stages 0-12 transliterated from 'tangle.cpp'.

#![allow(non_snake_case)]
#![allow(unused_assignments)]
// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(
    clippy::needless_range_loop,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::collapsible_if
)]

use std::collections::{BTreeSet, HashSet};

use crate::clean::cleanPSLG;
use crate::constraints::enforceConstraints;
use crate::cpp_sort::cppSortBy;
use crate::delaunay::buildDelaunay;
use crate::fem_reader::ageRingProblem;
use crate::geometry::{PipelineState, edgeKey};
use crate::insertion::insertPointLawson;
use crate::mesh::{
    Mesh, Options, PBCNodePair, Point, Segment, TangleStatus, Triangle, cppMax, cppMin,
};
use crate::pbc::{buildPbcTwinFromCDT, extractEdges};
use crate::refine::refineQuality;
use crate::regions::{assignRegions, removeHoles};

fn splitUnenforcedSegments(
    mesh: &mut Mesh,
    opts: &Options,
    miss: &mut i32,
    state: &mut PipelineState,
) {
    for _splitRound in 0..10 {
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
        let mut toSplit = Vec::new();
        for i in 0..mesh.segments.len() {
            if mesh.hasEdge(mesh.segments[i].v0, mesh.segments[i].v1, &v2t) {
                continue;
            }
            toSplit.push(i);
        }
        if toSplit.is_empty() {
            break;
        }

        let mut segEdges = HashSet::new();
        for s in &mesh.segments {
            segEdges.insert(edgeKey(s.v0, s.v1));
        }
        let mut fullRebuild = false;
        let mut insAffected = Vec::new();
        for ii in (0..toSplit.len()).rev() {
            let si = toSplit[ii];
            let seg = mesh.segments[si].clone();
            let mx = (mesh.vertices[seg.v0 as usize].x + mesh.vertices[seg.v1 as usize].x) / 2.0;
            let my = (mesh.vertices[seg.v0 as usize].y + mesh.vertices[seg.v1 as usize].y) / 2.0;
            let bm = mesh.vertices[seg.v0 as usize]
                .marker
                .max(mesh.vertices[seg.v1 as usize].marker);
            let mut midIdx = -1;
            if !fullRebuild {
                let mid = Point {
                    x: mx,
                    y: my,
                    id: mesh.vertices.len() as i32,
                    marker: bm,
                    attribs: vec![],
                    lfs: -1.0,
                };
                insAffected.clear();
                midIdx = insertPointLawson(
                    mesh,
                    &mid,
                    -1,
                    &segEdges,
                    &mut insAffected,
                    None,
                    0.0,
                    state,
                );
            }
            if midIdx < 0 {
                fullRebuild = true;
                midIdx = mesh.vertices.len() as i32;
                mesh.vertices.push(Point {
                    x: mx,
                    y: my,
                    id: midIdx,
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
                v1: midIdx,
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
                    v0: midIdx,
                    v1,
                    marker: mk,
                    lfs: slfs,
                    pbc_type: spt,
                    no_split: false,
                    pbc_side: sps,
                    pbc_partner: -1,
                },
            );
            segEdges.remove(&edgeKey(v0, v1));
            segEdges.insert(edgeKey(v0, midIdx));
            segEdges.insert(edgeKey(midIdx, v1));
        }
        if !opts.quiet {
            eprintln!(
                "  Split {} unenforced segments, {}",
                toSplit.len(),
                if fullRebuild {
                    "rebuilding..."
                } else {
                    "re-enforcing..."
                }
            );
        }

        if fullRebuild {
            mesh.triangles.clear();
            buildDelaunay(mesh, state);
            mesh.rebuildAdjacency();
        }
        *miss = enforceConstraints(mesh, opts.quiet, state);
    }
}

fn compactTriangles(mesh: &mut Mesh) {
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

fn buildOutputPairs(mesh: &mut Mesh) {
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

fn jettisonUnused(mesh: &mut Mesh) -> Result<(), TangleStatus> {
    let mut used = vec![false; mesh.vertices.len()];
    for t in &mesh.triangles {
        used[t.v[0] as usize] = true;
        used[t.v[1] as usize] = true;
        used[t.v[2] as usize] = true;
    }
    let mut vremap = vec![-1; mesh.vertices.len()];
    let mut newPts = Vec::new();
    for i in 0..mesh.vertices.len() {
        if used[i] {
            vremap[i] = newPts.len() as i32;
            newPts.push(mesh.vertices[i].clone());
        }
    }
    mesh.vertices = newPts;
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
    let mut segRemap = vec![-1; mesh.segments.len()];
    for i in 0..mesh.segments.len() {
        let mut s = mesh.segments[i].clone();
        let a = vremap[s.v0 as usize];
        let b = vremap[s.v1 as usize];
        if a < 0 || b < 0 {
            continue;
        }
        s.v0 = a;
        s.v1 = b;
        segRemap[i] = w as i32;
        mesh.segments[w] = s;
        w += 1;
    }
    mesh.segments.truncate(w);
    for s in &mut mesh.segments {
        if s.pbc_partner >= 0 {
            s.pbc_partner = segRemap[s.pbc_partner as usize];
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
        for ring in [&mut age.innerNodes, &mut age.outerNodes] {
            for nd in ring.iter_mut() {
                *nd = vremap[*nd as usize];
                if *nd < 0 {
                    eprintln!(
                        "Error: air-gap boundary '{}' has a node that is on no element: the band must have mesh on both sides.",
                        age.name
                    );
                    return Err(TangleStatus::TANGLE_ERR_MESH);
                }
            }
        }
    }
    Ok(())
}

fn reorderRcm(mesh: &mut Mesh, quiet: bool) {
    if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
        return;
    }
    let nv = mesh.vertices.len() as i32;
    let ne = mesh.triangles.len();

    let mut numcon = vec![0_i32; nv as usize];
    let mut totalEdges = 0_i32;
    for t in &mesh.triangles {
        for j in 0..3 {
            numcon[t.v[j] as usize] += 1;
            numcon[t.v[(j + 1) % 3] as usize] += 1;
            totalEdges += 1;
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
        2 * totalEdges as usize
    );

    for i in 0..nv as usize {
        cppSortBy(&mut con[i], |a, b| a < b);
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
        cppSortBy(&mut list, |a, b| numcon[*a as usize] < numcon[*b as usize]);
        con[i] = list;
    }

    let mut startNode = 0;
    for i in 1..nv as usize {
        if numcon[i] < numcon[startNode] {
            startNode = i;
        }
    }

    let mut newnum = vec![-1; nv as usize];
    let mut order = vec![-1; nv as usize];
    newnum[startNode] = 0;
    order[0] = startNode as i32;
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
        for nd in &mut age.innerNodes {
            *nd = newnum[*nd as usize];
        }
        for nd in &mut age.outerNodes {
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
        let maxScore = if nv > 0 { 3 * (nv - 1) } else { 0 };
        let mut cnt = vec![0_i32; (maxScore + 2) as usize];
        for t in &mesh.triangles {
            let score = t.v[0] + t.v[1] + t.v[2];
            cnt[(score + 1) as usize] += 1;
        }
        for k in 1..=maxScore + 1 {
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
pub fn runMeshPipeline(mesh: &mut Mesh, opts: &Options, state: &mut PipelineState) -> TangleStatus {
    if mesh.vertices.len() < 3 {
        eprintln!(
            "Error: nothing to mesh - the input has {} point(s); at least 3 are needed to form a triangle.",
            mesh.vertices.len()
        );
        return TangleStatus::TANGLE_ERR_MESH;
    }

    let mut shiftX = 0.0;
    let mut shiftY = 0.0;
    if !mesh.vertices.is_empty() {
        let mut minX = mesh.vertices[0].x;
        let mut maxX = minX;
        let mut minY = mesh.vertices[0].y;
        let mut maxY = minY;
        for p in &mesh.vertices {
            minX = cppMin(minX, p.x);
            maxX = cppMax(maxX, p.x);
            minY = cppMin(minY, p.y);
            maxY = cppMax(maxY, p.y);
        }
        shiftX = (minX + maxX) * 0.5;
        shiftY = (minY + maxY) * 0.5;
        for p in &mut mesh.vertices {
            p.x -= shiftX;
            p.y -= shiftY;
        }
        for h in &mut mesh.holes {
            h.x -= shiftX;
            h.y -= shiftY;
        }
        for r in &mut mesh.regions {
            r.x -= shiftX;
            r.y -= shiftY;
        }
    }

    if opts.pslg {
        let mut cleanTol = if opts.clean_pslg {
            opts.clean_tol
        } else {
            -2.0
        };
        cleanPSLG(mesh, &mut cleanTol, opts.quiet);
    }

    for age in &mesh.age_defs {
        let why = ageRingProblem(age);
        if !why.is_empty() {
            eprintln!(
                "Error: air-gap boundary '{}' cannot form a sliding band after merging near-duplicate nodes: {}.",
                age.name, why
            );
            return TangleStatus::TANGLE_ERR_MESH;
        }
    }

    buildDelaunay(mesh, state);
    if !opts.quiet {
        eprintln!("Initial Delaunay: {} triangles", mesh.triangles.len());
    }

    mesh.rebuildAdjacency();
    if opts.pslg {
        let mut miss = enforceConstraints(mesh, opts.quiet, state);
        splitUnenforcedSegments(mesh, opts, &mut miss, state);
        if miss > 0 {
            eprintln!(
                "Error: {} segment(s) could not be enforced after repeated splitting (listed above as UNENFORCED).\nThe mesh would be unusable, so no output is written. Try -C\n(optionally with a larger tolerance) or repair the input\ngeometry near the listed segments.",
                miss
            );
            return TangleStatus::TANGLE_ERR_MESH;
        }
    }

    if opts.pslg {
        removeHoles(mesh, opts, state);
    }

    buildPbcTwinFromCDT(mesh);

    {
        let mut regionAreas = false;
        if opts.area_limit && !(opts.max_area > 0.0) {
            for r in &mesh.regions {
                if r.max_area > 0.0 {
                    regionAreas = true;
                    break;
                }
            }
        }
        if opts.regions || regionAreas {
            assignRegions(mesh, opts, state);
        }
    }

    let nInputVerts = mesh.vertices.len() as i32;

    if opts.quality || opts.area_limit {
        if !refineQuality(mesh, opts, nInputVerts, state) {
            return TangleStatus::TANGLE_ERR_MESH;
        }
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
            eprintln!(
                "Error: {} (anti)periodic boundary segment(s) have no matching partner after refinement: the two sides of a periodic boundary were not meshed identically, so the boundary cannot be paired.",
                bad
            );
            return TangleStatus::TANGLE_ERR_MESH;
        }
    }

    compactTriangles(mesh);
    if mesh.triangles.is_empty() {
        eprintln!(
            "Error: no mesh was generated - the input encloses no area.\nCheck for points that are all collinear or coincident, or for\nboundary segments that do not enclose a region."
        );
        return TangleStatus::TANGLE_ERR_MESH;
    }

    if opts.edges {
        extractEdges(mesh);
    }

    buildOutputPairs(mesh);

    if opts.jettison {
        if jettisonUnused(mesh).is_err() {
            return TangleStatus::TANGLE_ERR_MESH;
        }
    }

    if opts.reorder && !mesh.vertices.is_empty() && !mesh.triangles.is_empty() {
        reorderRcm(mesh, opts.quiet);
    }

    for p in &mut mesh.vertices {
        p.x += shiftX;
        p.y += shiftY;
    }

    if !opts.quiet {
        eprintln!(
            "Output: {} vertices, {} triangles",
            mesh.vertices.len(),
            mesh.triangles.len()
        );
    }
    TangleStatus::TANGLE_OK
}
