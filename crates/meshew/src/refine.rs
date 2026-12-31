// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Quality refinement transliterated from `tangle.cpp`.
#![allow(unused_assignments)]
// Stage 0 preserves C++ comparisons, nesting, index loops, and literals.
#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::collapsible_if,
    clippy::needless_range_loop
)]

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::cpp_sort::cpp_sort_by;
use crate::geometry::{PipelineState, tri_area};
use crate::insertion::insert_point_lawson;
use crate::metric::{TriMetricResult, tri_metric};
use crate::predicates::orient2d_xy;
use crate::v2t::V2t;
use meshew_io::geometry::edge_key;
use meshew_io::mesh::{
    Marker, Mesh, Options, Point, QUALITY_LIMIT_REASON_PREFIX, Segment, TangleError, cpp_int_cast,
    cpp_max, cpp_min, report_error,
};
use meshew_io::number_format::defaultfloat6;

const NBUCK: i32 = 2048;
const BUCKETS_PER_OCTAVE: f64 = 16.0;
const REQUEUE_CAP: i32 = 4;
const GUARD_FACTOR: f64 = 0.5;
const DENSE_CELL_CAP: i64 = 2_000_000;
const QMAX: f64 = 2_147_483_000.0;

type PQItem = (f64, i32, i32, i32);

/// The packed segment-grid cell key: the cell's x index in the high half and
/// y index in the low half of one u64 (rung R3, ADR 0008). Mirrors the
/// vendor's unsigned long long cell key (vendor/tangle/tangle.cpp); the
/// accessors use the same logical shifts, so the halves round-trip exactly.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct SegCellKey(u64);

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
struct SegLevel {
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
    fn new() -> Self {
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
struct SegBounds {
    cx: f64,
    cy: f64,
    r2: f64,
}

struct Refiner<'a> {
    mesh: &'a mut Mesh,
    opts: &'a Options,
    state: &'a PipelineState,
    min_ang: f64,
    cos_min_ang: f64,
    global_max_a: f64,
    use_region_area: bool,
    n_input_verts: i32,
    max_steiner: i32,
    steiner_count: i32,
    acute_apices: HashSet<i32>,
    shell_apex: Vec<i32>,
    constrained_edges: HashSet<(i32, i32)>,
    levels: Vec<SegLevel>,
    active_levels: Vec<i32>,
    seg_next: Vec<i32>,
    seg_prev: Vec<i32>,
    seg_lev: Vec<i32>,
    seg_cell: Vec<SegCellKey>,
    ibx0: f64,
    iby0: f64,
    ibx1: f64,
    iby1: f64,
    qscale: f64,
    q_xmax: i64,
    q_ymax: i64,
    vert_tri: Vec<i32>,
    seg_bounds: Vec<SegBounds>,
    edge_to_seg: HashMap<(i32, i32), i32>,
    seg_side: Vec<u8>,
    seg_adj: Vec<Vec<i32>>,
    buckets: Vec<Vec<PQItem>>,
    n_q: i64,
    cur_b: i32,
}

impl<'a> Refiner<'a> {
    fn new(
        mesh: &'a mut Mesh,
        opts: &'a Options,
        state: &'a PipelineState,
        n_input_verts: i32,
    ) -> Self {
        let min_ang = if opts.quality { opts.min_angle } else { 0.0 };
        let cos_min_ang = if min_ang > 0.0 {
            (min_ang * std::f64::consts::PI / 180.0).cos()
        } else {
            -1.0
        };
        let global_max_a = if opts.area_limit { opts.max_area } else { -1.0 };
        let use_region_area = opts.area_limit;
        let constrained_edges = mesh.segment_edge_set();
        let seg_count = mesh.segments.len();
        let vertex_count = mesh.vertices.len();
        Self {
            mesh,
            opts,
            state,
            min_ang,
            cos_min_ang,
            global_max_a,
            use_region_area,
            n_input_verts,
            max_steiner: 0,
            steiner_count: 0,
            acute_apices: HashSet::new(),
            shell_apex: vec![-1; vertex_count],
            constrained_edges,
            levels: (0..40).map(|_| SegLevel::new()).collect(),
            active_levels: vec![],
            seg_next: vec![-1; seg_count],
            seg_prev: vec![-1; seg_count],
            seg_lev: vec![-1; seg_count],
            seg_cell: vec![SegCellKey::default(); seg_count],
            ibx0: 1e300,
            iby0: 1e300,
            ibx1: -1e300,
            iby1: -1e300,
            qscale: 1.0,
            q_xmax: 0,
            q_ymax: 0,
            vert_tri: vec![-1; vertex_count],
            seg_bounds: vec![SegBounds::default(); seg_count],
            edge_to_seg: HashMap::new(),
            seg_side: vec![0; seg_count],
            seg_adj: vec![vec![]; vertex_count],
            buckets: (0..NBUCK).map(|_| vec![]).collect(),
            n_q: 0,
            cur_b: NBUCK,
        }
    }

    fn quant(&self, v: f64, v0: f64) -> i64 {
        let t = (v - v0) * self.qscale;
        if !(t > 0.0) {
            return 0;
        }
        if t > QMAX {
            return QMAX as i64;
        }
        t as i64
    }

