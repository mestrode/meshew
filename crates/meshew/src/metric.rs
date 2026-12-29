// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Triangle quality metric transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
// Keep the C++ literal bit-for-bit rather than shortening its decimal form.
#![allow(clippy::excessive_precision)]

use crate::geometry::{PipelineState, minAngle};
use meshew_io::mesh::{Mesh, cppMax, cppMin};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriMetricResult {
    pub metric: f64,
    pub angViol: bool,
    pub areaViol: bool,
    pub area: f64,
    pub effectiveMaxArea: f64,
    pub la2: f64,
    pub lb2: f64,
    pub lc2: f64,
    pub cross: f64,
}

#[doc(hidden)]
pub fn triMetric(
    mesh: &Mesh,
    ti: i32,
    minAng: f64,
    globalMaxA: f64,
    useRegionArea: bool,
    cosMinAng: f64,
    state: &PipelineState,
) -> TriMetricResult {
    let t = &mesh.triangles[ti as usize];
    if t.v[0] < 0 {
        return TriMetricResult {
            metric: 0.0,
            angViol: false,
            areaViol: false,
            area: 0.0,
            effectiveMaxArea: -1.0,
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

    let mut effectiveMaxArea = -1.0;
    if useRegionArea && t.region_max_area > 0.0 {
        effectiveMaxArea = t.region_max_area;
    }
    if globalMaxA > 0.0 {
        if effectiveMaxArea > 0.0 {
            effectiveMaxArea = cppMin(effectiveMaxArea, globalMaxA);
        } else {
            effectiveMaxArea = globalMaxA;
        }
    }
    for j in 0..3 {
        let vl = mesh.vertices[t.v[j] as usize].lfs;
        if vl > 0.0 {
            let sqrt3_4 = 0.43301270189221932;
            let lfsArea = sqrt3_4 * vl * vl;
            if effectiveMaxArea > 0.0 {
                effectiveMaxArea = cppMin(effectiveMaxArea, lfsArea);
            } else {
                effectiveMaxArea = lfsArea;
            }
        }
    }
    let areaViol = effectiveMaxArea > 0.0 && area > effectiveMaxArea + state.eps;

    let mut angViol = false;
    let mut maxCosRatio = 0.0;
    if minAng > 0.0 && cosMinAng > -0.5 {
        let cos2t = cosMinAng * cosMinAng;
        let mut num;
        let mut ratio;
        num = lb2 + lc2 - la2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * lb2 * lc2);
            if ratio > 1.0 {
                angViol = true;
                if ratio > maxCosRatio {
                    maxCosRatio = ratio;
                }
            }
        }
        num = la2 + lc2 - lb2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * la2 * lc2);
            if ratio > 1.0 {
                angViol = true;
                if ratio > maxCosRatio {
                    maxCosRatio = ratio;
                }
            }
        }
        num = la2 + lb2 - lc2;
        if num > 0.0 {
            ratio = num * num / (cos2t * 4.0 * la2 * lb2);
            if ratio > 1.0 {
                angViol = true;
                if ratio > maxCosRatio {
                    maxCosRatio = ratio;
                }
            }
        }
    } else if minAng > 0.0 {
        let ang = minAngle(a, b, c, state);
        angViol = ang < minAng - state.eps;
        if angViol {
            maxCosRatio = (minAng - ang) / minAng + 1.0;
        }
    }

    if !areaViol && !angViol {
        return TriMetricResult {
            metric: 0.0,
            angViol: false,
            areaViol: false,
            area,
            effectiveMaxArea,
            la2,
            lb2,
            lc2,
            cross,
        };
    }
    let mut metric = 0.0;
    if areaViol {
        metric = area
            / if effectiveMaxArea > 0.0 {
                effectiveMaxArea
            } else {
                1.0
            };
    }
    if angViol {
        metric = cppMax(metric, maxCosRatio);
    }
    TriMetricResult {
        metric,
        angViol,
        areaViol,
        area,
        effectiveMaxArea,
        la2,
        lb2,
        lc2,
        cross,
    }
}
