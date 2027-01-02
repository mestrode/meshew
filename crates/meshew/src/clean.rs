// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Mechanical transliteration of the upstream 'cleanPSLG' (`clean_pslg`
//! here) and its local helpers.
// Stage 0 preserves the C++ index loops for source-level diffing.
#![allow(clippy::needless_range_loop)]

use std::collections::HashSet;

use crate::cpp_sort::cpp_sort_by;
use crate::geometry::CLOSE_ENOUGH;
use meshew_io::console::{ConsoleSink, LineEvent};
use meshew_io::mesh::{Marker, Mesh, Point, cpp_max, cpp_min};
use meshew_io::topology::edge_key;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CleanStats {
    pub merged_nodes: usize,
    pub split_segs: usize,
    pub removed_segs: usize,
}

#[derive(Clone)]
struct Grid {
    gnx: i32,
    gny: i32,
    gx0: f64,
    gy0: f64,
    gcell: f64,
    cell_epoch: Vec<i32>,
    cell_epoch_ctr: i32,
}

impl Grid {
    fn new(pts: &[Point]) -> Self {
        let mut grid = Self {
            gnx: 1,
            gny: 1,
            gx0: 0.0,
            gy0: 0.0,
            gcell: 1.0,
            cell_epoch: Vec::new(),
            cell_epoch_ctr: 0,
        };
        grid.rebuild_dims(pts);
        grid
    }

    fn rebuild_dims(&mut self, pts: &[Point]) {
        let mut xmn = pts[0].x;
        let mut xmx = pts[0].x;
        let mut ymn = pts[0].y;
        let mut ymx = pts[0].y;
        for p in pts {
            xmn = cpp_min(xmn, p.x);
            xmx = cpp_max(xmx, p.x);
            ymn = cpp_min(ymn, p.y);
            ymx = cpp_max(ymx, p.y);
        }
        self.gx0 = xmn;
        self.gy0 = ymn;
        let side = 1024.min(1.max((pts.len() as f64).sqrt() as i32));
        self.gcell = cpp_max(
            cpp_max((xmx - xmn) / side as f64, (ymx - ymn) / side as f64),
            1e-30,
        );
        self.gnx = ((xmx - xmn) / self.gcell) as i32 + 1;
        self.gny = ((ymx - ymn) / self.gcell) as i32 + 1;
        self.cell_epoch = vec![0; (self.gnx * self.gny) as usize];
        self.cell_epoch_ctr = 0;
    }

    fn seg_cells_exact(&self, x0: f64, y0: f64, x1: f64, y1: f64, cells: &mut Vec<i32>) {
        cells.clear();
        let mut cx = (((x0 - self.gx0) / self.gcell) as i32).clamp(0, self.gnx - 1);
        let mut cy = (((y0 - self.gy0) / self.gcell) as i32).clamp(0, self.gny - 1);
        let ex = (((x1 - self.gx0) / self.gcell) as i32).clamp(0, self.gnx - 1);
        let ey = (((y1 - self.gy0) / self.gcell) as i32).clamp(0, self.gny - 1);
        cells.push(cx * self.gny + cy);
        let dx = x1 - x0;
        let dy = y1 - y0;
        let sx = i32::from(dx > 0.0) - i32::from(dx < 0.0);
        let sy = i32::from(dy > 0.0) - i32::from(dy < 0.0);
        let mut t_max_x = if sx != 0 {
            (((cx + if sx > 0 { 1 } else { 0 }) as f64 * self.gcell + self.gx0) - x0) / dx
        } else {
            1e30
        };
        let mut t_max_y = if sy != 0 {
            (((cy + if sy > 0 { 1 } else { 0 }) as f64 * self.gcell + self.gy0) - y0) / dy
        } else {
            1e30
        };
        let t_dx = if sx != 0 { self.gcell / dx.abs() } else { 1e30 };
        let t_dy = if sy != 0 { self.gcell / dy.abs() } else { 1e30 };
        let mut guard = 2 * (self.gnx + self.gny) + 8;
        while (cx != ex || cy != ey) && guard > 0 {
            guard -= 1;
            if (t_max_x - t_max_y).abs() < 1e-12 {
                if cx + sx >= 0 && cx + sx < self.gnx {
                    cells.push((cx + sx) * self.gny + cy);
                }
                if cy + sy >= 0 && cy + sy < self.gny {
                    cells.push(cx * self.gny + (cy + sy));
                }
                cx += sx;
                cy += sy;
                t_max_x += t_dx;
                t_max_y += t_dy;
            } else if t_max_x < t_max_y {
                cx += sx;
                t_max_x += t_dx;
            } else {
                cy += sy;
                t_max_y += t_dy;
            }
            if cx < 0 || cx >= self.gnx || cy < 0 || cy >= self.gny {
                break;
            }
            cells.push(cx * self.gny + cy);
        }
    }

