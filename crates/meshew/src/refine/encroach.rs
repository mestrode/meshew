// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use std::collections::{BTreeMap, HashMap, HashSet};

use super::Refiner;
use crate::insertion::insert_point_lawson;
use crate::predicates::orient2d_xy;
use meshew_io::mesh::{Point, Segment, cpp_max, cpp_min};
use meshew_io::topology::edge_key;

const DENSE_CELL_CAP: i64 = 2_000_000;
const QMAX: f64 = 2_147_483_000.0;

/// The packed segment-grid cell key: the cell's x index in the high half and
/// y index in the low half of one u64 (rung R3, ADR 0008). Mirrors the
/// vendor's unsigned long long cell key (vendor/tangle/tangle.cpp); the
/// accessors use the same logical shifts, so the halves round-trip exactly.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct SegCellKey(u64);

impl SegCellKey {
    fn from_parts(ix: i64, iy: i64) -> Self {
        Self(((ix as u64) << 32) | (iy as u64))
    }

    fn ix(self) -> i64 {
        (self.0 >> 32) as i64
    }

    fn iy(self) -> i64 {
        (self.0 & 0xFFFF_FFFF) as i64
    }
}

#[derive(Clone, Default)]
pub(super) struct SegLevel {
    sft: i32,
    quarter: i64,
    count: i32,
    dense: bool,
    nx: i64,
    ny: i64,
    head: Vec<i32>,
    hhead: HashMap<SegCellKey, i32>,
}

