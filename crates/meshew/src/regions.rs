// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Hole removal and region assignment transliterated from `tangle.cpp`.
use std::collections::{HashSet, VecDeque};

use crate::geometry::{PipelineState, locate_triangle};
use meshew_io::geometry::edge_key;
use meshew_io::mesh::{Mesh, Options, Triangle};

#[doc(hidden)]
pub fn remove_holes(mesh: &mut Mesh, opts: &Options, state: &PipelineState) {
    if opts.no_holes {
        return;
    }
    mesh.rebuild_adjacency();

    let mut seg_edges = HashSet::new();
    for s in &mesh.segments {
        seg_edges.insert(edge_key(s.v0, s.v1));
    }
    let mut remove = vec![false; mesh.triangles.len()];

    {
        let mut q: VecDeque<i32> = VecDeque::new();
        for i in 0..mesh.triangles.len() as i32 {
            if remove[i as usize] {
                continue;
            }
            let t = &mesh.triangles[i as usize];
            for j in 0..3 {
                if t.neighbors[j] >= 0 {
                    continue;
                }
                let key = edge_key(t.v[j], t.v[(j + 1) % 3]);
                if seg_edges.contains(&key) {
                    continue;
                }
                if !remove[i as usize] {
                    remove[i as usize] = true;
                    q.push_back(i);
                }
                break;
            }
        }
        while let Some(ti) = q.pop_front() {
            let t = &mesh.triangles[ti as usize];
            for j in 0..3 {
                let nb = t.neighbors[j];
                if nb < 0 || remove[nb as usize] {
                    continue;
                }
                let key = edge_key(t.v[j], t.v[(j + 1) % 3]);
                if seg_edges.contains(&key) {
                    continue;
                }
                remove[nb as usize] = true;
                q.push_back(nb);
            }
        }
    }

    for hole in &mesh.holes {
        let seed_tri = locate_triangle(mesh, hole.x, hole.y, 0, state);
        if seed_tri < 0 {
            continue;
        }
        let mut q: VecDeque<i32> = VecDeque::new();
        q.push_back(seed_tri);
        remove[seed_tri as usize] = true;
        while let Some(ti) = q.pop_front() {
            let t = &mesh.triangles[ti as usize];
            for j in 0..3 {
                let nb = t.neighbors[j];
                if nb < 0 || remove[nb as usize] {
                    continue;
                }
                let key = edge_key(t.v[j], t.v[(j + 1) % 3]);
                if seg_edges.contains(&key) {
                    continue;
                }
                remove[nb as usize] = true;
                q.push_back(nb);
            }
        }
    }

    let mut kept: Vec<Triangle> = vec![];
    let mut remap = vec![-1; mesh.triangles.len()];
    for i in 0..mesh.triangles.len() {
        if !remove[i] {
            remap[i] = kept.len() as i32;
            kept.push(mesh.triangles[i].clone());
        }
    }
    for t in &mut kept {
        for j in 0..3 {
            t.neighbors[j] = if t.neighbors[j] >= 0 {
                remap[t.neighbors[j] as usize]
            } else {
                -1
            };
        }
    }
    mesh.triangles = kept;
}

#[doc(hidden)]
pub fn assign_regions(mesh: &mut Mesh, _opts: &Options, state: &PipelineState) {
    if mesh.regions.is_empty() {
        return;
    }
    mesh.rebuild_adjacency();

    let mut seg_edges = HashSet::new();
    for s in &mesh.segments {
        seg_edges.insert(edge_key(s.v0, s.v1));
    }
    for t in &mut mesh.triangles {
        t.region_attrib = 0.0;
        t.region_max_area = -1.0;
    }

    for reg in &mesh.regions {
        let seed_tri = locate_triangle(mesh, reg.x, reg.y, 0, state);
        if seed_tri < 0 {
            continue;
        }
        let mut q: VecDeque<i32> = VecDeque::new();
        let mut visited = vec![false; mesh.triangles.len()];
        q.push_back(seed_tri);
        visited[seed_tri as usize] = true;
        while let Some(ti) = q.pop_front() {
            let (neighbors, v) = {
                let t = &mut mesh.triangles[ti as usize];
                t.region_attrib = reg.attrib;
                t.region_max_area = reg.max_area;
                (t.neighbors, t.v)
            };
            for j in 0..3 {
                let nb = neighbors[j];
                if nb < 0 || visited[nb as usize] {
                    continue;
                }
                let key = edge_key(v[j], v[(j + 1) % 3]);
                if seg_edges.contains(&key) {
                    continue;
                }
                visited[nb as usize] = true;
                q.push_back(nb);
            }
        }
    }
}
