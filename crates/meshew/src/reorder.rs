// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Reverse Cuthill-McKee node reordering transliterated from 'tangle.cpp'
//! (the -R switch's pipeline tail stage; ADR 0021). Pure movement out of
//! pipeline.rs; the body is unchanged.

#![allow(unused_assignments)]
// Stage 0 preserves C++ control flow, index loops, and float comparisons.
#![allow(
    clippy::needless_range_loop,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::collapsible_if
)]

use crate::cpp_sort::cpp_sort_by;
use meshew_io::console::{ConsoleSink, LineEvent};
use meshew_io::mesh::{Mesh, Triangle};

#[doc(hidden)]
pub fn reorder_rcm(mesh: &mut Mesh, quiet: bool, sink: &mut dyn ConsoleSink) {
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
        sink.emit(LineEvent::RcmBandwidth {
            bandwidth: bw + 1,
            profile,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::console::NullSink;
    use meshew_io::mesh::{Point, Triangle};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    /// A two-triangle strip (0-1-2 and 1-3-2 sharing edge 1-2): the smallest
    /// mesh whose RCM renumbering exercises the neighbor sort, the reversed
    /// numbering, the vertex permutation and the element sort.
    fn strip_mesh() -> Mesh {
        Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(0.5, 1.0),
                point(1.5, 1.0),
            ],
            triangles: vec![
                Triangle {
                    v: [0, 1, 2],
                    ..Triangle::default()
                },
                Triangle {
                    v: [1, 3, 2],
                    ..Triangle::default()
                },
            ],
            ..Mesh::default()
        }
    }

    #[test]
    fn empty_mesh_is_returned_untouched() {
        let mut mesh = Mesh::default();
        reorder_rcm(&mut mesh, true, &mut NullSink);
        assert!(mesh.vertices.is_empty());
        assert!(mesh.triangles.is_empty());
    }

    #[test]
    fn reorder_is_a_permutation_that_sorts_elements_by_score() {
        let mut mesh = strip_mesh();
        let coords_before: Vec<(f64, f64)> = mesh.vertices.iter().map(|p| (p.x, p.y)).collect();
        let tri_coords_before: Vec<Vec<(f64, f64)>> = mesh
            .triangles
            .iter()
            .map(|t| {
                let mut c: Vec<(f64, f64)> =
                    t.v.iter()
                        .map(|&v| (mesh.vertices[v as usize].x, mesh.vertices[v as usize].y))
                        .collect();
                c.sort_by(|a, b| a.partial_cmp(b).unwrap());
                c
            })
            .collect();
        reorder_rcm(&mut mesh, true, &mut NullSink);
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.triangles.len(), 2);
        // the vertex multiset survives as a permutation
        let mut coords_after: Vec<(f64, f64)> = mesh.vertices.iter().map(|p| (p.x, p.y)).collect();
        coords_after.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut coords_expected = coords_before.clone();
        coords_expected.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(coords_after, coords_expected);
        // every triangle keeps its coordinate set
        for t in &mesh.triangles {
            let mut c: Vec<(f64, f64)> =
                t.v.iter()
                    .map(|&v| (mesh.vertices[v as usize].x, mesh.vertices[v as usize].y))
                    .collect();
            c.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert!(
                tri_coords_before.contains(&c),
                "triangle coordinate set not preserved: {c:?}"
            );
        }
        // the element sort: scores (v0+v1+v2) are non-decreasing
        let scores: Vec<i32> = mesh
            .triangles
            .iter()
            .map(|t| t.v[0] + t.v[1] + t.v[2])
            .collect();
        assert!(
            scores.windows(2).all(|w| w[0] <= w[1]),
            "scores not sorted: {scores:?}"
        );
    }

    #[test]
    fn strip_mesh_renumbering_is_pinned_exactly() {
        // Hand-checked against the algorithm: the RCM walk starts at the
        // minimum-degree vertex A (index 0, the strip's corner), the reversed
        // numbering sends it last, and the element sort puts the lower-score
        // triangle first (score 3 before 6).
        let mut mesh = strip_mesh();
        reorder_rcm(&mut mesh, true, &mut NullSink);
        let coords: Vec<(f64, f64)> = mesh.vertices.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(coords, vec![(1.5, 1.0), (0.5, 1.0), (1.0, 0.0), (0.0, 0.0)]);
        let tris: Vec<[i32; 3]> = mesh.triangles.iter().map(|t| t.v).collect();
        assert_eq!(tris, vec![[2, 0, 1], [3, 2, 1]]);
    }
}