impl SegLevel {
    pub(super) fn new() -> Self {
        Self {
            sft: 0,
            quarter: 0,
            count: 0,
            dense: false,
            nx: 1,
            ny: 1,
            head: vec![],
            hhead: HashMap::new(),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct SegBounds {
    cx: f64,
    cy: f64,
    r2: f64,
}

impl<'a> Refiner<'a> {
    fn quant(&self, v: f64, v0: f64) -> i64 {
        let t = (v - v0) * self.encroach.qscale;
        if !(t > 0.0) {
            return 0;
        }
        if t > QMAX {
            return QMAX as i64;
        }
        t as i64
    }

    fn rebuild_levels(&mut self) {
        self.encroach.active_levels.clear();
        for k in 0..self.encroach.levels.len() {
            if self.encroach.levels[k].count > 0 {
                self.encroach.active_levels.push(k as i32);
            }
        }
    }

    fn grid_add_seg(&mut self, si: i32) {
        let si = si as usize;
        if self.encroach.seg_lev.len() <= si {
            self.encroach.seg_lev.resize(si + 1, -1);
            self.encroach.seg_next.resize(si + 1, -1);
            self.encroach.seg_prev.resize(si + 1, -1);
            self.encroach.seg_cell.resize(si + 1, SegCellKey::default());
        }
        let s = self.mesh.segments[si].clone();
        self.encroach.seg_lev[si] = -1;
        if s.no_split {
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        let d = ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)).sqrt();
        if !(d > 0.0) {
            return;
        }
        let need = 2.0 * d * self.encroach.qscale + 9.0;
        let mut sft = 4;
        while sft < 39 && ((1i64 << sft) as f64) < need {
            sft += 2;
        }
        let mx = self.quant((sa.x + sb.x) * 0.5, self.encroach.ibx0);
        let my = self.quant((sa.y + sb.y) * 0.5, self.encroach.iby0);
        let ix = mx >> sft;
        let iy = my >> sft;
        {
            let l = &mut self.encroach.levels[sft as usize];
            if l.sft == 0 {
                l.sft = sft;
                l.quarter = (1i64 << sft) / 4;
                l.nx = (self.encroach.q_xmax >> sft) + 1;
                l.ny = (self.encroach.q_ymax >> sft) + 1;
                l.dense = l.nx * l.ny <= DENSE_CELL_CAP;
                if l.dense {
                    l.head = vec![-1; (l.nx * l.ny) as usize];
                }
            }
        }
        let old_head = {
            let l = &mut self.encroach.levels[sft as usize];
            let h = head_ref(l, ix, iy);
            let old = *h;
            *h = si as i32;
            old
        };
        self.encroach.seg_next[si] = old_head;
        self.encroach.seg_prev[si] = -1;
        if old_head >= 0 {
            self.encroach.seg_prev[old_head as usize] = si as i32;
        }
        self.encroach.seg_lev[si] = sft;
        self.encroach.seg_cell[si] = SegCellKey::from_parts(ix, iy);
        let l = &mut self.encroach.levels[sft as usize];
        l.count += 1;
        let rebuild = l.count == 1;
        if rebuild {
            self.rebuild_levels();
        }
    }

    fn grid_remove_seg(&mut self, si: i32) {
        let si = si as usize;
        if si >= self.encroach.seg_lev.len() {
            return;
        }
        let sft = self.encroach.seg_lev[si];
        if sft < 0 {
            return;
        }
        let nx_ = self.encroach.seg_next[si];
        let pv = self.encroach.seg_prev[si];
        if pv >= 0 {
            self.encroach.seg_next[pv as usize] = nx_;
        } else {
            let cell = self.encroach.seg_cell[si];
            let ix = cell.ix();
            let iy = cell.iy();
            let l = &mut self.encroach.levels[sft as usize];
            *head_ref(l, ix, iy) = nx_;
        }
        if nx_ >= 0 {
            self.encroach.seg_prev[nx_ as usize] = pv;
        }
        self.encroach.seg_next[si] = -1;
        self.encroach.seg_prev[si] = -1;
        self.encroach.seg_lev[si] = -1;
        let l = &mut self.encroach.levels[sft as usize];
        l.count -= 1;
        let rebuild = l.count == 0;
        if rebuild {
            self.rebuild_levels();
        }
    }

    pub(super) fn note_tris(&mut self, tl: &[i32]) {
        if self.encroach.tri_hint.len() < self.mesh.vertices.len() {
            self.encroach.tri_hint.resize(self.mesh.vertices.len(), -1);
        }
        for &ti in tl {
            if ti < 0 || ti >= self.mesh.triangles.len() as i32 {
                continue;
            }
            let tr = &self.mesh.triangles[ti as usize];
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                self.encroach.tri_hint[tr.v[j] as usize] = ti;
            }
        }
    }

    fn hint_near(&self, si: i32) -> i32 {
        for v in [
            self.mesh.segments[si as usize].v0,
            self.mesh.segments[si as usize].v1,
        ] {
            if v < 0 || v >= self.encroach.tri_hint.len() as i32 {
                continue;
            }
            let ti = self.encroach.tri_hint[v as usize];
            if ti >= 0
                && ti < self.mesh.triangles.len() as i32
                && self.mesh.triangles[ti as usize].v[0] >= 0
            {
                return ti;
            }
        }
        -1
    }

    fn update_seg_bounds(&mut self, si: i32) {
        let si = si as usize;
        if self.encroach.seg_bounds.len() <= si {
            self.encroach
                .seg_bounds
                .resize(si + 1, SegBounds::default());
        }
        let s = self.mesh.segments[si].clone();
        if s.no_split {
            self.encroach.seg_bounds[si].r2 = -1.0;
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        self.encroach.seg_bounds[si].cx = (sa.x + sb.x) * 0.5;
        self.encroach.seg_bounds[si].cy = (sa.y + sb.y) * 0.5;
        self.encroach.seg_bounds[si].r2 =
            ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)) * 0.25;
    }

