// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Periodic-boundary pairing and edge extraction from 'tangle.cpp'.

#![allow(non_snake_case)]
// Stage 0 preserves the C++ nesting and index loops.
#![allow(clippy::collapsible_if, clippy::needless_range_loop)]

use std::collections::{BTreeMap, BTreeSet};

use meshew_io::geometry::edgeKey;
use meshew_io::mesh::Mesh;

fn buildDirectedChain(mesh: &Mesh, segIndices: &[i32]) -> Vec<i32> {
    if segIndices.is_empty() {
        return vec![];
    }
    let mut fromV0: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    let mut degree: BTreeMap<i32, i32> = BTreeMap::new();
    for &si in segIndices {
        let s = &mesh.segments[si as usize];
        fromV0.entry(s.v0).or_default().push(si);
        *degree.entry(s.v0).or_default() += 1;
        *degree.entry(s.v1).or_default() += 1;
    }
    let mut startNode = -1;
    for &si in segIndices {
        let v0 = mesh.segments[si as usize].v0;
        if degree.get(&v0).copied().unwrap_or(0) == 1 {
            startNode = v0;
            break;
        }
    }
    if startNode < 0 {
        for &si in segIndices {
            let v1 = mesh.segments[si as usize].v1;
            if degree.get(&v1).copied().unwrap_or(0) == 1 {
                startNode = v1;
                break;
            }
        }
    }
    if startNode < 0 {
        return vec![];
    }
    let mut chain = vec![startNode];
    let mut visited = BTreeSet::new();
    let mut curNode = startNode;
    loop {
        let mut found = false;
        let outgoing = fromV0.entry(curNode).or_default().clone();
        for si in outgoing {
            if visited.contains(&si) {
                continue;
            }
            visited.insert(si);
            chain.push(mesh.segments[si as usize].v1);
            curNode = mesh.segments[si as usize].v1;
            found = true;
            break;
        }
        if !found {
            for &si in segIndices {
                if visited.contains(&si) {
                    continue;
                }
                if mesh.segments[si as usize].v1 == curNode {
                    visited.insert(si);
                    chain.push(mesh.segments[si as usize].v0);
                    curNode = mesh.segments[si as usize].v0;
                    found = true;
                    break;
                }
            }
        }
        if !found {
            break;
        }
    }
    chain
}

struct BdryPair {
    chain1: Vec<i32>,
    chain2: Vec<i32>,
    pbcType: i32,
    processed: bool,
}

