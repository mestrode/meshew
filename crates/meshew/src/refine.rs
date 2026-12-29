// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Quality refinement transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
#![allow(unused_assignments)]
// Stage 0 preserves C++ comparisons, nesting, index loops, and literals.
#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::collapsible_if
)]

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::cpp_sort::cppSortBy;
use crate::geometry::{PipelineState, triArea};
use crate::insertion::insertPointLawson;
use crate::metric::{TriMetricResult, triMetric};
use crate::predicates::orient2d_xy;
use meshew_io::geometry::edgeKey;
use meshew_io::mesh::{
    Marker, Mesh, Options, Point, QUALITY_LIMIT_REASON_PREFIX, Segment, TangleError, cppIntCast,
    cppMax, cppMin, reportError,
};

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
    minAng: f64,
    cosMinAng: f64,
    globalMaxA: f64,
    useRegionArea: bool,
    nInputVerts: i32,
    maxSteiner: i32,
    steinerCount: i32,
    acuteApices: HashSet<i32>,
    shellApex: Vec<i32>,
    constrainedEdges: HashSet<(i32, i32)>,
    levels: Vec<SegLevel>,
    activeLevels: Vec<i32>,
    segNext: Vec<i32>,
    segPrev: Vec<i32>,
    segLev: Vec<i32>,
    segCell: Vec<SegCellKey>,
    ibx0: f64,
    iby0: f64,
    ibx1: f64,
    iby1: f64,
    qscale: f64,
    qXmax: i64,
    qYmax: i64,
    vertTri: Vec<i32>,
    segBounds: Vec<SegBounds>,
    edgeToSeg: HashMap<(i32, i32), i32>,
    segSide: Vec<u8>,
    segAdj: Vec<Vec<i32>>,
    buckets: Vec<Vec<PQItem>>,
    nQ: i64,
    curB: i32,
}

impl<'a> Refiner<'a> {
    fn new(
        mesh: &'a mut Mesh,
        opts: &'a Options,
        state: &'a PipelineState,
        nInputVerts: i32,
    ) -> Self {
        let minAng = if opts.quality { opts.min_angle } else { 0.0 };
        let cosMinAng = if minAng > 0.0 {
            (minAng * std::f64::consts::PI / 180.0).cos()
        } else {
            -1.0
        };
        let globalMaxA = if opts.area_limit { opts.max_area } else { -1.0 };
        let useRegionArea = opts.area_limit;
        let mut constrainedEdges = HashSet::new();
        for s in &mesh.segments {
            constrainedEdges.insert(edgeKey(s.v0, s.v1));
        }
        let segCount = mesh.segments.len();
        let vertexCount = mesh.vertices.len();
        Self {
            mesh,
            opts,
            state,
            minAng,
            cosMinAng,
            globalMaxA,
            useRegionArea,
            nInputVerts,
            maxSteiner: 0,
            steinerCount: 0,
            acuteApices: HashSet::new(),
            shellApex: vec![-1; vertexCount],
            constrainedEdges,
            levels: (0..40).map(|_| SegLevel::new()).collect(),
            activeLevels: vec![],
            segNext: vec![-1; segCount],
            segPrev: vec![-1; segCount],
            segLev: vec![-1; segCount],
            segCell: vec![SegCellKey::default(); segCount],
            ibx0: 1e300,
            iby0: 1e300,
            ibx1: -1e300,
            iby1: -1e300,
            qscale: 1.0,
            qXmax: 0,
            qYmax: 0,
            vertTri: vec![-1; vertexCount],
            segBounds: vec![SegBounds::default(); segCount],
            edgeToSeg: HashMap::new(),
            segSide: vec![0; segCount],
            segAdj: vec![vec![]; vertexCount],
            buckets: (0..NBUCK).map(|_| vec![]).collect(),
            nQ: 0,
            curB: NBUCK,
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

    fn rebuildLevels(&mut self) {
        self.activeLevels.clear();
        for k in 0..self.levels.len() {
            if self.levels[k].count > 0 {
                self.activeLevels.push(k as i32);
            }
        }
    }

    fn gridAddSeg(&mut self, si: i32) {
        let si = si as usize;
        if self.segLev.len() <= si {
            self.segLev.resize(si + 1, -1);
            self.segNext.resize(si + 1, -1);
            self.segPrev.resize(si + 1, -1);
            self.segCell.resize(si + 1, SegCellKey::default());
        }
        let s = self.mesh.segments[si].clone();
        self.segLev[si] = -1;
        if s.no_split {
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        let D = ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)).sqrt();
        if !(D > 0.0) {
            return;
        }
        let need = 2.0 * D * self.qscale + 9.0;
        let mut sft = 4;
        while sft < 39 && ((1i64 << sft) as f64) < need {
            sft += 2;
        }
        let mx = self.quant((sa.x + sb.x) * 0.5, self.ibx0);
        let my = self.quant((sa.y + sb.y) * 0.5, self.iby0);
        let ix = mx >> sft;
        let iy = my >> sft;
        {
            let L = &mut self.levels[sft as usize];
            if L.sft == 0 {
                L.sft = sft;
                L.quarter = (1i64 << sft) / 4;
                L.nx = (self.qXmax >> sft) + 1;
                L.ny = (self.qYmax >> sft) + 1;
                L.dense = L.nx * L.ny <= DENSE_CELL_CAP;
                if L.dense {
                    L.head = vec![-1; (L.nx * L.ny) as usize];
                }
            }
        }
        let oldHead = {
            let L = &mut self.levels[sft as usize];
            let h = headRef(L, ix, iy);
            let old = *h;
            *h = si as i32;
            old
        };
        self.segNext[si] = oldHead;
        self.segPrev[si] = -1;
        if oldHead >= 0 {
            self.segPrev[oldHead as usize] = si as i32;
        }
        self.segLev[si] = sft;
        self.segCell[si] = SegCellKey::from_parts(ix, iy);
        let L = &mut self.levels[sft as usize];
        L.count += 1;
        let rebuild = L.count == 1;
        if rebuild {
            self.rebuildLevels();
        }
    }

    fn gridRemoveSeg(&mut self, si: i32) {
        let si = si as usize;
        if si >= self.segLev.len() {
            return;
        }
        let sft = self.segLev[si];
        if sft < 0 {
            return;
        }
        let nx_ = self.segNext[si];
        let pv = self.segPrev[si];
        if pv >= 0 {
            self.segNext[pv as usize] = nx_;
        } else {
            let cell = self.segCell[si];
            let ix = cell.ix();
            let iy = cell.iy();
            let L = &mut self.levels[sft as usize];
            *headRef(L, ix, iy) = nx_;
        }
        if nx_ >= 0 {
            self.segPrev[nx_ as usize] = pv;
        }
        self.segNext[si] = -1;
        self.segPrev[si] = -1;
        self.segLev[si] = -1;
        let L = &mut self.levels[sft as usize];
        L.count -= 1;
        let rebuild = L.count == 0;
        if rebuild {
            self.rebuildLevels();
        }
    }

    fn noteTris(&mut self, tl: &[i32]) {
        if self.vertTri.len() < self.mesh.vertices.len() {
            self.vertTri.resize(self.mesh.vertices.len(), -1);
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
                self.vertTri[tr.v[j] as usize] = ti;
            }
        }
    }