    fn split_fraction(&self, si: i32) -> f64 {
        if self.quality.min_ang <= 0.0 {
            return 0.5;
        }
        let seg = &self.mesh.segments[si as usize];
        let sa = &self.mesh.vertices[seg.v0 as usize];
        let sb = &self.mesh.vertices[seg.v1 as usize];
        let sx = sb.x - sa.x;
        let sy = sb.y - sa.y;
        let l2seg = sx * sx + sy * sy;
        if l2seg <= 0.0 {
            return 0.5;
        }
        let mut t = 0.5;
        let mut best_d = 1e9;
        for side in 0..2 {
            let e = if side != 0 { seg.v1 } else { seg.v0 };
            let far = if side != 0 { seg.v0 } else { seg.v1 };
            if e >= self.encroach.seg_adj.len() as i32 {
                continue;
            }
            let pe = self.mesh.vertices[e as usize].clone();
            let pf = self.mesh.vertices[far as usize].clone();
            let dx = pf.x - pe.x;
            let dy = pf.y - pe.y;
            for &n in &self.encroach.seg_adj[e as usize] {
                if n == far {
                    continue;
                }
                let pn = &self.mesh.vertices[n as usize];
                let ox = pn.x - pe.x;
                let oy = pn.y - pe.y;
                let r2 = ox * ox + oy * oy;
                if r2 <= 0.0 {
                    continue;
                }
                let dot = dx * ox + dy * oy;
                let co = dot / (l2seg * r2).sqrt();
                if co > self.quality.cos_min_ang {
                    continue;
                }
                if co < 1.0 - 2.0 * self.quality.cos_min_ang * self.quality.cos_min_ang {
                    continue;
                }
                {
                    let mut rho = 0.5 * (l2seg / r2).sqrt();
                    while rho < 0.70710678118654752 {
                        rho *= 2.0;
                    }
                    while rho >= 1.4142135623730951 {
                        rho *= 0.5;
                    }
                    let c2 = 1.0 + rho * rho - 2.0 * rho * co;
                    if c2 > 0.0 {
                        let c = c2.sqrt();
                        let cos_a = (1.0 + c2 - rho * rho) / (2.0 * c);
                        let cos_b = (rho * rho + c2 - 1.0) / (2.0 * rho * c);
                        if co <= self.quality.cos_min_ang
                            && cos_a <= self.quality.cos_min_ang
                            && cos_b <= self.quality.cos_min_ang
                        {
                            continue;
                        }
                    }
                }
                let f = (r2 / l2seg).sqrt();
                for cand in [0.5 * f, f, 2.0 * f] {
                    if cand < 1.0 / 3.0 || cand > 2.0 / 3.0 {
                        continue;
                    }
                    let d = (cand - 0.5).abs();
                    if d < best_d {
                        best_d = d;
                        t = if side != 0 { 1.0 - cand } else { cand };
                    }
                }
            }
        }
        t
    }