#[doc(hidden)]
pub fn buildPbcTwinFromCDT(mesh: &mut Mesh) {
    let mut hasPbc = false;
    for s in &mesh.segments {
        if s.pbc_type >= 0 {
            hasPbc = true;
            break;
        }
    }
    if !hasPbc {
        return;
    }
    mesh.pbc_twin.clear();
    mesh.pbc_node_type.clear();

    let mut v2t = vec![vec![]; mesh.vertices.len()];
    for i in 0..mesh.triangles.len() as i32 {
        let t = &mesh.triangles[i as usize];
        if t.v[0] < 0 {
            continue;
        }
        for j in 0..3 {
            v2t[t.v[j] as usize].push(i);
        }
    }
    for si in 0..mesh.segments.len() {
        if mesh.segments[si].pbc_type < 0 {
            continue;
        }
        let (sv0, sv1) = (mesh.segments[si].v0, mesh.segments[si].v1);
        let mut bestTri = i32::MAX;
        let mut bestJ = -1;
        for &ti in &v2t[sv0 as usize] {
            let t = &mesh.triangles[ti as usize];
            if t.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                if (t.v[j] == sv0 && t.v[(j + 1) % 3] == sv1)
                    || (t.v[j] == sv1 && t.v[(j + 1) % 3] == sv0)
                {
                    if ti < bestTri {
                        bestTri = ti;
                        bestJ = j as i32;
                    }
                }
            }
        }
        if bestJ >= 0 {
            let t = &mesh.triangles[bestTri as usize];
            if t.v[bestJ as usize] == sv1 && t.v[(bestJ as usize + 1) % 3] == sv0 {
                mesh.segments[si].v0 = sv1;
                mesh.segments[si].v1 = sv0;
            }
        }
    }

    let mut pbcEdgeSeg: BTreeMap<(i32, i32), i32> = BTreeMap::new();
    for si in 0..mesh.segments.len() as i32 {
        let s = &mesh.segments[si as usize];
        if s.pbc_type >= 0 {
            pbcEdgeSeg.insert(edgeKey(s.v0, s.v1), si);
        }
    }
    let mut pbcBoundaries = BTreeSet::new();
    for s in &mesh.segments {
        if s.pbc_type >= 0 {
            pbcBoundaries.insert((s.marker, s.pbc_type));
        }
    }
    let mut bdryPairs: Vec<BdryPair> = vec![];
    let mut crossMarkers = BTreeSet::new();
    for d in &mesh.pbc_defs {
        if d.marker_a != d.marker_b {
            crossMarkers.insert(d.marker_a);
            crossMarkers.insert(d.marker_b);
        }
    }

    for &(marker, pbcType) in &pbcBoundaries {
        if crossMarkers.contains(&marker) {
            continue;
        }
        let mut sl1 = vec![];
        let mut sl2 = vec![];
        let mut untagged = 0;
        for si in 0..mesh.segments.len() as i32 {
            let sg = &mesh.segments[si as usize];
            if sg.marker != marker || sg.pbc_type != pbcType {
                continue;
            }
            if sg.pbc_side == 0 {
                sl1.push(si);
            } else if sg.pbc_side == 1 {
                sl2.push(si);
            } else {
                untagged += 1;
            }
        }
        if untagged > 0 {
            eprintln!(
                "Warning: PBC boundary (marker {}) has {} segment(s) without a declared side; pairing skipped.",
                marker, untagged
            );
            continue;
        }
        if sl1.is_empty() || sl2.is_empty() {
            eprintln!(
                "Warning: PBC boundary (marker {}) is missing one side; pairing skipped.",
                marker
            );
            continue;
        }
        let chain1 = buildDirectedChain(mesh, &sl1);
        let chain2 = buildDirectedChain(mesh, &sl2);
        if chain1.is_empty() || chain2.is_empty() || chain1.len() != chain2.len() {
            eprintln!(
                "Warning: PBC boundary (marker {}) sides have {} vs {} nodes; pairing skipped.",
                marker,
                chain1.len(),
                chain2.len()
            );
            continue;
        }
        bdryPairs.push(BdryPair {
            chain1,
            chain2,
            pbcType,
            processed: false,
        });
    }

    for d in &mesh.pbc_defs {
        if d.marker_a == d.marker_b {
            continue;
        }
        let mut segsA = vec![];
        let mut segsB = vec![];
        for si in 0..mesh.segments.len() as i32 {
            let s = &mesh.segments[si as usize];
            if s.pbc_type != d.type_ {
                continue;
            }
            if s.marker == d.marker_a {
                segsA.push(si);
            } else if s.marker == d.marker_b {
                segsB.push(si);
            }
        }
        if segsA.is_empty() || segsB.is_empty() {
            continue;
        }
        let chain1 = buildDirectedChain(mesh, &segsA);
        let chain2 = buildDirectedChain(mesh, &segsB);
        if chain1.is_empty() || chain2.is_empty() || chain1.len() != chain2.len() {
            continue;
        }
        bdryPairs.push(BdryPair {
            chain1,
            chain2,
            pbcType: d.type_,
            processed: false,
        });
    }

    let mut progress = true;
    while progress {
        progress = false;
        for bp in &mut bdryPairs {
            if bp.processed {
                continue;
            }
            let c1 = bp.chain1.clone();
            let mut c2 = bp.chain2.clone();
            let mut needReverse = true;
            let mut constraintFound = false;
            for ci in 0..c1.len() {
                if constraintFound {
                    break;
                }
                let Some(&twin) = mesh.pbc_twin.get(&c1[ci]) else {
                    continue;
                };
                for cj in 0..c2.len() {
                    if c2[cj] == twin {
                        needReverse = cj != ci;
                        constraintFound = true;
                        break;
                    }
                }
            }
            if !constraintFound {
                for ci in 0..c2.len() {
                    if constraintFound {
                        break;
                    }
                    let Some(&twin) = mesh.pbc_twin.get(&c2[ci]) else {
                        continue;
                    };
                    for cj in 0..c1.len() {
                        if c1[cj] == twin {
                            needReverse = cj != ci;
                            constraintFound = true;
                            break;
                        }
                    }
                }
            }
            if !constraintFound {
                needReverse = true;
            }
            if needReverse {
                c2.reverse();
            }
            for i in 0..c1.len() {
                let a = c1[i];
                let b = c2[i];
                mesh.pbc_twin.insert(a, b);
                mesh.pbc_twin.insert(b, a);
                mesh.pbc_node_type.insert(a, bp.pbcType);
                mesh.pbc_node_type.insert(b, bp.pbcType);
            }
            for i in 0..c1.len().saturating_sub(1) {
                let ia = pbcEdgeSeg.get(&edgeKey(c1[i], c1[i + 1]));
                let ib = pbcEdgeSeg.get(&edgeKey(c2[i], c2[i + 1]));
                let (Some(&sa), Some(&sb)) = (ia, ib) else {
                    eprintln!("Warning: PBC chain edge has no segment; partner not recorded");
                    continue;
                };
                if (mesh.segments[sa as usize].v0 == c1[i])
                    == (mesh.segments[sb as usize].v0 == c2[i])
                {
                    eprintln!(
                        "Warning: paired PBC segments run the same direction; the two sides will not stay synchronized"
                    );
                }
                mesh.segments[sa as usize].pbc_partner = sb;
                mesh.segments[sb as usize].pbc_partner = sa;
            }
            bp.processed = true;
            progress = true;
        }
    }
}

#[doc(hidden)]
pub fn extractEdges(mesh: &mut Mesh) {
    mesh.edges.clear();
    mesh.edge_boundary.clear();
    let nt = mesh.triangles.len();
    mesh.edges.reserve(nt * 3 / 2 + 8);
    mesh.edge_boundary.reserve(nt * 3 / 2 + 8);
    for i in 0..nt as i32 {
        let t = &mesh.triangles[i as usize];
        if t.v[0] < 0 {
            continue;
        }
        for j in 0..3 {
            let nb = t.neighbors[j];
            if nb < 0 || i < nb {
                mesh.edges.push((t.v[j], t.v[(j + 1) % 3]));
                mesh.edge_boundary.push(if nb < 0 { 1 } else { 0 });
            }
        }
    }
}