    fn hintNear(&self, si: i32) -> i32 {
        for v in [
            self.mesh.segments[si as usize].v0,
            self.mesh.segments[si as usize].v1,
        ] {
            if v < 0 || v >= self.vertTri.len() as i32 {
                continue;
            }
            let ti = self.vertTri[v as usize];
            if ti >= 0
                && ti < self.mesh.triangles.len() as i32
                && self.mesh.triangles[ti as usize].v[0] >= 0
            {
                return ti;
            }
        }
        -1
    }

    fn updateSegBounds(&mut self, si: i32) {
        let si = si as usize;
        if self.segBounds.len() <= si {
            self.segBounds.resize(si + 1, SegBounds::default());
        }
        let s = self.mesh.segments[si].clone();
        if s.no_split {
            self.segBounds[si].r2 = -1.0;
            return;
        }
        let sa = self.mesh.vertices[s.v0 as usize].clone();
        let sb = self.mesh.vertices[s.v1 as usize].clone();
        self.segBounds[si].cx = (sa.x + sb.x) * 0.5;
        self.segBounds[si].cy = (sa.y + sb.y) * 0.5;
        self.segBounds[si].r2 =
            ((sb.x - sa.x) * (sb.x - sa.x) + (sb.y - sa.y) * (sb.y - sa.y)) * 0.25;
    }

    fn splitFraction(&self, si: i32) -> f64 {
        if self.minAng <= 0.0 {
            return 0.5;
        }
        let seg = &self.mesh.segments[si as usize];
        let sa = &self.mesh.vertices[seg.v0 as usize];
        let sb = &self.mesh.vertices[seg.v1 as usize];
        let sx = sb.x - sa.x;
        let sy = sb.y - sa.y;
        let L2seg = sx * sx + sy * sy;
        if L2seg <= 0.0 {
            return 0.5;
        }
        let mut t = 0.5;
        let mut bestD = 1e9;
        for side in 0..2 {
            let e = if side != 0 { seg.v1 } else { seg.v0 };
            let far = if side != 0 { seg.v0 } else { seg.v1 };
            if e >= self.segAdj.len() as i32 {
                continue;
            }
            let Pe = self.mesh.vertices[e as usize].clone();
            let Pf = self.mesh.vertices[far as usize].clone();
            let dx = Pf.x - Pe.x;
            let dy = Pf.y - Pe.y;
            for &n in &self.segAdj[e as usize] {
                if n == far {
                    continue;
                }
                let Pn = &self.mesh.vertices[n as usize];
                let ox = Pn.x - Pe.x;
                let oy = Pn.y - Pe.y;
                let r2 = ox * ox + oy * oy;
                if r2 <= 0.0 {
                    continue;
                }
                let dot = dx * ox + dy * oy;
                let co = dot / (L2seg * r2).sqrt();
                if co > self.cosMinAng {
                    continue;
                }
                if co < 1.0 - 2.0 * self.cosMinAng * self.cosMinAng {
                    continue;
                }
                {
                    let mut rho = 0.5 * (L2seg / r2).sqrt();
                    while rho < 0.70710678118654752 {
                        rho *= 2.0;
                    }
                    while rho >= 1.4142135623730951 {
                        rho *= 0.5;
                    }
                    let c2 = 1.0 + rho * rho - 2.0 * rho * co;
                    if c2 > 0.0 {
                        let c = c2.sqrt();
                        let cosA = (1.0 + c2 - rho * rho) / (2.0 * c);
                        let cosB = (rho * rho + c2 - 1.0) / (2.0 * rho * c);
                        if co <= self.cosMinAng && cosA <= self.cosMinAng && cosB <= self.cosMinAng
                        {
                            continue;
                        }
                    }
                }
                let f = (r2 / L2seg).sqrt();
                for cand in [0.5 * f, f, 2.0 * f] {
                    if cand < 1.0 / 3.0 || cand > 2.0 / 3.0 {
                        continue;
                    }
                    let d = (cand - 0.5).abs();
                    if d < bestD {
                        bestD = d;
                        t = if side != 0 { 1.0 - cand } else { cand };
                    }
                }
            }
        }
        t
    }

