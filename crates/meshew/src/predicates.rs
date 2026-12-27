// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Geometric predicates transliterated from `tangle.cpp`.

// Stage 0 keeps the C++ local and function names for source-level diffing.
#![allow(non_snake_case)]

use crate::float256_impl::float256;

/// Point data members used by the tangle geometry pipeline.
#[derive(Clone, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub id: i32,
    pub marker: i32,
    pub attribs: Vec<f64>,
    /// Local feature size constraint; -1.0 means none.
    pub lfs: f64,
}

// Match std::max(initializer_list), including its NaN comparison behavior.
fn max_abs(values: &[f64]) -> f64 {
    let mut maximum = values[0].abs();
    for &value in &values[1..] {
        let candidate = value.abs();
        if maximum < candidate {
            maximum = candidate;
        }
    }
    maximum
}

/// Orientation on raw coordinates, with the C++ float256 fallback.
pub fn orient2d_xy(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
    let Ax = bx - ax;
    let Ay = by - ay;
    let Bx = cx - ax;
    let By = cy - ay;
    let det = Ax * By - Bx * Ay;

    let M = max_abs(&[Ax, Ay, Bx, By]);
    if det.abs() > 6.662e-16 * M * M {
        return det;
    }

    let fAx = float256::from(bx) - float256::from(ax);
    let fAy = float256::from(by) - float256::from(ay);
    let fBx = float256::from(cx) - float256::from(ax);
    let fBy = float256::from(cy) - float256::from(ay);
    let fdet = fAx * fBy - fBx * fAy;
    fdet.hi
}

/// Orientation on points, with the C++ float256 fallback.
pub fn orient2d(a: &Point, b: &Point, c: &Point) -> f64 {
    let Ax = b.x - a.x;
    let Ay = b.y - a.y;
    let Bx = c.x - a.x;
    let By = c.y - a.y;
    let det = Ax * By - Bx * Ay;

    let M = max_abs(&[Ax, Ay, Bx, By]);
    if det.abs() > 6.662e-16 * M * M {
        return det;
    }

    let fAx = float256::from(b.x) - float256::from(a.x);
    let fAy = float256::from(b.y) - float256::from(a.y);
    let fBx = float256::from(c.x) - float256::from(a.x);
    let fBy = float256::from(c.y) - float256::from(a.y);
    let fdet = fAx * fBy - fBx * fAy;
    fdet.hi
}

/// Point-in-circumcircle predicate with the C++ float256 fallback.
pub fn inCircle(a: &Point, b: &Point, c: &Point, d: &Point) -> f64 {
    // 3x3 formulation: subtract d to eliminate one row.
    let Ax = a.x - d.x;
    let Ay = a.y - d.y;
    let Bx = b.x - d.x;
    let By = b.y - d.y;
    let Cx = c.x - d.x;
    let Cy = c.y - d.y;
    let Bs = Bx * Bx + By * By;
    let Cs = Cx * Cx + Cy * Cy;

    let det = Ax * (By * Cs - Cy * Bs) - Ay * (Bx * Cs - Cx * Bs)
        + (Ax * Ax + Ay * Ay) * (Bx * Cy - Cx * By);

    let M = max_abs(&[Ax, Ay, Bx, By, Cx, Cy]);
    if det.abs() > 1.333e-14 * M * M * M * M {
        return det;
    }

    let fax = float256::from(a.x) - float256::from(d.x);
    let fay = float256::from(a.y) - float256::from(d.y);
    let fbx = float256::from(b.x) - float256::from(d.x);
    let fby = float256::from(b.y) - float256::from(d.y);
    let fcx = float256::from(c.x) - float256::from(d.x);
    let fcy = float256::from(c.y) - float256::from(d.y);
    let fbs = fbx * fbx + fby * fby;
    let fcs = fcx * fcx + fcy * fcy;
    let fdet = fax * (fby * fcs - fcy * fbs) - fay * (fbx * fcs - fcx * fbs)
        + (fax * fax + fay * fay) * (fbx * fcy - fcx * fby);
    fdet.hi
}