    fn rebuild_levels(&mut self) {
        self.active_levels.clear();
        for k in 0..self.levels.len() {
            if self.levels[k].count > 0 {
                self.active_levels.push(k as i32);
            }
        }
    }

    fn grid_add_seg(&mut self, si: i32) {
        let si = si as usize;
        if self.seg_lev.len() <= si {
            self.seg_lev.resize(si + 1, -1);
            self.seg_next.resize(si + 1, -1);
            self.seg_prev.resize(si + 1, -1);
            self.seg_cell.resize(si + 1, SegCellKey::default());
        }
        let s = self.mesh.segments[si].clone();
        self.seg_lev[si] = -1;
        if s.no_split {
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        let d = ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)).sqrt();
        if !(d > 0.0) {
            return;
        }
        let need = 2.0 * d * self.qscale + 9.0;
        let mut sft = 4;
        while sft < 39 && ((1i64 << sft) as f64) < need {
            sft += 2;
        }
        let mx = self.quant((sa.x + sb.x) * 0.5, self.ibx0);
        let my = self.quant((sa.y + sb.y) * 0.5, self.iby0);
        let ix = mx >> sft;
        let iy = my >> sft;
        {
            let l = &mut self.levels[sft as usize];
            if l.sft == 0 {
                l.sft = sft;
                l.quarter = (1i64 << sft) / 4;
                l.nx = (self.q_xmax >> sft) + 1;
                l.ny = (self.q_ymax >> sft) + 1;
                l.dense = l.nx * l.ny <= DENSE_CELL_CAP;
                if l.dense {
                    l.head = vec![-1; (l.nx * l.ny) as usize];
                }
            }
        }
        let old_head = {
            let l = &mut self.levels[sft as usize];
            let h = head_ref(l, ix, iy);
            let old = *h;
            *h = si as i32;
            old
        };
        self.seg_next[si] = old_head;
        self.seg_prev[si] = -1;
        if old_head >= 0 {
            self.seg_prev[old_head as usize] = si as i32;
        }
        self.seg_lev[si] = sft;
        self.seg_cell[si] = SegCellKey::from_parts(ix, iy);
        let l = &mut self.levels[sft as usize];
        l.count += 1;
        let rebuild = l.count == 1;
        if rebuild {
            self.rebuild_levels();
        }
    }

    fn grid_remove_seg(&mut self, si: i32) {
        let si = si as usize;
        if si >= self.seg_lev.len() {
            return;
        }
        let sft = self.seg_lev[si];
        if sft < 0 {
            return;
        }
        let nx_ = self.seg_next[si];
        let pv = self.seg_prev[si];
        if pv >= 0 {
            self.seg_next[pv as usize] = nx_;
        } else {
            let cell = self.seg_cell[si];
            let ix = cell.ix();
            let iy = cell.iy();
            let l = &mut self.levels[sft as usize];
            *head_ref(l, ix, iy) = nx_;
        }
        if nx_ >= 0 {
            self.seg_prev[nx_ as usize] = pv;
        }
        self.seg_next[si] = -1;
        self.seg_prev[si] = -1;
        self.seg_lev[si] = -1;
        let l = &mut self.levels[sft as usize];
        l.count -= 1;
        let rebuild = l.count == 0;
        if rebuild {
            self.rebuild_levels();
        }
    }