    fn seg_cells(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, cells: &mut Vec<i32>) {
        cells.clear();
        self.cell_epoch_ctr += 1;
        let ep = self.cell_epoch_ctr;
        let len = ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt();
        let ns = 1.max((len / self.gcell) as i32 + 1);
        for s in 0..=ns {
            let tt = s as f64 / ns as f64;
            let x = x0 + (x1 - x0) * tt;
            let y = y0 + (y1 - y0) * tt;
            let cx = (((x - self.gx0) / self.gcell) as i32).clamp(0, self.gnx - 1);
            let cy = (((y - self.gy0) / self.gcell) as i32).clamp(0, self.gny - 1);
            for ddx in -1..=1 {
                for ddy in -1..=1 {
                    let nx = cx + ddx;
                    let ny = cy + ddy;
                    if nx < 0 || nx >= self.gnx || ny < 0 || ny >= self.gny {
                        continue;
                    }
                    let cidx = nx * self.gny + ny;
                    let idx = cidx as usize;
                    if self.cell_epoch[idx] != ep {
                        self.cell_epoch[idx] = ep;
                        cells.push(cidx);
                    }
                }
            }
        }
    }
}

pub fn clean_pslg(
    mesh: &mut Mesh,
    tol: &mut f64,
    quiet: bool,
    sink: &mut dyn ConsoleSink,
) -> CleanStats {
    let nv = mesh.vertices.len();
    let mut stats = CleanStats::default();

    if *tol < 0.0 {
        if mesh.vertices.is_empty() {
            return stats;
        }
        let pts = &mesh.vertices;
        let mut min_x = pts[0].x;
        let mut max_x = pts[0].x;
        let mut min_y = pts[0].y;
        let mut max_y = pts[0].y;
        for p in pts {
            min_x = cpp_min(min_x, p.x);
            max_x = cpp_max(max_x, p.x);
            min_y = cpp_min(min_y, p.y);
            max_y = cpp_max(max_y, p.y);
        }
        let bb_diag =
            ((max_x - min_x) * (max_x - min_x) + (max_y - min_y) * (max_y - min_y)).sqrt();
        *tol = bb_diag * if *tol <= -2.0 { 1e-12 } else { CLOSE_ENOUGH };
    }
    let tol2 = *tol * *tol;

    let mut remap: Vec<usize> = (0..nv).collect();
    {
        let mut xorder: Vec<usize> = (0..nv).collect();
        let pts = &mesh.vertices;
        cpp_sort_by(&mut xorder, |a, b| pts[*a].x < pts[*b].x);
        for ii in 0..nv {
            let i = xorder[ii];
            if remap[i] != i {
                continue;
            }
            for jj in ii + 1..nv {
                let j = xorder[jj];
                if mesh.vertices[j].x - mesh.vertices[i].x > *tol {
                    break;
                }
                if remap[j] != j {
                    continue;
                }
                let dx = mesh.vertices[j].x - mesh.vertices[i].x;
                let dy = mesh.vertices[j].y - mesh.vertices[i].y;
                if dx * dx + dy * dy < tol2 {
                    remap[j] = i;
                    stats.merged_nodes += 1;
                }
            }
        }
    }
    for s in &mut mesh.segments {
        s.v0 = remap[s.v0 as usize] as i32;
        s.v1 = remap[s.v1 as usize] as i32;
    }

    let old_len = mesh.segments.len();
    mesh.segments.retain(|s| s.v0 != s.v1);
    stats.removed_segs += old_len - mesh.segments.len();

    {
        let mut seen = HashSet::new();
        let mut good = Vec::new();
        for s in &mesh.segments {
            let k = edge_key(s.v0, s.v1);
            if seen.insert(k) {
                good.push(s.clone());
            } else {
                stats.removed_segs += 1;
            }
        }
        mesh.segments = good;
    }

    let mut grid = Grid::new(&mesh.vertices);

    {
        let mut pgrid = vec![Vec::<usize>::new(); (grid.gnx * grid.gny) as usize];
        for i in 0..mesh.vertices.len() {
            if i < nv && remap[i] != i {
                continue;
            }
            let cx = (((mesh.vertices[i].x - grid.gx0) / grid.gcell) as i32).clamp(0, grid.gnx - 1);
            let cy = (((mesh.vertices[i].y - grid.gy0) / grid.gcell) as i32).clamp(0, grid.gny - 1);
            pgrid[(cx * grid.gny + cy) as usize].push(i);
        }
        let mut cells = Vec::new();
        let mut changed = true;
        while changed {
            changed = false;
            for si in 0..mesh.segments.len() {
                let v0 = mesh.segments[si].v0 as usize;
                let v1 = mesh.segments[si].v1 as usize;
                let ax = mesh.vertices[v0].x;
                let ay = mesh.vertices[v0].y;
                let bx = mesh.vertices[v1].x;
                let by = mesh.vertices[v1].y;
                let dx = bx - ax;
                let dy = by - ay;
                let len2 = dx * dx + dy * dy;
                if len2 < tol2 {
                    continue;
                }
                let sx0 = cpp_min(ax, bx) - *tol;
                let sx1 = cpp_max(ax, bx) + *tol;
                let sy0 = cpp_min(ay, by) - *tol;
                let sy1 = cpp_max(ay, by) + *tol;
                grid.seg_cells(ax, ay, bx, by, &mut cells);
                let mut best_i: Option<usize> = None;
                for c in &cells {
                    for &i in &pgrid[*c as usize] {
                        if i == v0 || i == v1 {
                            continue;
                        }
                        if best_i.is_some_and(|best| i >= best) {
                            continue;
                        }
                        if i < nv && remap[i] != i {
                            continue;
                        }
                        if mesh.vertices[i].x < sx0
                            || mesh.vertices[i].x > sx1
                            || mesh.vertices[i].y < sy0
                            || mesh.vertices[i].y > sy1
                        {
                            continue;
                        }
                        let px = mesh.vertices[i].x - ax;
                        let py = mesh.vertices[i].y - ay;
                        let t = (dx * px + dy * py) / len2;
                        if t <= *tol / len2.sqrt() || t >= 1.0 - *tol / len2.sqrt() {
                            continue;
                        }
                        let cross = dx * py - dy * px;
                        if cross * cross > tol2 * len2 {
                            continue;
                        }
                        best_i = Some(i);
                    }
                }
                if let Some(best_i) = best_i {
                    let mut s2 = mesh.segments[si].clone();
                    mesh.segments[si].v1 = best_i as i32;
                    s2.v0 = best_i as i32;
                    mesh.segments.push(s2);
                    stats.split_segs += 1;
                    changed = true;
                }
            }
        }
    }

    {
        let mut cells = Vec::new();
        let mut changed = true;
        while changed {
            changed = false;
            grid.rebuild_dims(&mesh.vertices);
            let mut sgrid = vec![Vec::<usize>::new(); (grid.gnx * grid.gny) as usize];
            for s in 0..mesh.segments.len() {
                grid.seg_cells_exact(
                    mesh.vertices[mesh.segments[s].v0 as usize].x,
                    mesh.vertices[mesh.segments[s].v0 as usize].y,
                    mesh.vertices[mesh.segments[s].v1 as usize].x,
                    mesh.vertices[mesh.segments[s].v1 as usize].y,
                    &mut cells,
                );
                for c in &cells {
                    sgrid[*c as usize].push(s);
                }
            }
            let mut best_i: Option<usize> = None;
            let mut best_j: Option<usize> = None;
            let mut ix_best = 0.0;
            let mut iy_best = 0.0;
            for c in 0..(grid.gnx * grid.gny) as usize {
                let cell = &sgrid[c];
                for a in 0..cell.len().saturating_sub(1) {
                    let i = cell[a];
                    if best_i.is_some_and(|best| i > best) {
                        break;
                    }
                    let ax = mesh.vertices[mesh.segments[i].v0 as usize].x;
                    let ay = mesh.vertices[mesh.segments[i].v0 as usize].y;
                    let bx = mesh.vertices[mesh.segments[i].v1 as usize].x;
                    let by = mesh.vertices[mesh.segments[i].v1 as usize].y;
                    let ax0 = cpp_min(ax, bx);
                    let ax1 = cpp_max(ax, bx);
                    let ay0 = cpp_min(ay, by);
                    let ay1 = cpp_max(ay, by);
                    let d1x = bx - ax;
                    let d1y = by - ay;
                    for b in a + 1..cell.len() {
                        let j = cell[b];
                        if best_i.is_some_and(|best| i == best)
                            && best_j.is_some_and(|best| j >= best)
                        {
                            break;
                        }
                        if mesh.segments[i].v0 == mesh.segments[j].v0
                            || mesh.segments[i].v0 == mesh.segments[j].v1
                            || mesh.segments[i].v1 == mesh.segments[j].v0
                            || mesh.segments[i].v1 == mesh.segments[j].v1
                        {
                            continue;
                        }
                        let bx0 = cpp_min(
                            mesh.vertices[mesh.segments[j].v0 as usize].x,
                            mesh.vertices[mesh.segments[j].v1 as usize].x,
                        );
                        let bx1 = cpp_max(
                            mesh.vertices[mesh.segments[j].v0 as usize].x,
                            mesh.vertices[mesh.segments[j].v1 as usize].x,
                        );
                        if ax1 < bx0 || ax0 > bx1 {
                            continue;
                        }
                        let by0 = cpp_min(
                            mesh.vertices[mesh.segments[j].v0 as usize].y,
                            mesh.vertices[mesh.segments[j].v1 as usize].y,
                        );
                        let by1 = cpp_max(
                            mesh.vertices[mesh.segments[j].v0 as usize].y,
                            mesh.vertices[mesh.segments[j].v1 as usize].y,
                        );
                        if ay1 < by0 || ay0 > by1 {
                            continue;
                        }
                        let cx = mesh.vertices[mesh.segments[j].v0 as usize].x;
                        let cy = mesh.vertices[mesh.segments[j].v0 as usize].y;
                        let dx2 = mesh.vertices[mesh.segments[j].v1 as usize].x;
                        let dy2 = mesh.vertices[mesh.segments[j].v1 as usize].y;
                        let d2x = dx2 - cx;
                        let d2y = dy2 - cy;
                        let denom = d1x * d2y - d1y * d2x;
                        let dmag = (d1x * d2y).abs() + (d1y * d2x).abs();
                        if dmag == 0.0 || denom.abs() < 1e-12 * dmag {
                            continue;
                        }
                        let t = ((cx - ax) * d2y - (cy - ay) * d2x) / denom;
                        let u = ((cx - ax) * d1y - (cy - ay) * d1x) / denom;
                        if t <= 0.0 || t >= 1.0 || u <= 0.0 || u >= 1.0 {
                            continue;
                        }
                        best_i = Some(i);
                        best_j = Some(j);
                        ix_best = ax + t * d1x;
                        iy_best = ay + t * d1y;
                    }
                }
            }
            if let (Some(i), Some(j)) = (best_i, best_j) {
                let ix = ix_best;
                let iy = iy_best;
                let mut near_node: Option<usize> = None;
                for k in 0..mesh.vertices.len() {
                    let ex = mesh.vertices[k].x - ix;
                    let ey = mesh.vertices[k].y - iy;
                    if ex * ex + ey * ey < tol2 {
                        near_node = Some(k);
                        break;
                    }
                }
                let near_node = near_node.unwrap_or_else(|| {
                    let index = mesh.vertices.len();
                    mesh.vertices.push(Point {
                        x: ix,
                        y: iy,
                        id: index as i32,
                        marker: Marker::ZERO,
                        attribs: vec![],
                        lfs: -1.0,
                    });
                    index
                });
                let mut si2 = mesh.segments[i].clone();
                si2.v0 = near_node as i32;
                mesh.segments[i].v1 = near_node as i32;
                mesh.segments.push(si2);
                let mut sj2 = mesh.segments[j].clone();
                sj2.v0 = near_node as i32;
                mesh.segments[j].v1 = near_node as i32;
                mesh.segments.push(sj2);
                stats.split_segs += 2;
                changed = true;
            }
        }
    }

    if stats.merged_nodes > 0 {
        let mut new_idx = vec![-1_i32; mesh.vertices.len()];
        let mut new_pts = Vec::new();
        for i in 0..mesh.vertices.len() {
            let target = if i < nv { remap[i] } else { i };
            if target != i {
                continue;
            }
            new_idx[i] = new_pts.len() as i32;
            mesh.vertices[i].id = new_pts.len() as i32;
            new_pts.push(mesh.vertices[i].clone());
        }
        for i in 0..nv {
            if remap[i] != i {
                new_idx[i] = new_idx[remap[i]];
            }
        }
        for i in nv..mesh.vertices.len() {
            if new_idx[i] < 0 {
                new_idx[i] = new_pts.len() as i32;
                mesh.vertices[i].id = new_pts.len() as i32;
                new_pts.push(mesh.vertices[i].clone());
            }
        }
        for s in &mut mesh.segments {
            s.v0 = new_idx[s.v0 as usize];
            s.v1 = new_idx[s.v1 as usize];
        }
        for age in &mut mesh.age_defs {
            for ring in [&mut age.inner_nodes, &mut age.outer_nodes] {
                for nd in ring.iter_mut() {
                    *nd = new_idx[*nd as usize];
                }
                ring.dedup();
            }
            age.n = age.inner_nodes.len() as i32;
            if age.outer_nodes.len() != age.inner_nodes.len() {
                sink.emit(LineEvent::AgeNodeCountMismatch {
                    name: &age.name,
                    inner: age.inner_nodes.len(),
                    outer: age.outer_nodes.len(),
                });
            }
        }
        mesh.vertices = new_pts;
    }

    if !quiet && (stats.merged_nodes > 0 || stats.split_segs > 0 || stats.removed_segs > 0) {
        sink.emit(LineEvent::PslgCleanup {
            merged: stats.merged_nodes,
            split: stats.split_segs,
            removed: stats.removed_segs,
        });
    }
    stats
}
