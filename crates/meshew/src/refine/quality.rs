// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use super::Refiner;
use crate::cpp_sort::cpp_sort_by;
use crate::insertion::insert_point_lawson;
use crate::metric::{TriMetricResult, tri_metric};
use meshew_io::console::LineEvent;
use meshew_io::mesh::{Marker, Point, TangleError, cpp_int_cast, cpp_min};
use meshew_io::topology::edge_key;

pub(super) const NBUCK: i32 = 2048;
const BUCKETS_PER_OCTAVE: f64 = 16.0;
const REQUEUE_CAP: i32 = 4;
const GUARD_FACTOR: f64 = 0.5;

pub(super) type PQItem = (f64, i32, i32, i32);

impl<'a> Refiner<'a> {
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
        self.queue.buckets[b as usize].push(item);
        self.queue.n_q += 1;
        if b < self.queue.cur_b {
            self.queue.cur_b = b;
        }
    }

    fn pqpop(&mut self) -> PQItem {
        while self.queue.cur_b < NBUCK && self.queue.buckets[self.queue.cur_b as usize].is_empty() {
            self.queue.cur_b += 1;
        }
        let item = self.queue.buckets[self.queue.cur_b as usize]
            .pop()
            .expect("nonempty PQ bucket");
        self.queue.n_q -= 1;
        item
    }

    pub(super) fn quality_pass(&mut self) -> (i32, i32, i32, i32) {
        let offconst = if self.quality.min_ang > 0.0 {
            0.475
                * ((1.0 + (self.quality.min_ang * std::f64::consts::PI / 180.0).cos())
                    / (1.0 - (self.quality.min_ang * std::f64::consts::PI / 180.0).cos()))
                .sqrt()
        } else {
            0.0
        };

        for i in 0..self.mesh.triangles.len() as i32 {
            let mr = tri_metric(
                self.mesh,
                i,
                self.quality.min_ang,
                self.quality.global_max_a,
                self.quality.use_region_area,
                self.quality.cos_min_ang,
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

        'refine: while self.queue.n_q > 0 && self.steiner.steiner_count < self.steiner.max_steiner {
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
                self.quality.min_ang,
                self.quality.global_max_a,
                self.quality.use_region_area,
                self.quality.cos_min_ang,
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
                if self.encroach.constrained_edges.contains(&edge_key(va, vb))
                    && self.encroach.constrained_edges.contains(&edge_key(va, vc))
                {
                    dbg_skip += 1;
                    continue;
                }
                if va < self.encroach.shell_apex.len() as i32
                    && self.encroach.shell_apex[va as usize] >= 0
                {
                    if self.encroach.constrained_edges.contains(&edge_key(va, vb))
                        || self.encroach.constrained_edges.contains(&edge_key(va, vc))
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
                            self.quality.min_ang,
                            self.quality.global_max_a,
                            self.quality.use_region_area,
                            self.quality.cos_min_ang,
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
                                self.quality.min_ang,
                                self.quality.global_max_a,
                                self.quality.use_region_area,
                                self.quality.cos_min_ang,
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
                                        self.quality.min_ang,
                                        self.quality.global_max_a,
                                        self.quality.use_region_area,
                                        self.quality.cos_min_ang,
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
                &self.encroach.constrained_edges,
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
            self.steiner.steiner_count += 1;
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
                    self.quality.min_ang,
                    self.quality.global_max_a,
                    self.quality.use_region_area,
                    self.quality.cos_min_ang,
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

    pub(super) fn finish_quality_pass(
        &mut self,
        dbg_insert: i32,
        dbg_encroach: i32,
        dbg_skip: i32,
        dbg_fail: i32,
    ) -> Result<(), TangleError> {
        let mut stopped_short: Option<TangleError> = None;
        if self.steiner.steiner_count >= self.steiner.max_steiner && self.queue.n_q > 0 {
            let mut left = 0i64;
            for i in 0..self.mesh.triangles.len() as i32 {
                if self.mesh.triangles[i as usize].v[0] < 0 {
                    continue;
                }
                let m = tri_metric(
                    self.mesh,
                    i,
                    self.quality.min_ang,
                    self.quality.global_max_a,
                    self.quality.use_region_area,
                    self.quality.cos_min_ang,
                    self.state,
                );
                if m.ang_viol || m.area_viol {
                    left += 1;
                }
            }
            if left > 0 {
                let error =
                    TangleError::QualityLimit(quality_limit_reason(self.steiner.max_steiner, left));
                // The C++ original prints this reason inside the refinement
                // step, before the advisory summary below (refineQuality in
                // vendor/tangle/tangle.cpp). Emit it as a console event at
                // the failure site so the console order matches the oracle;
                // the adapters decide the destination (the cli prints it,
                // the capi triangulate path captures it into the failure
                // message). The CLI boundary recognizes the pre-reported
                // variant (TangleError::reported_at_source) and does not
                // print it twice.
                self.sink.emit(LineEvent::QualityLimitReached {
                    max_steiner: self.steiner.max_steiner,
                    left,
                });
                stopped_short = Some(error);
            }
        }
        if !self.opts.quiet {
            self.sink.emit(LineEvent::QualityRefinement {
                inserted: dbg_insert,
                splits: dbg_encroach,
                skipped: dbg_skip,
                failed: dbg_fail,
            });
        }
        match stopped_short {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// The quality-limit reason text, owned at this site like every other
/// TangleError reason (ADR 0002). The console event
/// LineEvent::QualityLimitReached renders the same bytes; the unit test
/// at the bottom pins the two against drift (issue #128).
fn quality_limit_reason(max_steiner: i32, left: i64) -> String {
    format!(
        "Error: quality refinement stopped at its limit of {} added points with {} triangle(s) still below the minimum\nangle or above the area limit. The mesh would not meet the quality\nrequested, so no output is written. Check the geometry for very small\nfeatures (points or lines almost touching) that are not intended.",
        max_steiner, left
    )
}

fn prio_key(mr: &TriMetricResult) -> f64 {
    let min_edge2 = cpp_min(mr.la2, cpp_min(mr.lb2, mr.lc2));
    -min_edge2
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshew_io::console::render_line;

    #[test]
    fn quality_limit_reason_matches_the_console_event_text() {
        // Drift pin (issue #128): the vendor prints one text that both
        // the TangleError reason and the console event carry, so the two
        // must stay byte-identical.
        let event = LineEvent::QualityLimitReached {
            max_steiner: 10000,
            left: 3,
        };
        assert_eq!(quality_limit_reason(10000, 3), render_line(&event));
    }
}
