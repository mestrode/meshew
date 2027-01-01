// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Periodic-boundary pairing and edge extraction from 'tangle.cpp'.
// Stage 0 preserves the C++ nesting and index loops.
#![allow(clippy::collapsible_if, clippy::needless_range_loop)]

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::v2t::V2t;
use meshew_io::mesh::{Mesh, PBCNodePair, TangleError};
use meshew_io::topology::edge_key;

fn build_directed_chain(mesh: &Mesh, seg_indices: &[i32]) -> Vec<i32> {
    if seg_indices.is_empty() {
        return vec![];
    }
    let mut from_v0: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut degree: HashMap<i32, i32> = HashMap::new();
    for &si in seg_indices {
        let s = &mesh.segments[si as usize];
        from_v0.entry(s.v0).or_default().push(si);
        *degree.entry(s.v0).or_default() += 1;
        *degree.entry(s.v1).or_default() += 1;
    }
    let mut start_node = -1;
    for &si in seg_indices {
        let v0 = mesh.segments[si as usize].v0;
        if degree.get(&v0).copied().unwrap_or(0) == 1 {
            start_node = v0;
            break;
        }
    }
    if start_node < 0 {
        for &si in seg_indices {
            let v1 = mesh.segments[si as usize].v1;
            if degree.get(&v1).copied().unwrap_or(0) == 1 {
                start_node = v1;
                break;
            }
        }
    }
    if start_node < 0 {
        return vec![];
    }
    let mut chain = vec![start_node];
    let mut visited = HashSet::new();
    let mut cur_node = start_node;
    loop {
        let mut found = false;
        let outgoing = from_v0.entry(cur_node).or_default().clone();
        for si in outgoing {
            if visited.contains(&si) {
                continue;
            }
            visited.insert(si);
            chain.push(mesh.segments[si as usize].v1);
            cur_node = mesh.segments[si as usize].v1;
            found = true;
            break;
        }
        if !found {
            for &si in seg_indices {
                if visited.contains(&si) {
                    continue;
                }
                if mesh.segments[si as usize].v1 == cur_node {
                    visited.insert(si);
                    chain.push(mesh.segments[si as usize].v0);
                    cur_node = mesh.segments[si as usize].v0;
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
    pbc_type: i32,
    processed: bool,
}

#[doc(hidden)]
pub fn build_pbc_twin_from_cdt(mesh: &mut Mesh) {
    let mut has_pbc = false;
    for s in &mesh.segments {
        if s.pbc_type >= 0 {
            has_pbc = true;
            break;
        }
    }
    if !has_pbc {
        return;
    }
    mesh.pbc_twin.clear();
    mesh.pbc_node_type.clear();

    let v2t = V2t::build(mesh);
    for si in 0..mesh.segments.len() {
        if mesh.segments[si].pbc_type < 0 {
            continue;
        }
        let (sv0, sv1) = (mesh.segments[si].v0, mesh.segments[si].v1);
        let mut best_tri = i32::MAX;
        let mut best_j = -1;
        for &ti in v2t.tris_at(sv0 as usize) {
            let t = &mesh.triangles[ti as usize];
            if t.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                if (t.v[j] == sv0 && t.v[(j + 1) % 3] == sv1)
                    || (t.v[j] == sv1 && t.v[(j + 1) % 3] == sv0)
                {
                    if ti < best_tri {
                        best_tri = ti;
                        best_j = j as i32;
                    }
                }
            }
        }
        if best_j >= 0 {
            let t = &mesh.triangles[best_tri as usize];
            if t.v[best_j as usize] == sv1 && t.v[(best_j as usize + 1) % 3] == sv0 {
                mesh.segments[si].v0 = sv1;
                mesh.segments[si].v1 = sv0;
            }
        }
    }

    let mut pbc_edge_seg: HashMap<(i32, i32), i32> = HashMap::new();
    for si in 0..mesh.segments.len() as i32 {
        let s = &mesh.segments[si as usize];
        if s.pbc_type >= 0 {
            pbc_edge_seg.insert(edge_key(s.v0, s.v1), si);
        }
    }
    let mut pbc_boundaries = BTreeSet::new();
    for s in &mesh.segments {
        if s.pbc_type >= 0 {
            pbc_boundaries.insert((s.marker, s.pbc_type));
        }
    }
    let mut bdry_pairs: Vec<BdryPair> = vec![];
    let mut cross_markers = HashSet::new();
    for d in &mesh.pbc_defs {
        if d.marker_a != d.marker_b {
            cross_markers.insert(d.marker_a);
            cross_markers.insert(d.marker_b);
        }
    }

    for &(marker, pbc_type) in &pbc_boundaries {
        if cross_markers.contains(&marker) {
            continue;
        }
        let mut sl1 = vec![];
        let mut sl2 = vec![];
        let mut untagged = 0;
        for si in 0..mesh.segments.len() as i32 {
            let sg = &mesh.segments[si as usize];
            if sg.marker != marker || sg.pbc_type != pbc_type {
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
        let chain1 = build_directed_chain(mesh, &sl1);
        let chain2 = build_directed_chain(mesh, &sl2);
        if chain1.is_empty() || chain2.is_empty() || chain1.len() != chain2.len() {
            eprintln!(
                "Warning: PBC boundary (marker {}) sides have {} vs {} nodes; pairing skipped.",
                marker,
                chain1.len(),
                chain2.len()
            );
            continue;
        }
        bdry_pairs.push(BdryPair {
            chain1,
            chain2,
            pbc_type,
            processed: false,
        });
    }

    for d in &mesh.pbc_defs {
        if d.marker_a == d.marker_b {
            continue;
        }
        let mut segs_a = vec![];
        let mut segs_b = vec![];
        for si in 0..mesh.segments.len() as i32 {
            let s = &mesh.segments[si as usize];
            if s.pbc_type != d.type_ {
                continue;
            }
            if s.marker == d.marker_a {
                segs_a.push(si);
            } else if s.marker == d.marker_b {
                segs_b.push(si);
            }
        }
        if segs_a.is_empty() || segs_b.is_empty() {
            continue;
        }
        let chain1 = build_directed_chain(mesh, &segs_a);
        let chain2 = build_directed_chain(mesh, &segs_b);
        if chain1.is_empty() || chain2.is_empty() || chain1.len() != chain2.len() {
            continue;
        }
        bdry_pairs.push(BdryPair {
            chain1,
            chain2,
            pbc_type: d.type_,
            processed: false,
        });
    }

    let mut progress = true;
    while progress {
        progress = false;
        for bp in &mut bdry_pairs {
            if bp.processed {
                continue;
            }
            let c1 = bp.chain1.clone();
            let mut c2 = bp.chain2.clone();
            let mut need_reverse = true;
            let mut constraint_found = false;
            for ci in 0..c1.len() {
                if constraint_found {
                    break;
                }
                let Some(&twin) = mesh.pbc_twin.get(&c1[ci]) else {
                    continue;
                };
                for cj in 0..c2.len() {
                    if c2[cj] == twin {
                        need_reverse = cj != ci;
                        constraint_found = true;
                        break;
                    }
                }
            }
            if !constraint_found {
                for ci in 0..c2.len() {
                    if constraint_found {
                        break;
                    }
                    let Some(&twin) = mesh.pbc_twin.get(&c2[ci]) else {
                        continue;
                    };
                    for cj in 0..c1.len() {
                        if c1[cj] == twin {
                            need_reverse = cj != ci;
                            constraint_found = true;
                            break;
                        }
                    }
                }
            }
            if !constraint_found {
                need_reverse = true;
            }
            if need_reverse {
                c2.reverse();
            }
            for i in 0..c1.len() {
                let a = c1[i];
                let b = c2[i];
                mesh.pbc_twin.insert(a, b);
                mesh.pbc_twin.insert(b, a);
                mesh.pbc_node_type.insert(a, bp.pbc_type);
                mesh.pbc_node_type.insert(b, bp.pbc_type);
            }
            for i in 0..c1.len().saturating_sub(1) {
                let ia = pbc_edge_seg.get(&edge_key(c1[i], c1[i + 1]));
                let ib = pbc_edge_seg.get(&edge_key(c2[i], c2[i + 1]));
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
pub fn extract_edges(mesh: &mut Mesh) {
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

pub(crate) fn build_output_pairs(mesh: &mut Mesh) {
    let mut seen = HashSet::new();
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

pub(crate) fn verify_pbc_pairs(mesh: &Mesh) -> Result<(), TangleError> {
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::mesh::{Segment, TangleStatus};

    #[test]
    fn mismatched_pbc_partners_refuse_with_the_byte_stable_text() {
        // two periodic segments whose partner indices do not point back
        // at each other: both count as bad
        let mesh = Mesh {
            segments: vec![
                Segment {
                    v0: 0,
                    v1: 1,
                    pbc_type: 0,
                    pbc_partner: 1,
                    ..Segment::default()
                },
                Segment {
                    v0: 2,
                    v1: 3,
                    pbc_type: 0,
                    pbc_partner: -1,
                    ..Segment::default()
                },
            ],
            ..Mesh::default()
        };
        let error = verify_pbc_pairs(&mesh).unwrap_err();
        assert_eq!(
            error.message(),
            "Error: 2 (anti)periodic boundary segment(s) have no matching partner after refinement: the two sides of a periodic boundary were not meshed identically, so the boundary cannot be paired."
        );
        assert_eq!(error.status(), TangleStatus::TangleErrMesh);
    }

    #[test]
    fn mutually_paired_segments_with_twins_pass() {
        let mut mesh = Mesh {
            segments: vec![
                Segment {
                    v0: 0,
                    v1: 1,
                    pbc_type: 0,
                    pbc_partner: 1,
                    ..Segment::default()
                },
                Segment {
                    v0: 2,
                    v1: 3,
                    pbc_type: 0,
                    pbc_partner: 0,
                    ..Segment::default()
                },
            ],
            ..Mesh::default()
        };
        mesh.pbc_twin.insert(0, 2);
        mesh.pbc_twin.insert(1, 3);
        mesh.pbc_twin.insert(2, 0);
        mesh.pbc_twin.insert(3, 1);
        assert!(verify_pbc_pairs(&mesh).is_ok());
    }
}
