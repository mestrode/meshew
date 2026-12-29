// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Triangle quality metric transliterated from `tangle.cpp`.
// Keep the C++ literal bit-for-bit rather than shortening its decimal form.
#![allow(clippy::excessive_precision)]

use crate::geometry::{PipelineState, min_angle};
use meshew_io::mesh::{Mesh, cpp_max, cpp_min};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriMetricResult {
    pub metric: f64,
    pub ang_viol: bool,
    pub area_viol: bool,
    pub area: f64,
    pub effective_max_area: f64,
    pub la2: f64,
    pub lb2: f64,
    pub lc2: f64,
    pub cross: f64,
}

#[doc(hidden)]
pub fn tri_metric(
    mesh: &Mesh,
    ti: i32,
    min_ang: f64,
    global_max_a: f64,
    use_region_area: bool,
    cos_min_ang: f64,
    state: &PipelineState,
) -> TriMetricResult {
    let t = &mesh.triangles[ti as usize];
    if t.v[0] < 0 {
        return TriMetricResult {
            metric: 0.0,
            ang_viol: false,
            area_viol: false,
            area: 0.0,
            effective_max_area: -1.0,
            la2: 0.0,
            lb2: 0.0,
            lc2: 0.0,
            cross: 0.0,
        };
    }
    let a = &mesh.vertices[t.v[0] as usize];
    let b = &mesh.vertices[t.v[1] as usize];
    let c = &mesh.vertices[t.v[2] as usize];

    let la2 = (b.x - c.x) * (b.x - c.x) + (b.y - c.y) * (b.y - c.y);
    let lb2 = (a.x - c.x) * (a.x - c.x) + (a.y - c.y) * (a.y - c.y);
    let lc2 = (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y);
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let area = 0.5 * cross.abs();

    let mut effective_max_area = -1.0;
    if use_region_area && t.region_max_area > 0.0 {
        effective_max_area = t.region_max_area;
    }
    if global_max_a > 0.0 {
        if effective_max_area > 0.0 {
            effective_max_area = cpp_min(effective_max_area, global_max_a);
        } else {
            effective_max_area = global_max_a;
        }
    }
    for j in 0..3 {
        let vl = mesh.vertices[t.v[j] as usize].lfs;
        if vl > 0.0 {
            let sqrt3_4 = 0.43301270189221932;
            let lfs_area = sqrt3_4 * vl * vl;
            if effective_max_area > 0.0 {
                effective_max_area = cpp_min(effective_max_area, lfs_area);
            } else {
                effective_max_area = lfs_area;
            }
        }
    }
    let area_viol = effective_max_area > 0.0 && area > effective_max_area + state.eps;

    let mut ang_viol = false;
    let mut max_cos_ratio = 0.0;
    if min_ang > 0.0 && cos_min_ang > -0.5 {
        let cos2t = cos_min_ang * cos_min_ang;
        let mut num;
        let mut ratio;
        num = lb2 + lc2 - la2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * lb2 * lc2);
            if ratio > 1.0 {
                ang_viol = true;
                if ratio > max_cos_ratio {
                    max_cos_ratio = ratio;
                }
            }
        }
        num = la2 + lc2 - lb2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * la2 * lc2);
            if ratio > 1.0 {
                ang_viol = true;
                if ratio > max_cos_ratio {
                    max_cos_ratio = ratio;
                }
            }
        }
        num = la2 + lb2 - lc2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * la2 * lb2);
            if ratio > 1.0 {
                ang_viol = true;
                if ratio > max_cos_ratio {
                    max_cos_ratio = ratio;
                }
            }
        }
    } else if min_ang > 0.0 {
        let ang = min_angle(a, b, c, state);
        ang_viol = ang < min_ang - state.eps;
        if ang_viol {
            max_cos_ratio = (min_ang - ang) / min_ang + 1.0;
        }
    }

    if !area_viol && !ang_viol {
        return TriMetricResult {
            metric: 0.0,
            ang_viol: false,
            area_viol: false,
            area,
            effective_max_area,
            la2,
            lb2,
            lc2,
            cross,
        };
    }
    let mut metric = 0.0;
    if area_viol {
        metric = area
            / if effective_max_area > 0.0 {
                effective_max_area
            } else {
                1.0
            };
    }
    if ang_viol {
        metric = cpp_max(metric, max_cos_ratio);
    }
    TriMetricResult {
        metric,
        ang_viol,
        area_viol,
        area,
        effective_max_area,
        la2,
        lb2,
        lc2,
        cross,
    }
}