    fn splitSegmentCore(
        &mut self,
        si: i32,
        outAffected: &mut Vec<i32>,
        hintTri: i32,
        tFrac: f64,
    ) -> i32 {
        let seg = self.mesh.segments[si as usize].clone();
        let sa = self.mesh.vertices[seg.v0 as usize].clone();
        let sb = self.mesh.vertices[seg.v1 as usize].clone();
        let t = if tFrac > 0.0 && tFrac < 1.0 {
            tFrac
        } else {
            self.splitFraction(si)
        };
        let mx = sa.x + (sb.x - sa.x) * t;
        let my = sa.y + (sb.y - sa.y) * t;
        let midLfs = seg.lfs;
        let mid = Point {
            x: mx,
            y: my,
            id: self.mesh.vertices.len() as i32,
            marker: seg.marker,
            attribs: vec![],
            lfs: midLfs,
        };
        let ek = edgeKey(seg.v0, seg.v1);
        self.constrainedEdges.remove(&ek);
        self.edgeToSeg.remove(&ek);
        self.gridRemoveSeg(si);

        let mut midIdx = insertPointLawson(
            self.mesh,
            &mid,
            hintTri,
            &self.constrainedEdges,
            outAffected,
            None,
            0.0,
            self.state,
        );
        if midIdx < 0 {
            let mut edgeTri = -1;
            for ti in 0..self.mesh.triangles.len() as i32 {
                if edgeTri >= 0 {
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
                        edgeTri = ti;
                        break;
                    }
                }
            }
            if edgeTri >= 0 && edgeTri != hintTri {
                midIdx = insertPointLawson(
                    self.mesh,
                    &mid,
                    edgeTri,
                    &self.constrainedEdges,
                    outAffected,
                    None,
                    0.0,
                    self.state,
                );
            }
        }
        if midIdx < 0 {
            self.constrainedEdges.insert(ek);
            self.edgeToSeg.insert(ek, si);
            self.gridAddSeg(si);
            return -1;
        }
        self.steinerCount += 1;
        self.noteTris(outAffected);
        self.shellApex.resize(self.mesh.vertices.len(), -1);
        {
            let a0 = if seg.v0 < self.nInputVerts {
                seg.v0
            } else {
                self.shellApex[seg.v0 as usize]
            };
            let a1 = if seg.v1 < self.nInputVerts {
                seg.v1
            } else {
                self.shellApex[seg.v1 as usize]
            };
            if a0 >= 0 && self.acuteApices.contains(&a0) {
                self.shellApex[midIdx as usize] = a0;
            } else if a1 >= 0 && self.acuteApices.contains(&a1) {
                self.shellApex[midIdx as usize] = a1;
            }
        }
        self.segAdj.resize(self.mesh.vertices.len(), vec![]);
        for nb in &mut self.segAdj[seg.v0 as usize] {
            if *nb == seg.v1 {
                *nb = midIdx;
            }
        }
        for nb in &mut self.segAdj[seg.v1 as usize] {
            if *nb == seg.v0 {
                *nb = midIdx;
            }
        }
        self.segAdj[midIdx as usize] = vec![seg.v0, seg.v1];
        let s1 = Segment {
            v0: seg.v0,
            v1: midIdx,
            marker: seg.marker,
            lfs: seg.lfs,
            pbc_type: seg.pbc_type,
            no_split: seg.no_split,
            pbc_side: seg.pbc_side,
            pbc_partner: seg.pbc_partner,
        };
        let s2 = Segment {
            v0: midIdx,
            v1: seg.v1,
            marker: seg.marker,
            lfs: seg.lfs,
            pbc_type: seg.pbc_type,
            no_split: seg.no_split,
            pbc_side: seg.pbc_side,
            pbc_partner: seg.pbc_partner,
        };
        self.mesh.segments[si as usize] = s1.clone();
        let newSi = self.mesh.segments.len() as i32;
        self.mesh.segments.push(s2.clone());
        if self.segSide.len() <= newSi as usize {
            self.segSide.resize(newSi as usize + 1, 0);
        }
        self.segSide[newSi as usize] = self.segSide[si as usize];
        self.constrainedEdges.insert(edgeKey(s1.v0, s1.v1));
        self.constrainedEdges.insert(edgeKey(s2.v0, s2.v1));
        self.edgeToSeg.insert(edgeKey(s1.v0, s1.v1), si);
        self.edgeToSeg.insert(edgeKey(s2.v0, s2.v1), newSi);
        self.gridAddSeg(si);
        self.gridAddSeg(newSi);
        self.updateSegBounds(si);
        self.updateSegBounds(newSi);
        midIdx
    }

    fn splitSegment(&mut self, si: i32, outAffected: &mut Vec<i32>, hintTri: i32) -> bool {
        let seg = self.mesh.segments[si as usize].clone();
        let tUsed = self.splitFraction(si);
        let midIdx = self.splitSegmentCore(si, outAffected, hintTri, tUsed);
        if midIdx < 0 {
            return false;
        }
        if seg.pbc_type >= 0 && seg.pbc_partner >= 0 {
            let partnerSi = seg.pbc_partner;
            let newSi = self.mesh.segments.len() as i32 - 1;
            let mut partnerAffected = vec![];
            let partnerHint = self.hintNear(partnerSi);
            let partnerMid =
                self.splitSegmentCore(partnerSi, &mut partnerAffected, partnerHint, 1.0 - tUsed);
            if partnerMid >= 0 {
                let pNewSi = self.mesh.segments.len() as i32 - 1;
                self.mesh.segments[si as usize].pbc_partner = pNewSi;
                self.mesh.segments[pNewSi as usize].pbc_partner = si;
                self.mesh.segments[newSi as usize].pbc_partner = partnerSi;
                self.mesh.segments[partnerSi as usize].pbc_partner = newSi;
                self.mesh.pbc_twin.insert(midIdx, partnerMid);
                self.mesh.pbc_twin.insert(partnerMid, midIdx);
                self.mesh.pbc_node_type.insert(midIdx, seg.pbc_type);
                self.mesh.pbc_node_type.insert(partnerMid, seg.pbc_type);
                outAffected.extend(partnerAffected);
            }
        }
        true
    }

    fn findEncroached(&self, px: f64, py: f64) -> i32 {
        let mut best = -1;
        let X = self.quant(px, self.ibx0);
        let Y = self.quant(py, self.iby0);
        for &sft in &self.activeLevels {
            let L = &self.levels[sft as usize];
            let x0 = (if X > L.quarter { X - L.quarter } else { 0 }) >> sft;
            let mut x1 = (X + L.quarter) >> sft;
            let y0 = (if Y > L.quarter { Y - L.quarter } else { 0 }) >> sft;
            let mut y1 = (Y + L.quarter) >> sft;
            if x1 >= L.nx {
                x1 = L.nx - 1;
            }
            if y1 >= L.ny {
                y1 = L.ny - 1;
            }
            for ix in x0..=x1 {
                for iy in y0..=y1 {
                    let mut si = if L.dense {
                        L.head[(ix * L.ny + iy) as usize]
                    } else {
                        let key = SegCellKey::from_parts(ix, iy);
                        L.hhead.get(&key).copied().unwrap_or(-1)
                    };
                    while si >= 0 {
                        if best >= 0 && si > best {
                            si = self.segNext[si as usize];
                            continue;
                        }
                        let b = self.segBounds[si as usize];
                        let dd2 = (px - b.cx) * (px - b.cx) + (py - b.cy) * (py - b.cy);
                        if dd2 < b.r2 {
                            let side = self.segSide[si as usize];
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
                                    si = self.segNext[si as usize];
                                    continue;
                                }
                            }
                            best = si;
                        }
                        si = self.segNext[si as usize];
                    }
                }
            }
        }
        best
    }

    fn walkBlocked(&self, startTri: i32, px: f64, py: f64) -> i32 {
        let mut ti = startTri;
        for _iter in 0..self.mesh.triangles.len() as i32 {
            if ti < 0 || ti >= self.mesh.triangles.len() as i32 {
                return -2;
            }
            let t = &self.mesh.triangles[ti as usize];
            if t.v[0] < 0 {
                return -2;
            }
            let mut exitEdge = -1;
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
                    exitEdge = j as i32;
                    break;
                }
            }
            if exitEdge < 0 {
                return -1;
            }
            let va = t.v[exitEdge as usize];
            let vb = t.v[(exitEdge as usize + 1) % 3];
            if self.constrainedEdges.contains(&edgeKey(va, vb)) {
                return self.edgeToSeg.get(&edgeKey(va, vb)).copied().unwrap_or(-2);
            }
            ti = t.neighbors[exitEdge as usize];
            if ti < 0 {
                return -2;
            }
        }
        -2
    }

    fn bucketOf(&self, prio: f64) -> i32 {
        let v = -prio;
        if !(v > 0.0) {
            return 0;
        }
        let L = 0.5 * v.log2();
        let b = cppIntCast((BUCKETS_PER_OCTAVE * L).floor()) + NBUCK / 2;
        if b < 0 {
            0
        } else if b >= NBUCK {
            NBUCK - 1
        } else {
            b
        }
    }

    fn pqpush(&mut self, item: PQItem) {
        let b = self.bucketOf(item.0);
        self.buckets[b as usize].push(item);
        self.nQ += 1;
        if b < self.curB {
            self.curB = b;
        }
    }

    fn pqpop(&mut self) -> PQItem {
        while self.curB < NBUCK && self.buckets[self.curB as usize].is_empty() {
            self.curB += 1;
        }
        let item = self.buckets[self.curB as usize]
            .pop()
            .expect("nonempty PQ bucket");
        self.nQ -= 1;
        item
    }

    fn run(&mut self) -> Result<(), TangleError> {
        let nv = self.mesh.vertices.len() as i32;
        let nt = self.mesh.triangles.len() as i32;
        let mut v2t = vec![vec![]; nv as usize];
        for i in 0..nt {
            let t = &self.mesh.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                v2t[t.v[j] as usize].push(i);
            }
        }

        let bbDiag;
        {
            let mut xmin = 1e30;
            let mut xmax = -1e30;
            let mut ymin = 1e30;
            let mut ymax = -1e30;
            for vi in 0..nv {
                xmin = cppMin(xmin, self.mesh.vertices[vi as usize].x);
                xmax = cppMax(xmax, self.mesh.vertices[vi as usize].x);
                ymin = cppMin(ymin, self.mesh.vertices[vi as usize].y);
                ymax = cppMax(ymax, self.mesh.vertices[vi as usize].y);
            }
            bbDiag = ((xmax - xmin) * (xmax - xmin) + (ymax - ymin) * (ymax - ymin)).sqrt();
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
            let area = triArea(p0, p1, p2);
            let e0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
            let e1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
            let e2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
            let mut R = if area > 0.0 {
                e0 * e1 * e2 / (4.0 * area)
            } else {
                0.0
            };
            if R > 0.0 {
                R = cppMin(R, bbDiag);
                for j in 0..3 {
                    lfs[t.v[j] as usize] = cppMin(lfs[t.v[j] as usize], R);
                }
            }
        }
        for vi in 0..nv as usize {
            if self.mesh.vertices[vi].lfs > 0.0 {
                lfs[vi] = cppMin(lfs[vi], self.mesh.vertices[vi].lfs);
            }
        }

        let mut bgSize = vec![1e30; nv as usize];
        for vi in 0..nv as usize {
            let mut amax = self.globalMaxA;
            if self.useRegionArea {
                for &ti in &v2t[vi] {
                    let t = &self.mesh.triangles[ti as usize];
                    if t.v[0] < 0 {
                        continue;
                    }
                    if t.region_max_area > 0.0 {
                        amax = if amax > 0.0 {
                            cppMin(amax, t.region_max_area)
                        } else {
                            t.region_max_area
                        };
                    }
                }
            }
            if amax > 0.0 {
                bgSize[vi] = (4.0 * amax / 3.0f64.sqrt()).sqrt();
            }
            let mut incR = vec![];
            for &ti in &v2t[vi] {
                let t = &self.mesh.triangles[ti as usize];
                if t.v[0] < 0 {
                    continue;
                }
                let p0 = &self.mesh.vertices[t.v[0] as usize];
                let p1 = &self.mesh.vertices[t.v[1] as usize];
                let p2 = &self.mesh.vertices[t.v[2] as usize];
                let a2 = triArea(p0, p1, p2);
                let ee0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
                let ee1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
                let ee2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
                let R2 = if a2 > 0.0 {
                    ee0 * ee1 * ee2 / (4.0 * a2)
                } else {
                    0.0
                };
                if R2 > 0.0 {
                    incR.push(cppMin(R2, bbDiag));
                }
            }
            if !incR.is_empty() {
                cppSortBy(&mut incR, |a, b| a < b);
                let medR = incR[incR.len() / 2];
                bgSize[vi] = cppMin(bgSize[vi], medR);
            }
        }

        let alpha = 3.0f64.sqrt() / 4.0;
        let piOverAlpha = std::f64::consts::PI / alpha;
        let cosMinAngle = (self.minAng * std::f64::consts::PI / 180.0).cos();
        let mut estBackground = 0.0;
        let mut nCDT = 0;
        let mut nBadCDT = 0;
        let mut totalArea = 0.0;
        for i in 0..nt {
            let t = &self.mesh.triangles[i as usize];
            if t.v[0] < 0 {
                continue;
            }
            nCDT += 1;
            let area = triArea(
                &self.mesh.vertices[t.v[0] as usize],
                &self.mesh.vertices[t.v[1] as usize],
                &self.mesh.vertices[t.v[2] as usize],
            );
            totalArea += area;
            let H =
                (bgSize[t.v[0] as usize] + bgSize[t.v[1] as usize] + bgSize[t.v[2] as usize]) / 3.0;
            let bgEst = area / (alpha * H * H);
            let p0 = &self.mesh.vertices[t.v[0] as usize];
            let p1 = &self.mesh.vertices[t.v[1] as usize];
            let p2 = &self.mesh.vertices[t.v[2] as usize];
            let e0 = ((p1.x - p2.x) * (p1.x - p2.x) + (p1.y - p2.y) * (p1.y - p2.y)).sqrt();
            let e1 = ((p0.x - p2.x) * (p0.x - p2.x) + (p0.y - p2.y) * (p0.y - p2.y)).sqrt();
            let e2 = ((p0.x - p1.x) * (p0.x - p1.x) + (p0.y - p1.y) * (p0.y - p1.y)).sqrt();
            let cosA0 = (e1 * e1 + e2 * e2 - e0 * e0) / (2.0 * e1 * e2 + 1e-30);
            let cosA1 = (e0 * e0 + e2 * e2 - e1 * e1) / (2.0 * e0 * e2 + 1e-30);
            let cosA2 = (e0 * e0 + e1 * e1 - e2 * e2) / (2.0 * e0 * e1 + 1e-30);
            let cosMax = cppMax(cppMax(cosA0, cosA1), cosA2);
            let isBad = cosMax > cosMinAngle;
            if isBad {
                nBadCDT += 1;
            }
            if isBad && bgEst > 6.0 {
                estBackground += bgEst * 1.7;
            } else {
                estBackground += cppMax(bgEst, 6.0);
            }
        }

        let mut estSeeds = 0.0;
        let mut nSeeds = 0;
        for vi in 0..nv as usize {
            let h = lfs[vi];
            let H = bgSize[vi];
            if h >= 1e29 || h >= H * 0.5 {
                continue;
            }
            nSeeds += 1;
            let ratio = H / h;
            let logR = ratio.ln();
            let mut seedContrib = piOverAlpha * (1.0 + 2.0 * logR) * cppMax(1.0, logR);
            seedContrib -= piOverAlpha;
            if seedContrib > 0.0 {
                estSeeds += seedContrib;
            }
        }

        let mut estSegLfs = 0.0;
        for s in &self.mesh.segments {
            if s.lfs <= 0.0 {
                continue;
            }
            let Ldx = self.mesh.vertices[s.v1 as usize].x - self.mesh.vertices[s.v0 as usize].x;
            let Ldy = self.mesh.vertices[s.v1 as usize].y - self.mesh.vertices[s.v0 as usize].y;
            let L = (Ldx * Ldx + Ldy * Ldy).sqrt();
            estSegLfs += 6.0 * L / (alpha * s.lfs);
        }

        let mut estGaps = 0.0;
        {
            let mut segSet = HashSet::new();
            let mut segNb = vec![vec![]; nv as usize];
            for sg in &self.mesh.segments {
                if sg.v0 < 0 || sg.v1 < 0 || sg.v0 >= nv || sg.v1 >= nv {
                    continue;
                }
                segSet.insert(edgeKey(sg.v0, sg.v1));
                segNb[sg.v0 as usize].push(sg.v1);
                segNb[sg.v1 as usize].push(sg.v0);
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
                    if segNb[vp as usize].is_empty() || !segSet.contains(&edgeKey(va, vb)) {
                        continue;
                    }
                    let A = self.mesh.vertices[va as usize].clone();
                    let B = self.mesh.vertices[vb as usize].clone();
                    let P = self.mesh.vertices[vp as usize].clone();
                    let L = ((B.x - A.x) * (B.x - A.x) + (B.y - A.y) * (B.y - A.y)).sqrt();
                    if !(L > 0.0) {
                        continue;
                    }
                    let sx = [A.x, 0.5 * (A.x + B.x), B.x];
                    let sy = [A.y, 0.5 * (A.y + B.y), B.y];
                    let mut dFar = 0.0;
                    for k in 0..3 {
                        let mut dNear = 1e300;
                        for &q in &segNb[vp as usize] {
                            dNear = cppMin(
                                dNear,
                                distToSeg(sx[k], sy[k], &P, &self.mesh.vertices[q as usize]),
                            );
                        }
                        dFar = cppMax(dFar, dNear);
                    }
                    if dFar > 0.0 && dFar < 0.5 * L {
                        estGaps += 2.0 * L / dFar;
                    }
                }
            }
        }

        let estTotalTris = estBackground + estSeeds + estSegLfs;
        self.maxSteiner = cppIntCast(cppMin(
            2.0e9,
            cppMax(10000.0, (estTotalTris + estGaps) * 5.0),
        ));
        if !self.opts.quiet {
            eprintln!(
                "  CDT: {} tris ({} bad), area={}, seeds: {}",
                nCDT, nBadCDT, totalArea, nSeeds
            );
            eprint!("  Est triangles: {}", cppIntCast(estTotalTris));
            if estGaps > 0.0 {
                eprint!(" + {} for thin gaps", estGaps as i64);
            }
            eprintln!(", Steiner limit: {}", self.maxSteiner);
        }
        self.steinerCount = 0;

        {
            let estCap = cppMin(estTotalTris, self.maxSteiner as f64);
            if estCap > 0.0 {
                self.mesh.triangles.reserve((estCap * 1.3) as usize + 64);
                self.mesh.vertices.reserve((estCap * 0.7) as usize + 64);
            }
        }

        self.acuteApices = HashSet::new();
        self.shellApex = vec![-1; self.mesh.vertices.len()];
        for v in &self.mesh.vertices {
            self.ibx0 = cppMin(self.ibx0, v.x);
            self.ibx1 = cppMax(self.ibx1, v.x);
            self.iby0 = cppMin(self.iby0, v.y);
            self.iby1 = cppMax(self.iby1, v.y);
        }
        let qext = cppMax(self.ibx1 - self.ibx0, self.iby1 - self.iby0);
        self.qscale = if qext > 0.0 { QMAX / qext } else { 1.0 };
        self.qXmax = self.quant(self.ibx1, self.ibx0);
        self.qYmax = self.quant(self.iby1, self.iby0);
        let initialSegs = self.mesh.segments.len() as i32;
        for si in 0..initialSegs {
            self.gridAddSeg(si);
        }

        self.vertTri = vec![-1; self.mesh.vertices.len()];
        for ti in 0..self.mesh.triangles.len() as i32 {
            let tr = &self.mesh.triangles[ti as usize];
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                self.vertTri[tr.v[j] as usize] = ti;
            }
        }
        let initialSegs = self.mesh.segments.len() as i32;
        for si in 0..initialSegs {
            self.updateSegBounds(si);
        }
        self.edgeToSeg = HashMap::new();
        for si in 0..self.mesh.segments.len() as i32 {
            let s = &self.mesh.segments[si as usize];
            self.edgeToSeg.insert(edgeKey(s.v0, s.v1), si);
        }
        self.segSide = vec![0; self.mesh.segments.len()];
        for ti in 0..self.mesh.triangles.len() {
            let tr = self.mesh.triangles[ti].clone();
            if tr.v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                let a = tr.v[j];
                let b = tr.v[(j + 1) % 3];
                if let Some(&si) = self.edgeToSeg.get(&edgeKey(a, b)) {
                    self.segSide[si as usize] |= if self.mesh.segments[si as usize].v0 == a {
                        1
                    } else {
                        2
                    };
                }
            }
        }
        self.segAdj = vec![vec![]; self.mesh.vertices.len()];
        for s in &self.mesh.segments {
            self.segAdj[s.v0 as usize].push(s.v1);
            self.segAdj[s.v1 as usize].push(s.v0);
        }

        {
            let mut vertSegs: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            for si in 0..self.mesh.segments.len() as i32 {
                let s = &self.mesh.segments[si as usize];
                vertSegs.entry(s.v0).or_default().push(si);
                vertSegs.entry(s.v1).or_default().push(si);
            }
            for (&vi, slist) in &vertSegs {
                if vi >= self.nInputVerts || slist.len() < 2 {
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
                            self.acuteApices.insert(vi);
                        }
                    }
                }
            }
        }

        let offconst = if self.minAng > 0.0 {
            0.475
                * ((1.0 + (self.minAng * std::f64::consts::PI / 180.0).cos())
                    / (1.0 - (self.minAng * std::f64::consts::PI / 180.0).cos()))
                .sqrt()
        } else {
            0.0
        };

        for i in 0..self.mesh.triangles.len() as i32 {
            let mr = triMetric(
                self.mesh,
                i,
                self.minAng,
                self.globalMaxA,
                self.useRegionArea,
                self.cosMinAng,
                self.state,
            );
            if mr.metric > 0.0 {
                let generation = self.mesh.triangles[i as usize].generation;
                self.pqpush((prioKey(&mr), i, generation, 0));
            }
        }

        let mut affected: Vec<i32> = vec![];
        let mut toCheck: Vec<i32> = vec![];
        let mut segAff: Vec<i32> = vec![];
        let mut flipBuf: Vec<(i32, i32)> = vec![];
        let mut dbgEncroach = 0;
        let mut dbgInsert = 0;
        let mut dbgSkip = 0;
        let mut dbgFail = 0;

        'refine: while self.nQ > 0 && self.steinerCount < self.maxSteiner {
            let (_metric, badIdx, r#gen, retry) = self.pqpop();
            if badIdx >= self.mesh.triangles.len() as i32 {
                continue;
            }
            let bt = self.mesh.triangles[badIdx as usize].clone();
            if bt.v[0] < 0 {
                continue;
            }
            if bt.generation != r#gen {
                continue;
            }
            let tmr = triMetric(
                self.mesh,
                badIdx,
                self.minAng,
                self.globalMaxA,
                self.useRegionArea,
                self.cosMinAng,
                self.state,
            );
            if tmr.metric <= 0.0 {
                continue;
            }
            let angViol = tmr.angViol;
            let areaViol = tmr.areaViol;
            let a = self.mesh.vertices[bt.v[0] as usize].clone();
            let b = self.mesh.vertices[bt.v[1] as usize].clone();
            let c = self.mesh.vertices[bt.v[2] as usize].clone();

            if angViol && !areaViol {
                let la2 = tmr.la2;
                let lb2 = tmr.lb2;
                let lc2 = tmr.lc2;
                let mut minV = 0;
                if lb2 < la2 && lb2 < lc2 {
                    minV = 1;
                } else if lc2 < la2 {
                    minV = 2;
                }
                let va = bt.v[minV];
                let vb = bt.v[(minV + 1) % 3];
                let vc = bt.v[(minV + 2) % 3];
                if self.constrainedEdges.contains(&edgeKey(va, vb))
                    && self.constrainedEdges.contains(&edgeKey(va, vc))
                {
                    dbgSkip += 1;
                    continue;
                }
                if va < self.shellApex.len() as i32 && self.shellApex[va as usize] >= 0 {
                    if self.constrainedEdges.contains(&edgeKey(va, vb))
                        || self.constrainedEdges.contains(&edgeKey(va, vc))
                    {
                        dbgSkip += 1;
                        continue;
                    }
                }
            }

            let (mut tcx, mut tcy);
            if angViol {
                let xdo = b.x - a.x;
                let ydo = b.y - a.y;
                let xao = c.x - a.x;
                let yao = c.y - a.y;
                let D = 2.0 * (xdo * yao - ydo * xao);
                let Dmag = (xdo * yao).abs() + (ydo * xao).abs();
                if D.abs() < 1e-12 * Dmag || Dmag == 0.0 {
                    tcx = (a.x + b.x + c.x) / 3.0;
                    tcy = (a.y + b.y + c.y) / 3.0;
                } else {
                    let dodist = tmr.lc2;
                    let aodist = tmr.lb2;
                    tcx = a.x + (yao * dodist - ydo * aodist) / D;
                    tcy = a.y + (xdo * aodist - xao * dodist) / D;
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

            let mut encSeg = self.findEncroached(tcx, tcy);
            if encSeg < 0 {
                let blk = self.walkBlocked(badIdx, tcx, tcy);
                if blk == -2 {
                    dbgFail += 1;
                    continue;
                }
                if blk >= 0 {
                    if self.mesh.segments[blk as usize].no_split {
                        dbgSkip += 1;
                        continue;
                    }
                    encSeg = blk;
                }
            }
            if encSeg >= 0
                && self.opts.no_steiner
                && self.mesh.segments[encSeg as usize].marker != Marker::ZERO
            {
                continue;
            }
            if encSeg >= 0 {
                segAff.clear();
                if self.splitSegment(encSeg, &mut segAff, badIdx) {
                    dbgEncroach += 1;
                    let mut badInSeg = false;
                    for &ti2 in &segAff {
                        if ti2 == badIdx {
                            badInSeg = true;
                            break;
                        }
                    }
                    if !badInSeg
                        && retry + 1 < REQUEUE_CAP
                        && badIdx < self.mesh.triangles.len() as i32
                        && self.mesh.triangles[badIdx as usize].v[0] >= 0
                    {
                        let mrb = triMetric(
                            self.mesh,
                            badIdx,
                            self.minAng,
                            self.globalMaxA,
                            self.useRegionArea,
                            self.cosMinAng,
                            self.state,
                        );
                        if mrb.metric > 0.0 {
                            let generation = self.mesh.triangles[badIdx as usize].generation;
                            self.pqpush((prioKey(&mrb), badIdx, generation, retry + 1));
                        }
                    }
                    for &ti2 in &segAff {
                        if ti2 >= 0
                            && ti2 < self.mesh.triangles.len() as i32
                            && self.mesh.triangles[ti2 as usize].v[0] >= 0
                        {
                            let mr2 = triMetric(
                                self.mesh,
                                ti2,
                                self.minAng,
                                self.globalMaxA,
                                self.useRegionArea,
                                self.cosMinAng,
                                self.state,
                            );
                            if mr2.metric > 0.0 {
                                let generation = self.mesh.triangles[ti2 as usize].generation;
                                self.pqpush((prioKey(&mr2), ti2, generation, 0));
                            }
                            for k in 0..3 {
                                let nb = self.mesh.triangles[ti2 as usize].neighbors[k];
                                if nb >= 0 {
                                    let mr2 = triMetric(
                                        self.mesh,
                                        nb,
                                        self.minAng,
                                        self.globalMaxA,
                                        self.useRegionArea,
                                        self.cosMinAng,
                                        self.state,
                                    );
                                    if mr2.metric > 0.0 {
                                        let generation =
                                            self.mesh.triangles[nb as usize].generation;
                                        self.pqpush((prioKey(&mr2), nb, generation, 0));
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'refine;
            }

            let minEdge2 = cppMin(tmr.la2, cppMin(tmr.lb2, tmr.lc2));
            let guardDist2 = GUARD_FACTOR * GUARD_FACTOR * minEdge2;
            let np = Point {
                x: tcx,
                y: tcy,
                id: self.mesh.vertices.len() as i32,
                marker: Marker::ZERO,
                attribs: vec![],
                lfs: -1.0,
            };
            affected.clear();
            let newPt = insertPointLawson(
                self.mesh,
                &np,
                badIdx,
                &self.constrainedEdges,
                &mut affected,
                Some(&mut flipBuf),
                guardDist2,
                self.state,
            );
            if newPt < 0 {
                dbgFail += 1;
                continue;
            }
            self.noteTris(&affected);
            self.steinerCount += 1;
            dbgInsert += 1;

            toCheck.clear();
            toCheck.extend(&affected);
            cppSortBy(&mut toCheck, |a, b| a < b);
            toCheck.dedup();
            for &ti in &toCheck {
                if ti < 0 || ti >= self.mesh.triangles.len() as i32 {
                    continue;
                }
                let mr = triMetric(
                    self.mesh,
                    ti,
                    self.minAng,
                    self.globalMaxA,
                    self.useRegionArea,
                    self.cosMinAng,
                    self.state,
                );
                if mr.metric > 0.0 {
                    let generation = self.mesh.triangles[ti as usize].generation;
                    self.pqpush((prioKey(&mr), ti, generation, 0));
                }
            }
        }

        let mut stoppedShort: Option<TangleError> = None;
        if self.steinerCount >= self.maxSteiner && self.nQ > 0 {
            let mut left = 0i64;
            for i in 0..self.mesh.triangles.len() as i32 {
                if self.mesh.triangles[i as usize].v[0] < 0 {
                    continue;
                }
                let m = triMetric(
                    self.mesh,
                    i,
                    self.minAng,
                    self.globalMaxA,
                    self.useRegionArea,
                    self.cosMinAng,
                    self.state,
                );
                if m.angViol || m.areaViol {
                    left += 1;
                }
            }
            if left > 0 {
                let error = TangleError::Mesh(format!(
                    "{QUALITY_LIMIT_REASON_PREFIX} {} added points with {} triangle(s) still below the minimum\nangle or above the area limit. The mesh would not meet the quality\nrequested, so no output is written. Check the geometry for very small\nfeatures (points or lines almost touching) that are not intended.",
                    self.maxSteiner, left
                ));
                // The C++ original prints this reason inside the refinement
                // step, before the advisory summary below (refineQuality in
                // vendor/tangle/tangle.cpp). Report it at the failure site so
                // the console order matches the oracle; the CLI boundary
                // recognizes the pre-reported reason
                // (TangleError::reported_at_source) and does not print it twice.
                reportError(&error);
                stoppedShort = Some(error);
            }
        }
        if !self.opts.quiet {
            eprintln!(
                "Quality refinement: {} Steiner points, {} segment splits, {} skipped, {} failed insertions",
                dbgInsert, dbgEncroach, dbgSkip, dbgFail
            );
        }
        match stoppedShort {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

#[doc(hidden)]
pub fn refineQuality(
    mesh: &mut Mesh,
    opts: &Options,
    nInputVerts: i32,
    state: &PipelineState,
) -> Result<(), TangleError> {
    if !opts.quality && !opts.area_limit {
        return Ok(());
    }
    Refiner::new(mesh, opts, state, nInputVerts).run()
}

fn headRef(L: &mut SegLevel, ix: i64, iy: i64) -> &mut i32 {
    if L.dense {
        return &mut L.head[(ix * L.ny + iy) as usize];
    }
    let key = SegCellKey::from_parts(ix, iy);
    L.hhead.entry(key).or_insert(-1)
}

fn distToSeg(px: f64, py: f64, a: &Point, b: &Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l2 = dx * dx + dy * dy;
    let mut t = if l2 > 0.0 {
        ((px - a.x) * dx + (py - a.y) * dy) / l2
    } else {
        0.0
    };
    t = cppMax(0.0, cppMin(1.0, t));
    let ex = px - (a.x + t * dx);
    let ey = py - (a.y + t * dy);
    (ex * ex + ey * ey).sqrt()
}

fn prioKey(mr: &TriMetricResult) -> f64 {
    let minEdge2 = cppMin(mr.la2, cppMin(mr.lb2, mr.lc2));
    -minEdge2
}