    fn split_segment_core(
        &mut self,
        si: i32,
        out_affected: &mut Vec<i32>,
        hint_tri: i32,
        t_frac: f64,
    ) -> i32 {
        let seg = self.mesh.segments[si as usize].clone();
        let sa = self.mesh.vertices[seg.v0 as usize].clone();
        let sb = self.mesh.vertices[seg.v1 as usize].clone();
        let t = if t_frac > 0.0 && t_frac < 1.0 {
            t_frac
        } else {
            self.split_fraction(si)
        };
        let mx = sa.x + (sb.x - sa.x) * t;
        let my = sa.y + (sb.y - sa.y) * t;
        let mid_lfs = seg.lfs;
        let mid = Point {
            x: mx,
            y: my,
            id: self.mesh.vertices.len() as i32,
            marker: seg.marker,
            attribs: vec![],
            lfs: mid_lfs,
        };
        let ek = edge_key(seg.v0, seg.v1);
        self.encroach.constrained_edges.remove(&ek);
        self.encroach.edge_to_seg.remove(&ek);
        self.grid_remove_seg(si);

        let mut mid_idx = insert_point_lawson(
            self.mesh,
            &mid,
            hint_tri,
            &self.encroach.constrained_edges,
            out_affected,
            None,
            0.0,
            self.state,
        );
        if mid_idx < 0 {
            let mut edge_tri = -1;
            for ti in 0..self.mesh.triangles.len() as i32 {
                if edge_tri >= 0 {
                    break;
                }
                let tr = &self.mesh.triangles[ti as usize];
                if tr.v[0] < 0 {
                    continue;
                }
                for j in 0..3 {
                    let a = tr.v[j];
                    let b = tr.v[(j + 1) % 3];
                    if (a == seg.v0 && b == seg.v1) || (a == seg.v1 && b == seg.v0) {
                        edge_tri = ti;
                        break;
                    }
                }
            }
            if edge_tri >= 0 && edge_tri != hint_tri {
                mid_idx = insert_point_lawson(
                    self.mesh,
                    &mid,
                    edge_tri,
                    &self.encroach.constrained_edges,
                    out_affected,
                    None,
                    0.0,
                    self.state,
                );
            }
        }
        if mid_idx < 0 {
            self.encroach.constrained_edges.insert(ek);
            self.encroach.edge_to_seg.insert(ek, si);
            self.grid_add_seg(si);
            return -1;
        }
        self.steiner.steiner_count += 1;
        self.note_tris(out_affected);
        self.encroach
            .shell_apex
            .resize(self.mesh.vertices.len(), -1);
        {
            let a0 = if seg.v0 < self.encroach.n_input_verts {
                seg.v0
            } else {
                self.encroach.shell_apex[seg.v0 as usize]
            };
            let a1 = if seg.v1 < self.encroach.n_input_verts {
                seg.v1
            } else {
                self.encroach.shell_apex[seg.v1 as usize]
            };
            if a0 >= 0 && self.encroach.acute_apices.contains(&a0) {
                self.encroach.shell_apex[mid_idx as usize] = a0;
            } else if a1 >= 0 && self.encroach.acute_apices.contains(&a1) {
                self.encroach.shell_apex[mid_idx as usize] = a1;
            }
        }
        self.encroach
            .seg_adj
            .resize(self.mesh.vertices.len(), vec![]);
        for nb in &mut self.encroach.seg_adj[seg.v0 as usize] {
            if *nb == seg.v1 {
                *nb = mid_idx;
            }
        }
        for nb in &mut self.encroach.seg_adj[seg.v1 as usize] {
            if *nb == seg.v0 {
                *nb = mid_idx;
            }
        }
        self.encroach.seg_adj[mid_idx as usize] = vec![seg.v0, seg.v1];
        let s1 = Segment {
            v0: seg.v0,
            v1: mid_idx,
            marker: seg.marker,
            lfs: seg.lfs,
            pbc_type: seg.pbc_type,
            no_split: seg.no_split,
            pbc_side: seg.pbc_side,
            pbc_partner: seg.pbc_partner,
        };
        let s2 = Segment {
            v0: mid_idx,
            v1: seg.v1,
            marker: seg.marker,
            lfs: seg.lfs,
            pbc_type: seg.pbc_type,
            no_split: seg.no_split,
            pbc_side: seg.pbc_side,
            pbc_partner: seg.pbc_partner,
        };
        self.mesh.segments[si as usize] = s1.clone();
        let new_si = self.mesh.segments.len() as i32;
        self.mesh.segments.push(s2.clone());
        if self.encroach.seg_side.len() <= new_si as usize {
            self.encroach.seg_side.resize(new_si as usize + 1, 0);
        }
        self.encroach.seg_side[new_si as usize] = self.encroach.seg_side[si as usize];
        self.encroach
            .constrained_edges
            .insert(edge_key(s1.v0, s1.v1));
        self.encroach
            .constrained_edges
            .insert(edge_key(s2.v0, s2.v1));
        self.encroach.edge_to_seg.insert(edge_key(s1.v0, s1.v1), si);
        self.encroach
            .edge_to_seg
            .insert(edge_key(s2.v0, s2.v1), new_si);
        self.grid_add_seg(si);
        self.grid_add_seg(new_si);
        self.update_seg_bounds(si);
        self.update_seg_bounds(new_si);
        mid_idx
    }

    pub(super) fn split_segment(
        &mut self,
        si: i32,
        out_affected: &mut Vec<i32>,
        hint_tri: i32,
    ) -> bool {
        let seg = self.mesh.segments[si as usize].clone();
        let t_used = self.split_fraction(si);
        let mid_idx = self.split_segment_core(si, out_affected, hint_tri, t_used);
        if mid_idx < 0 {
            return false;
        }
        if seg.pbc_type >= 0 && seg.pbc_partner >= 0 {
            let partner_si = seg.pbc_partner;
            let new_si = self.mesh.segments.len() as i32 - 1;
            let mut partner_affected = vec![];
            let partner_hint = self.hint_near(partner_si);
            let partner_mid = self.split_segment_core(
                partner_si,
                &mut partner_affected,
                partner_hint,
                1.0 - t_used,
            );
            if partner_mid >= 0 {
                let p_new_si = self.mesh.segments.len() as i32 - 1;
                self.mesh.segments[si as usize].pbc_partner = p_new_si;
                self.mesh.segments[p_new_si as usize].pbc_partner = si;
                self.mesh.segments[new_si as usize].pbc_partner = partner_si;
                self.mesh.segments[partner_si as usize].pbc_partner = new_si;
                self.mesh.pbc_twin.insert(mid_idx, partner_mid);
                self.mesh.pbc_twin.insert(partner_mid, mid_idx);
                self.mesh.pbc_node_type.insert(mid_idx, seg.pbc_type);
                self.mesh.pbc_node_type.insert(partner_mid, seg.pbc_type);
                out_affected.extend(partner_affected);
            }
        }
        true
    }