    fn note_tris(&mut self, tl: &[i32]) {
        if self.vert_tri.len() < self.mesh.vertices.len() {
            self.vert_tri.resize(self.mesh.vertices.len(), -1);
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
                self.vert_tri[tr.v[j] as usize] = ti;
            }
        }
    }

    fn hint_near(&self, si: i32) -> i32 {
        for v in [
            self.mesh.segments[si as usize].v0,
            self.mesh.segments[si as usize].v1,
        ] {
            if v < 0 || v >= self.vert_tri.len() as i32 {
                continue;
            }
            let ti = self.vert_tri[v as usize];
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
        if self.seg_bounds.len() <= si {
            self.seg_bounds.resize(si + 1, SegBounds::default());
        }
        let s = self.mesh.segments[si].clone();
        if s.no_split {
            self.seg_bounds[si].r2 = -1.0;
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        self.seg_bounds[si].cx = (sa.x + sb.x) * 0.5;
        self.seg_bounds[si].cy = (sa.y + sb.y) * 0.5;
        self.seg_bounds[si].r2 =
            ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)) * 0.25;
    }

    fn split_fraction(&self, si: i32) -> f64 {
        if self.min_ang <= 0.0 {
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
            if e >= self.seg_adj.len() as i32 {
                continue;
            }
            let pe = self.mesh.vertices[e as usize].clone();
            let pf = self.mesh.vertices[far as usize].clone();
            let dx = pf.x - pe.x;
            let dy = pf.y - pe.y;
            for &n in &self.seg_adj[e as usize] {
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
                if co > self.cos_min_ang {
                    continue;
                }
                if co < 1.0 - 2.0 * self.cos_min_ang * self.cos_min_ang {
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
                        if co <= self.cos_min_ang
                            && cos_a <= self.cos_min_ang
                            && cos_b <= self.cos_min_ang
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
        self.constrained_edges.remove(&ek);
        self.edge_to_seg.remove(&ek);
        self.grid_remove_seg(si);

        let mut mid_idx = insert_point_lawson(
            self.mesh,
            &mid,
            hint_tri,
            &self.constrained_edges,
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
                    &self.constrained_edges,
                    out_affected,
                    None,
                    0.0,
                    self.state,
                );
            }
        }
        if mid_idx < 0 {
            self.constrained_edges.insert(ek);
            self.edge_to_seg.insert(ek, si);
            self.grid_add_seg(si);
            return -1;
        }
        self.steiner_count += 1;
        self.note_tris(out_affected);
        self.shell_apex.resize(self.mesh.vertices.len(), -1);
        {
            let a0 = if seg.v0 < self.n_input_verts {
                seg.v0
            } else {
                self.shell_apex[seg.v0 as usize]
            };
            let a1 = if seg.v1 < self.n_input_verts {
                seg.v1
            } else {
                self.shell_apex[seg.v1 as usize]
            };
            if a0 >= 0 && self.acute_apices.contains(&a0) {
                self.shell_apex[mid_idx as usize] = a0;
            } else if a1 >= 0 && self.acute_apices.contains(&a1) {
                self.shell_apex[mid_idx as usize] = a1;
            }
        }
        self.seg_adj.resize(self.mesh.vertices.len(), vec![]);
        for nb in &mut self.seg_adj[seg.v0 as usize] {
            if *nb == seg.v1 {
                *nb = mid_idx;
            }
        }
        for nb in &mut self.seg_adj[seg.v1 as usize] {
            if *nb == seg.v0 {
                *nb = mid_idx;
            }
        }
        self.seg_adj[mid_idx as usize] = vec![seg.v0, seg.v1];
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
        if self.seg_side.len() <= new_si as usize {
            self.seg_side.resize(new_si as usize + 1, 0);
        }
        self.seg_side[new_si as usize] = self.seg_side[si as usize];
        self.constrained_edges.insert(edge_key(s1.v0, s1.v1));
        self.constrained_edges.insert(edge_key(s2.v0, s2.v1));
        self.edge_to_seg.insert(edge_key(s1.v0, s1.v1), si);
        self.edge_to_seg.insert(edge_key(s2.v0, s2.v1), new_si);
        self.grid_add_seg(si);
        self.grid_add_seg(new_si);
        self.update_seg_bounds(si);
        self.update_seg_bounds(new_si);
        mid_idx
    }

    fn split_segment(&mut self, si: i32, out_affected: &mut Vec<i32>, hint_tri: i32) -> bool {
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

    fn find_encroached(&self, px: f64, py: f64) -> i32 {
        let mut best = -1;
        let x = self.quant(px, self.ibx0);
        let y = self.quant(py, self.iby0);
        for &sft in &self.active_levels {
            let l = &self.levels[sft as usize];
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
                            si = self.seg_next[si as usize];
                            continue;
                        }
                        let b = self.seg_bounds[si as usize];
                        let dd2 = (px - b.cx) * (px - b.cx) + (py - b.cy) * (py - b.cy);
                        if dd2 < b.r2 {
                            let side = self.seg_side[si as usize];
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
                                    si = self.seg_next[si as usize];
                                    continue;
                                }
                            }
                            best = si;
                        }
                        si = self.seg_next[si as usize];
                    }
                }
            }
        }
        best
    }

    fn walk_blocked(&self, start_tri: i32, px: f64, py: f64) -> i32 {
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
            if self.constrained_edges.contains(&edge_key(va, vb)) {
                return self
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

    fn bucket_of(&self, prio: f64) -> i32 {
        let v = -prio;
        if !(v > 0.0) {
            return 0;
        }
        let l = 0.5 * v.log2();
        let b = cpp_int_cast((BUCKETS_PER_OCTAVE * l).floor()) + NBUCK / 2;
        if b < 0 {
            0
        } else if b >= NBUCK {
            NBUCK - 1
        } else {
            b
        }
    }

    fn pqpush(&mut self, item: PQItem) {
        let b = self.bucket_of(item.0);
        self.buckets[b as usize].push(item);
        self.n_q += 1;
        if b < self.cur_b {
            self.cur_b = b;
        }
    }

    fn pqpop(&mut self) -> PQItem {
        while self.cur_b < NBUCK && self.buckets[self.cur_b as usize].is_empty() {
            self.cur_b += 1;
        }
        let item = self.buckets[self.cur_b as usize]
            .pop()
            .expect("nonempty PQ bucket");
        self.n_q -= 1;
        item
    }

    fn run(&mut self) -> Result<(), TangleError> {
        let nv = self.mesh.vertices.len() as i32;
        let nt = self.mesh.triangles.len() as i32;
        let (lfs, bg_size) = self.compute_lfs(nv, nt);
        self.estimate_steiner_cap(nv, nt, &lfs, &bg_size);
        self.init_encroach_grid();
        self.detect_acute_apices();
        let (dbg_insert, dbg_encroach, dbg_skip, dbg_fail) = self.quality_pass();
        self.finish_quality_pass(dbg_insert, dbg_encroach, dbg_skip, dbg_fail)
    }

    fn compute_lfs(&mut self, nv: i32, nt: i32) -> (Vec<f64>, Vec<f64>) {
        let v2t = V2t::build(self.mesh);

        let bb_diag;
        {
            let mut xmin = 1e30;
            let mut xmax = -1e30;
            let mut ymin = 1e30;
            let mut ymax = -1e30;
            for vi in 0..nv {
                xmin = cpp_min(xmin, self.mesh.vertices[vi as usize].x);
                xmax = cpp_max(xmax, self.mesh.vertices[vi as usize].x);
                ymin = cpp_min(ymin, self.mesh.vertices[vi as usize].y);
                ymax = cpp_max(ymax, self.mesh.vertices[vi as usize].y);
            }
            bb_diag = ((xmax - xmin) * (xmax - xmin) + (ymax - ymin) * (ymax - ymin)).sqrt();
        }

        let mut lfs = vec![1e30; nv as usize];
        for i in 0..nt {
            let t = &self.mesh.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            let p0 = &self.mesh.vertices[t.v[0] as usize];
            let p1 = &self.mesh.vertices[t.v[1] as usize];
            let p2 = &self.mesh.vertices[t.v[2] as usize];
            let area = tri_area(p0, p1, p2);
            let e0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
            let e1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
            let e2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
            let mut r = if area > 0.0 {
                e0 * e1 * e2 / (4.0 * area)
            } else {
                0.0
            };
            if r > 0.0 {
                r = cpp_min(r, bb_diag);
                for j in 0..3 {
                    lfs[t.v[j] as usize] = cpp_min(lfs[t.v[j] as usize], r);
                }
            }
        }
        for vi in 0..nv as usize {
            if self.mesh.vertices[vi].lfs > 0.0 {
                lfs[vi] = cpp_min(lfs[vi], self.mesh.vertices[vi].lfs);
            }
        }

        let mut bg_size = vec![1e30; nv as usize];
        for vi in 0..nv as usize {
            let mut amax = self.global_max_a;
            if self.use_region_area {
                for &ti in v2t.tris_at(vi) {
                    let t = &self.mesh.triangles[ti as usize];
                    if t.v[0] < 0 {
                        continue;
                    }
                    if t.region_max_area > 0.0 {
                        amax = if amax > 0.0 {
                            cpp_min(amax, t.region_max_area)
                        } else {
                            t.region_max_area
                        };
                    }
                }
            }
            if amax > 0.0 {
                bg_size[vi] = (4.0 * amax / 3.0f64.sqrt()).sqrt();
            }
            let mut inc_r = vec![];
            for &ti in v2t.tris_at(vi) {
                let t = &self.mesh.triangles[ti as usize];
                if t.v[0] < 0 {
                    continue;
                }
                let p0 = &self.mesh.vertices[t.v[0] as usize];
                let p1 = &self.mesh.vertices[t.v[1] as usize];
                let p2 = &self.mesh.vertices[t.v[2] as usize];
                let a2 = tri_area(p0, p1, p2);
                let ee0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
                let ee1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
                let ee2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
                let r2 = if a2 > 0.0 {
                    ee0 * ee1 * ee2 / (4.0 * a2)
                } else {
                    0.0
                };
                if r2 > 0.0 {
                    inc_r.push(cpp_min(r2, bb_diag));
                }
            }
            if !inc_r.is_empty() {
                cpp_sort_by(&mut inc_r, |a, b| a < b);
                let med_r = inc_r[inc_r.len() / 2];
                bg_size[vi] = cpp_min(bg_size[vi], med_r);
            }
        }
        (lfs, bg_size)
    }

    fn estimate_steiner_cap(&mut self, nv: i32, nt: i32, lfs: &[f64], bg_size: &[f64]) {
        let alpha = 3.0f64.sqrt() / 4.0;
        let pi_over_alpha = std::f64::consts::PI / alpha;
        let cos_min_angle = (self.min_ang * std::f64::consts::PI / 180.0).cos();
        let mut est_background = 0.0;
        let mut n_cdt = 0;
        let mut n_bad_cdt = 0;
        let mut total_area = 0.0;
        for i in 0..nt {
            let t = &self.mesh.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            n_cdt += 1;
            let area = tri_area(
                &self.mesh.vertices[t.v[0] as usize],
                &self.mesh.vertices[t.v[1] as usize],
                &self.mesh.vertices[t.v[2] as usize],
            );
            total_area += area;
            let h =
                (bg_size[t.v[0] as usize] + bg_size[t.v[1] as usize] + bg_size[t.v[2] as usize])
                    / 3.0;
            let bg_est = area / (alpha * h * h);
            let p0 = &self.mesh.vertices[t.v[0] as usize];
            let p1 = &self.mesh.vertices[t.v[1] as usize];
            let p2 = &self.mesh.vertices[t.v[2] as usize];
            let e0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
            let e1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
            let e2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
            let cos_a0 = (e1 * e1 + e2 * e2 - e0 * e0) / (2.0 * e1 * e2 + 1e-30);
            let cos_a1 = (e0 * e0 + e2 * e2 - e1 * e1) / (2.0 * e0 * e2 + 1e-30);
            let cos_a2 = (e0 * e0 + e1 * e1 - e2 * e2) / (2.0 * e0 * e1 + 1e-30);
            let cos_max = cpp_max(cpp_max(cos_a0, cos_a1), cos_a2);
            let is_bad = cos_max > cos_min_angle;
            if is_bad {
                n_bad_cdt += 1;
            }
            if is_bad && bg_est > 6.0 {
                est_background += bg_est * 1.7;
            } else {
                est_background += cpp_max(bg_est, 6.0);
            }
        }

        let mut est_seeds = 0.0;
        let mut n_seeds = 0;
        for vi in 0..nv as usize {
            let h = lfs[vi];
            let bg = bg_size[vi];
            if h >= 1e29 || h >= bg * 0.5 {
                continue;
            }
            n_seeds += 1;
            let ratio = bg / h;
            let log_r = ratio.ln();
            let mut seed_contrib = pi_over_alpha * (1.0 + 2.0 * log_r) * cpp_max(1.0, log_r);
            seed_contrib -= pi_over_alpha;
            if seed_contrib > 0.0 {
                est_seeds += seed_contrib;
            }
        }

        let mut est_seg_lfs = 0.0;
        for s in &self.mesh.segments {
            if s.lfs <= 0.0 {
                continue;
            }
            let ldx = self.mesh.vertices[s.v1 as usize].x - self.mesh.vertices[s.v0 as usize].x;
            let ldy = self.mesh.vertices[s.v1 as usize].y - self.mesh.vertices[s.v0 as usize].y;
            let l = (ldx * ldx + ldy * ldy).sqrt();
            est_seg_lfs += 6.0 * l / (alpha * s.lfs);
        }

        let mut est_gaps = 0.0;
        {
            let mut seg_set = HashSet::new();
            let mut seg_nb = vec![vec![]; nv as usize];
            for sg in &self.mesh.segments {
                if sg.v0 < 0 || sg.v1 < 0 || sg.v0 >= nv || sg.v1 >= nv {
                    continue;
                }
                seg_set.insert(edge_key(sg.v0, sg.v1));
                seg_nb[sg.v0 as usize].push(sg.v1);
                seg_nb[sg.v1 as usize].push(sg.v0);
            }
            for i in 0..nt {
                let t = &self.mesh.triangles[i as usize];
                if t.v[0] < 0 {
                    continue;
                }
                for j in 0..3 {
                    let va = t.v[j];
                    let vb = t.v[(j + 1) % 3];
                    let vp = t.v[(j + 2) % 3];
                    if seg_nb[vp as usize].is_empty() || !seg_set.contains(&edge_key(va, vb)) {
                        continue;
                    }
                    let a = self.mesh.vertices[va as usize].clone();
                    let b = self.mesh.vertices[vb as usize].clone();
                    let p = self.mesh.vertices[vp as usize].clone();
                    let l = ((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)).sqrt();
                    if !(l > 0.0) {
                        continue;
                    }
                    let sx = [a.x, 0.5 * (a.x + b.x), b.x];
                    let sy = [a.y, 0.5 * (a.y + b.y), b.y];
                    let mut d_far = 0.0;
                    for k in 0..3 {
                        let mut d_near = 1e300;
                        for &q in &seg_nb[vp as usize] {
                            d_near = cpp_min(
                                d_near,
                                dist_to_seg(sx[k], sy[k], &p, &self.mesh.vertices[q as usize]),
                            );
                        }
                        d_far = cpp_max(d_far, d_near);
                    }
                    if d_far > 0.0 && d_far < 0.5 * l {
                        est_gaps += 2.0 * l / d_far;
                    }
                }
            }
        }

        let est_total_tris = est_background + est_seeds + est_seg_lfs;
        self.max_steiner = cpp_int_cast(cpp_min(
            2.0e9,
            cpp_max(10000.0, (est_total_tris + est_gaps) * 5.0),
        ));
        if !self.opts.quiet {
            // The vendor prints totalArea through std::cerr's default
            // formatting (6 significant digits); Rust f64 Display would
            // emit the shortest round-trip repr instead (issue #74).
            eprintln!(
                "  CDT: {} tris ({} bad), area={}, seeds: {}",
                n_cdt,
                n_bad_cdt,
                defaultfloat6(total_area),
                n_seeds
            );
            eprint!("  Est triangles: {}", cpp_int_cast(est_total_tris));
            if est_gaps > 0.0 {
                eprint!(" + {} for thin gaps", est_gaps as i64);
            }
            eprintln!(", Steiner limit: {}", self.max_steiner);
        }
        self.steiner_count = 0;

        {
            let est_cap = cpp_min(est_total_tris, self.max_steiner as f64);
            if est_cap > 0.0 {
                self.mesh.triangles.reserve((est_cap * 1.3) as usize + 64);
                self.mesh.vertices.reserve((est_cap * 0.7) as usize + 64);
            }
        }
    }

    fn init_encroach_grid(&mut self) {
        self.acute_apices = HashSet::new();
        self.shell_apex = vec![-1; self.mesh.vertices.len()];
        for v in &self.mesh.vertices {
            self.ibx0 = cpp_min(self.ibx0, v.x);
            self.ibx1 = cpp_max(self.ibx1, v.x);
            self.iby0 = cpp_min(self.iby0, v.y);
            self.iby1 = cpp_max(self.iby1, v.y);
        }
        let qext = cpp_max(self.ibx1 - self.ibx0, self.iby1 - self.iby0);
        self.qscale = if qext > 0.0 { QMAX / qext } else { 1.0 };
        self.q_xmax = self.quant(self.ibx1, self.ibx0);
        self.q_ymax = self.quant(self.iby1, self.iby0);
        let initial_segs = self.mesh.segments.len() as i32;
        for si in 0..initial_segs {
            self.grid_add_seg(si);
        }

        self.vert_tri = vec![-1; self.mesh.vertices.len()];
        for ti in 0..self.mesh.triangles.len() as i32 {
            let tr = &self.mesh.triangles[ti as usize];
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                self.vert_tri[tr.v[j] as usize] = ti;
            }
        }
        let initial_segs = self.mesh.segments.len() as i32;
        for si in 0..initial_segs {
            self.update_seg_bounds(si);
        }
        self.edge_to_seg = HashMap::new();
        for si in 0..self.mesh.segments.len() as i32 {
            let s = &self.mesh.segments[si as usize];
            self.edge_to_seg.insert(edge_key(s.v0, s.v1), si);
        }
        self.seg_side = vec![0; self.mesh.segments.len()];
        for ti in 0..self.mesh.triangles.len() {
            let tr = self.mesh.triangles[ti].clone();
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                let a = tr.v[j];
                let b = tr.v[(j + 1) % 3];
                if let Some(&si) = self.edge_to_seg.get(&edge_key(a, b)) {
                    self.seg_side[si as usize] |= if self.mesh.segments[si as usize].v0 == a {
                        1
                    } else {
                        2
                    };
                }
            }
        }
        self.seg_adj = vec![vec![]; self.mesh.vertices.len()];
        for s in &self.mesh.segments {
            self.seg_adj[s.v0 as usize].push(s.v1);
            self.seg_adj[s.v1 as usize].push(s.v0);
        }
    }

    fn detect_acute_apices(&mut self) {
        {
            let mut vert_segs: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            for si in 0..self.mesh.segments.len() as i32 {
                let s = &self.mesh.segments[si as usize];
                vert_segs.entry(s.v0).or_default().push(si);
                vert_segs.entry(s.v1).or_default().push(si);
            }
            for (&vi, slist) in &vert_segs {
                if vi >= self.n_input_verts || slist.len() < 2 {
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
                            self.acute_apices.insert(vi);
                        }
                    }
                }
            }
        }
    }

    fn quality_pass(&mut self) -> (i32, i32, i32, i32) {
        let offconst = if self.min_ang > 0.0 {
            0.475
                * ((1.0 + (self.min_ang * std::f64::consts::PI / 180.0).cos())
                    / (1.0 - (self.min_ang * std::f64::consts::PI / 180.0).cos()))
                .sqrt()
        } else {
            0.0
        };

        for i in 0..self.mesh.triangles.len() as i32 {
            let mr = tri_metric(
                self.mesh,
                i,
                self.min_ang,
                self.global_max_a,
                self.use_region_area,
                self.cos_min_ang,
                self.state,
            );
            if mr.metric > 0.0 {
                let generation = self.mesh.triangles[i as usize].generation;
                self.pqpush((prio_key(&mr), i, generation, 0));
            }
        }

        let mut affected: Vec<i32> = vec![];
        let mut to_check: Vec<i32> = vec![];
        let mut seg_aff: Vec<i32> = vec![];
        let mut flip_buf: Vec<(i32, i32)> = vec![];
        let mut dbg_encroach = 0;
        let mut dbg_insert = 0;
        let mut dbg_skip = 0;
        let mut dbg_fail = 0;

        'refine: while self.n_q > 0 && self.steiner_count < self.max_steiner {
            let (_metric, bad_idx, r#gen, retry) = self.pqpop();
            if bad_idx >= self.mesh.triangles.len() as i32 {
                continue;
            }
            let bt = self.mesh.triangles[bad_idx as usize].clone();
            if bt.v[0] < 0 {
                continue;
            }
            if bt.generation != r#gen {
                continue;
            }
            let tmr = tri_metric(
                self.mesh,
                bad_idx,
                self.min_ang,
                self.global_max_a,
                self.use_region_area,
                self.cos_min_ang,
                self.state,
            );
            if tmr.metric <= 0.0 {
                continue;
            }
            let ang_viol = tmr.ang_viol;
            let area_viol = tmr.area_viol;
            let a = self.mesh.vertices[bt.v[0] as usize].clone();
            let b = self.mesh.vertices[bt.v[1] as usize].clone();
            let c = self.mesh.vertices[bt.v[2] as usize].clone();

            if ang_viol && !area_viol {
                let la2 = tmr.la2;
                let lb2 = tmr.lb2;
                let lc2 = tmr.lc2;
                let mut min_v = 0;
                if lb2 < la2 && lb2 < lc2 {
                    min_v = 1;
                } else if lc2 < la2 {
                    min_v = 2;
                }
                let va = bt.v[min_v];
                let vb = bt.v[(min_v + 1) % 3];
                let vc = bt.v[(min_v + 2) % 3];
                if self.constrained_edges.contains(&edge_key(va, vb))
                    && self.constrained_edges.contains(&edge_key(va, vc))
                {
                    dbg_skip += 1;
                    continue;
                }
                if va < self.shell_apex.len() as i32 && self.shell_apex[va as usize] >= 0 {
                    if self.constrained_edges.contains(&edge_key(va, vb))
                        || self.constrained_edges.contains(&edge_key(va, vc))
                    {
                        dbg_skip += 1;
                        continue;
                    }
                }
            }

            let (mut tcx, mut tcy);
            if ang_viol {
                let xdo = b.x - a.x;
                let ydo = b.y - a.y;
                let xao = c.x - a.x;
                let yao = c.y - a.y;
                let d = 2.0 * (xdo * yao - ydo * xao);
                let dmag = (xdo * yao).abs() + (ydo * xao).abs();
                if d.abs() < 1e-12 * dmag || dmag == 0.0 {
                    tcx = (a.x + b.x + c.x) / 3.0;
                    tcy = (a.y + b.y + c.y) / 3.0;
                } else {
                    let dodist = tmr.lc2;
                    let aodist = tmr.lb2;
                    tcx = a.x + (yao * dodist - ydo * aodist) / d;
                    tcy = a.y + (xdo * aodist - xao * dodist) / d;
                }
                let dodist = tmr.lc2;
                let aodist = tmr.lb2;
                let dadist = tmr.la2;
                let dx = tcx - a.x;
                let dy = tcy - a.y;
                if dodist < aodist && dodist < dadist {
                    let dxoff = 0.5 * xdo - offconst * ydo;
                    let dyoff = 0.5 * ydo + offconst * xdo;
                    if dxoff * dxoff + dyoff * dyoff < dx * dx + dy * dy {
                        tcx = a.x + dxoff;
                        tcy = a.y + dyoff;
                    }
                } else if aodist < dadist {
                    let dxoff = 0.5 * xao + offconst * yao;
                    let dyoff = 0.5 * yao - offconst * xao;
                    if dxoff * dxoff + dyoff * dyoff < dx * dx + dy * dy {
                        tcx = a.x + dxoff;
                        tcy = a.y + dyoff;
                    }
                } else {
                    let dxoff = 0.5 * (c.x - b.x) - offconst * (c.y - b.y);
                    let dyoff = 0.5 * (c.y - b.y) + offconst * (c.x - b.x);
                    if dxoff * dxoff + dyoff * dyoff
                        < (dx - xdo) * (dx - xdo) + (dy - ydo) * (dy - ydo)
                    {
                        tcx = b.x + dxoff;
                        tcy = b.y + dyoff;
                    }
                }
            } else {
                tcx = (a.x + b.x + c.x) / 3.0;
                tcy = (a.y + b.y + c.y) / 3.0;
            }

            let mut enc_seg = self.find_encroached(tcx, tcy);
            if enc_seg < 0 {
                let blk = self.walk_blocked(bad_idx, tcx, tcy);
                if blk == -2 {
                    dbg_fail += 1;
                    continue;
                }
                if blk >= 0 {
                    if self.mesh.segments[blk as usize].no_split {
                        dbg_skip += 1;
                        continue;
                    }
                    enc_seg = blk;
                }
            }
            if enc_seg >= 0
                && self.opts.no_steiner
                && self.mesh.segments[enc_seg as usize].marker != Marker::ZERO
            {
                continue;
            }
            if enc_seg >= 0 {
                seg_aff.clear();
                if self.split_segment(enc_seg, &mut seg_aff, bad_idx) {
                    dbg_encroach += 1;
                    let mut bad_in_seg = false;
                    for &ti2 in &seg_aff {
                        if ti2 == bad_idx {
                            bad_in_seg = true;
                            break;
                        }
                    }
                    if !bad_in_seg
                        && retry + 1 < REQUEUE_CAP
                        && bad_idx < self.mesh.triangles.len() as i32
                        && self.mesh.triangles[bad_idx as usize].v[0] >= 0
                    {
                        let mrb = tri_metric(
                            self.mesh,
                            bad_idx,
                            self.min_ang,
                            self.global_max_a,
                            self.use_region_area,
                            self.cos_min_ang,
                            self.state,
                        );
                        if mrb.metric > 0.0 {
                            let generation = self.mesh.triangles[bad_idx as usize].generation;
                            self.pqpush((prio_key(&mrb), bad_idx, generation, retry + 1));
                        }
                    }
                    for &ti2 in &seg_aff {
                        if ti2 >= 0
                            && ti2 < self.mesh.triangles.len() as i32
                            && self.mesh.triangles[ti2 as usize].v[0] >= 0
                        {
                            let mr2 = tri_metric(
                                self.mesh,
                                ti2,
                                self.min_ang,
                                self.global_max_a,
                                self.use_region_area,
                                self.cos_min_ang,
                                self.state,
                            );
                            if mr2.metric > 0.0 {
                                let generation = self.mesh.triangles[ti2 as usize].generation;
                                self.pqpush((prio_key(&mr2), ti2, generation, 0));
                            }
                            for k in 0..3 {
                                let nb = self.mesh.triangles[ti2 as usize].neighbors[k];
                                if nb >= 0 {
                                    let mr2 = tri_metric(
                                        self.mesh,
                                        nb,
                                        self.min_ang,
                                        self.global_max_a,
                                        self.use_region_area,
                                        self.cos_min_ang,
                                        self.state,
                                    );
                                    if mr2.metric > 0.0 {
                                        let generation =
                                            self.mesh.triangles[nb as usize].generation;
                                        self.pqpush((prio_key(&mr2), nb, generation, 0));
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'refine;
            }

            let min_edge2 = cpp_min(tmr.la2, cpp_min(tmr.lb2, tmr.lc2));
            let guard_dist2 = GUARD_FACTOR * GUARD_FACTOR * min_edge2;
            let np = Point {
                x: tcx,
                y: tcy,
                id: self.mesh.vertices.len() as i32,
                marker: Marker::ZERO,
                attribs: vec![],
                lfs: -1.0,
            };
            affected.clear();
            let new_pt = insert_point_lawson(
                self.mesh,
                &np,
                bad_idx,
                &self.constrained_edges,
                &mut affected,
                Some(&mut flip_buf),
                guard_dist2,
                self.state,
            );
            if new_pt < 0 {
                dbg_fail += 1;
                continue;
            }
            self.note_tris(&affected);
            self.steiner_count += 1;
            dbg_insert += 1;

            to_check.clear();
            to_check.extend(&affected);
            cpp_sort_by(&mut to_check, |a, b| a < b);
            to_check.dedup();
            for &ti in &to_check {
                if ti < 0 || ti >= self.mesh.triangles.len() as i32 {
                    continue;
                }
                let mr = tri_metric(
                    self.mesh,
                    ti,
                    self.min_ang,
                    self.global_max_a,
                    self.use_region_area,
                    self.cos_min_ang,
                    self.state,
                );
                if mr.metric > 0.0 {
                    let generation = self.mesh.triangles[ti as usize].generation;
                    self.pqpush((prio_key(&mr), ti, generation, 0));
                }
            }
        }
        (dbg_insert, dbg_encroach, dbg_skip, dbg_fail)
    }

    fn finish_quality_pass(
        &mut self,
        dbg_insert: i32,
        dbg_encroach: i32,
        dbg_skip: i32,
        dbg_fail: i32,
    ) -> Result<(), TangleError> {
        let mut stopped_short: Option<TangleError> = None;
        if self.steiner_count >= self.max_steiner && self.n_q > 0 {
            let mut left = 0i64;
            for i in 0..self.mesh.triangles.len() as i32 {
                if self.mesh.triangles[i as usize].v[0] < 0 {
                    continue;
                }
                let m = tri_metric(
                    self.mesh,
                    i,
                    self.min_ang,
                    self.global_max_a,
                    self.use_region_area,
                    self.cos_min_ang,
                    self.state,
                );
                if m.ang_viol || m.area_viol {
                    left += 1;
                }
            }
            if left > 0 {
                let error = TangleError::Mesh(format!(
                    "{QUALITY_LIMIT_REASON_PREFIX} {} added points with {} triangle(s) still below the minimum\nangle or above the area limit. The mesh would not meet the quality\nrequested, so no output is written. Check the geometry for very small\nfeatures (points or lines almost touching) that are not intended.",
                    self.max_steiner, left
                ));
                // The C++ original prints this reason inside the refinement
                // step, before the advisory summary below (refineQuality in
                // vendor/tangle/tangle.cpp). Report it at the failure site so
                // the console order matches the oracle; the CLI boundary
                // recognizes the pre-reported reason
                // (TangleError::reported_at_source) and does not print it twice.
                report_error(&error);
                stopped_short = Some(error);
            }
        }
        if !self.opts.quiet {
            eprintln!(
                "Quality refinement: {} Steiner points, {} segment splits, {} skipped, {} failed insertions",
                dbg_insert, dbg_encroach, dbg_skip, dbg_fail
            );
        }
        match stopped_short {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

#[doc(hidden)]
pub fn refine_quality(
    mesh: &mut Mesh,
    opts: &Options,
    n_input_verts: i32,
    state: &PipelineState,
) -> Result<(), TangleError> {
    if !opts.quality && !opts.area_limit {
        return Ok(());
    }
    Refiner::new(mesh, opts, state, n_input_verts).run()
}

fn head_ref(l: &mut SegLevel, ix: i64, iy: i64) -> &mut i32 {
    if l.dense {
        return &mut l.head[(ix * l.ny + iy) as usize];
    }
    let key = SegCellKey::from_parts(ix, iy);
    l.hhead.entry(key).or_insert(-1)
}

fn dist_to_seg(px: f64, py: f64, a: &Point, b: &Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l2 = dx * dx + dy * dy;
    let mut t = if l2 > 0.0 {
        ((px - a.x) * dx + (py - a.y) * dy) / l2
    } else {
        0.0
    };
    t = cpp_max(0.0, cpp_min(1.0, t));
    let ex = px - (a.x + t * dx);
    let ey = py - (a.y + t * dy);
    (ex * ex + ey * ey).sqrt()
}

fn prio_key(mr: &TriMetricResult) -> f64 {
    let min_edge2 = cpp_min(mr.la2, cpp_min(mr.lb2, mr.lc2));
    -min_edge2
}
