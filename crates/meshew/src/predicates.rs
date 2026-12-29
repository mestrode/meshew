// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Geometric predicates transliterated from `tangle.cpp`.

// Stage 0 keeps the C++ structure; identifiers follow Rust conventions (R4).
use crate::float256_impl::Float256;
use meshew_io::mesh::Point;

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

/// Orientation on raw coordinates, with the C++ Float256 fallback.
pub fn orient2d_xy(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> f64 {
    let ab_x = bx - ax;
    let ab_y = by - ay;
    let ac_x = cx - ax;
    let ac_y = cy - ay;
    let det = ab_x * ac_y - ac_x * ab_y;

    let m = max_abs(&[ab_x, ab_y, ac_x, ac_y]);
    if det.abs() > 6.662e-16 * m * m {
        return det;
    }

    let f_ab_x = Float256::from(bx) - Float256::from(ax);
    let f_ab_y = Float256::from(by) - Float256::from(ay);
    let f_ac_x = Float256::from(cx) - Float256::from(ax);
    let f_ac_y = Float256::from(cy) - Float256::from(ay);
    let fdet = f_ab_x * f_ac_y - f_ac_x * f_ab_y;
    fdet.hi
}

/// Orientation on points, with the C++ Float256 fallback.
pub fn orient2d(a: &Point, b: &Point, c: &Point) -> f64 {
    let ax = b.x - a.x;
    let ay = b.y - a.y;
    let bx = c.x - a.x;
    let by = c.y - a.y;
    let det = ax * by - bx * ay;

    let m = max_abs(&[ax, ay, bx, by]);
    if det.abs() > 6.662e-16 * m * m {
        return det;
    }

    let f_ax = Float256::from(b.x) - Float256::from(a.x);
    let f_ay = Float256::from(b.y) - Float256::from(a.y);
    let f_bx = Float256::from(c.x) - Float256::from(a.x);
    let f_by = Float256::from(c.y) - Float256::from(a.y);
    let fdet = f_ax * f_by - f_bx * f_ay;
    fdet.hi
}

/// Point-in-circumcircle predicate with the C++ Float256 fallback.
pub fn in_circle(a: &Point, b: &Point, c: &Point, d: &Point) -> f64 {
    // 3x3 formulation: subtract d to eliminate one row.
    let ax = a.x - d.x;
    let ay = a.y - d.y;
    let bx = b.x - d.x;
    let by = b.y - d.y;
    let cx = c.x - d.x;
    let cy = c.y - d.y;
    let bs = bx * bx + by * by;
    let cs = cx * cx + cy * cy;

    let det = ax * (by * cs - cy * bs) - ay * (bx * cs - cx * bs)
        + (ax * ax + ay * ay) * (bx * cy - cx * by);

    let m = max_abs(&[ax, ay, bx, by, cx, cy]);
    if det.abs() > 1.333e-14 * m * m * m * m {
        return det;
    }

    let fax = Float256::from(a.x) - Float256::from(d.x);
    let fay = Float256::from(a.y) - Float256::from(d.y);
    let fbx = Float256::from(b.x) - Float256::from(d.x);
    let fby = Float256::from(b.y) - Float256::from(d.y);
    let fcx = Float256::from(c.x) - Float256::from(d.x);
    let fcy = Float256::from(c.y) - Float256::from(d.y);
    let fbs = fbx * fbx + fby * fby;
    let fcs = fcx * fcx + fcy * fcy;
    let fdet = fax * (fby * fcs - fcy * fbs) - fay * (fbx * fcs - fcx * fbs)
        + (fax * fax + fay * fay) * (fbx * fcy - fcx * fby);
    fdet.hi
}