    pub(super) fn find_encroached(&self, px: f64, py: f64) -> i32 {
        let mut best = -1;
        let x = self.quant(px, self.encroach.ibx0);
        let y = self.quant(py, self.encroach.iby0);
        for &sft in &self.encroach.active_levels {
            let l = &self.encroach.levels[sft as usize];
            let x0 = (if x > l.quarter { x - l.quarter } else { 0 }) >> sft;
            let mut x1 = (x + l.quarter) >> sft;
            let y0 = (if y > l.quarter { y - l.quarter } else { 0 }) >> sft;
            let mut y1 = (y + l.quarter) >> sft;
            if x1 >= l.nx {
                x1 = l.nx - 1;
            }
            if y1 >= l.ny {
                y1 = l.ny - 1;
            }
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    let mut si = if l.dense {
                        l.head[(ix * l.ny + iy) as usize]
                    } else {
                        let key = SegCellKey::from_parts(ix, iy);
                        l.hhead.get(&key).copied().unwrap_or(-1)
                    };
                    while si >= 0 {
                        if best >= 0 && si > best {
                            si = self.encroach.seg_next[si as usize];
                            continue;
                        }
                        let b = self.encroach.seg_bounds[si as usize];
                        let dd2 = (px - b.cx) * (px - b.cx) + (py - b.cy) * (py - b.cy);
                        if dd2 < b.r2 {
                            let side = self.encroach.seg_side[si as usize];
                            if side == 1 || side == 2 {
                                let sg = &self.mesh.segments[si as usize];
                                let o = orient2d_xy(
                                    self.mesh.vertices[sg.v0 as usize].x,
                                    self.mesh.vertices[sg.v0 as usize].y,
                                    self.mesh.vertices[sg.v1 as usize].x,
                                    self.mesh.vertices[sg.v1 as usize].y,
                                    px,
                                    py,
                                );
                                if (side == 1 && o < 0.0) || (side == 2 && o > 0.0) {
                                    si = self.encroach.seg_next[si as usize];
                                    continue;
                                }
                            }
                            best = si;
                        }
                        si = self.encroach.seg_next[si as usize];
                    }
                }
            }
        }
        best
    }

    pub(super) fn walk_blocked(&self, start_tri: i32, px: f64, py: f64) -> i32 {
        let mut ti = start_tri;
        for _iter in 0..self.mesh.triangles.len() as i32 {
            if ti < 0 || ti >= self.mesh.triangles.len() as i32 {
                return -2;
            }
            let t = &self.mesh.triangles[ti as usize];
            if t.v[0] < 0 {
                return -2;
            }
            let mut exit_edge = -1;
            for j in 0..3 {
                let va = t.v[j];
                let vb = t.v[(j + 1) % 3];
                let o = orient2d_xy(
                    self.mesh.vertices[va as usize].x,
                    self.mesh.vertices[va as usize].y,
                    self.mesh.vertices[vb as usize].x,
                    self.mesh.vertices[vb as usize].y,
                    px,
                    py,
                );
                if o < 0.0 {
                    exit_edge = j as i32;
                    break;
                }
            }
            if exit_edge < 0 {
                return -1;
            }
            let va = t.v[exit_edge as usize];
            let vb = t.v[(exit_edge as usize + 1) % 3];
            if self.encroach.constrained_edges.contains(&edge_key(va, vb)) {
                return self
                    .encroach
                    .edge_to_seg
                    .get(&edge_key(va, vb))
                    .copied()
                    .unwrap_or(-2);
            }
            ti = t.neighbors[exit_edge as usize];
            if ti < 0 {
                return -2;
            }
        }
        -2
    }

    pub(super) fn init_encroach_grid(&mut self) {
        self.encroach.acute_apices = HashSet::new();
        self.encroach.shell_apex = vec![-1; self.mesh.vertices.len()];
        for v in &self.mesh.vertices {
            self.encroach.ibx0 = cpp_min(self.encroach.ibx0, v.x);
            self.encroach.ibx1 = cpp_max(self.encroach.ibx1, v.x);
            self.encroach.iby0 = cpp_min(self.encroach.iby0, v.y);
            self.encroach.iby1 = cpp_max(self.encroach.iby1, v.y);
        }
        let qext = cpp_max(
            self.encroach.ibx1 - self.encroach.ibx0,
            self.encroach.iby1 - self.encroach.iby0,
        );
        self.encroach.qscale = if qext > 0.0 { QMAX / qext } else { 1.0 };
        self.encroach.q_xmax = self.quant(self.encroach.ibx1, self.encroach.ibx0);
        self.encroach.q_ymax = self.quant(self.encroach.iby1, self.encroach.iby0);
        let initial_segs = self.mesh.segments.len() as i32;
        for si in 0..initial_segs {
            self.grid_add_seg(si);
        }

        self.encroach.tri_hint = vec![-1; self.mesh.vertices.len()];
        for ti in 0..self.mesh.triangles.len() as i32 {
            let tr = &self.mesh.triangles[ti as usize];
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                self.encroach.tri_hint[tr.v[j] as usize] = ti;
            }
        }
        let initial_segs = self.mesh.segments.len() as i32;
        for si in 0..initial_segs {
            self.update_seg_bounds(si);
        }
        self.encroach.edge_to_seg = HashMap::new();
        for si in 0..self.mesh.segments.len() as i32 {
            let s = &self.mesh.segments[si as usize];
            self.encroach.edge_to_seg.insert(edge_key(s.v0, s.v1), si);
        }
        self.encroach.seg_side = vec![0; self.mesh.segments.len()];
        for ti in 0..self.mesh.triangles.len() {
            let tr = self.mesh.triangles[ti].clone();
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                let a = tr.v[j];
                let b = tr.v[(j + 1) % 3];
                if let Some(&si) = self.encroach.edge_to_seg.get(&edge_key(a, b)) {
                    self.encroach.seg_side[si as usize] |=
                        if self.mesh.segments[si as usize].v0 == a {
                            1
                        } else {
                            2
                        };
                }
            }
        }
        self.encroach.seg_adj = vec![vec![]; self.mesh.vertices.len()];
        for s in &self.mesh.segments {
            self.encroach.seg_adj[s.v0 as usize].push(s.v1);
            self.encroach.seg_adj[s.v1 as usize].push(s.v0);
        }
    }

    pub(super) fn detect_acute_apices(&mut self) {
        {
            let mut vert_segs: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            for si in 0..self.mesh.segments.len() as i32 {
                let s = &self.mesh.segments[si as usize];
                vert_segs.entry(s.v0).or_default().push(si);
                vert_segs.entry(s.v1).or_default().push(si);
            }
            for (&vi, slist) in &vert_segs {
                if vi >= self.encroach.n_input_verts || slist.len() < 2 {
                    continue;
                }
                for i in 0..slist.len() {
                    for j in i + 1..slist.len() {
                        let si = slist[i];
                        let sj = slist[j];
                        let oi = if self.mesh.segments[si as usize].v0 == vi {
                            self.mesh.segments[si as usize].v1
                        } else {
                            self.mesh.segments[si as usize].v0
                        };
                        let oj = if self.mesh.segments[sj as usize].v0 == vi {
                            self.mesh.segments[sj as usize].v1
                        } else {
                            self.mesh.segments[sj as usize].v0
                        };
                        let dix =
                            self.mesh.vertices[oi as usize].x - self.mesh.vertices[vi as usize].x;
                        let diy =
                            self.mesh.vertices[oi as usize].y - self.mesh.vertices[vi as usize].y;
                        let djx =
                            self.mesh.vertices[oj as usize].x - self.mesh.vertices[vi as usize].x;
                        let djy =
                            self.mesh.vertices[oj as usize].y - self.mesh.vertices[vi as usize].y;
                        let dot = dix * djx + diy * djy;
                        let cross = dix * djy - diy * djx;
                        if dot > 0.0 && cross.abs() < dot * 1.15 {
                            self.encroach.acute_apices.insert(vi);
                        }
                    }
                }
            }
        }
    }
}

fn head_ref(l: &mut SegLevel, ix: i64, iy: i64) -> &mut i32 {
    if l.dense {
        return &mut l.head[(ix * l.ny + iy) as usize];
    }
    let key = SegCellKey::from_parts(ix, iy);
    l.hhead.entry(key).or_insert(-1)
}
