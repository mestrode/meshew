// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use std::collections::HashSet;

use super::Refiner;
use crate::cpp_sort::cpp_sort_by;
use crate::geometry::tri_area;
use crate::v2t::V2t;
use meshew_io::mesh::{Point, cpp_int_cast, cpp_max, cpp_min};
use meshew_io::number_format::defaultfloat6;
use meshew_io::topology::edge_key;

impl<'a> Refiner<'a> {
    pub(super) fn compute_lfs(&mut self, nv: i32, nt: i32) -> (Vec<f64>, Vec<f64>) {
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
            let mut amax = self.quality.global_max_a;
            if self.quality.use_region_area {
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

    pub(super) fn estimate_steiner_cap(&mut self, nv: i32, nt: i32, lfs: &[f64], bg_size: &[f64]) {
        let alpha = 3.0f64.sqrt() / 4.0;
        let pi_over_alpha = std::f64::consts::PI / alpha;
        let cos_min_angle = (self.quality.min_ang * std::f64::consts::PI / 180.0).cos();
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
        self.steiner.max_steiner = cpp_int_cast(cpp_min(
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
            eprintln!(", Steiner limit: {}", self.steiner.max_steiner);
        }
        self.steiner.steiner_count = 0;

        {
            let est_cap = cpp_min(est_total_tris, self.steiner.max_steiner as f64);
            if est_cap > 0.0 {
                self.mesh.triangles.reserve((est_cap * 1.3) as usize + 64);
                self.mesh.vertices.reserve((est_cap * 0.7) as usize + 64);
            }
        }
    }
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
