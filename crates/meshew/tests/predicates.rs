// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew::{in_circle, orient2d, orient2d_xy};
use meshew_io::mesh::{Marker, Point};

fn point(x: f64, y: f64) -> Point {
    Point {
        x,
        y,
        id: 0,
        marker: Marker::ZERO,
        attribs: Vec::new(),
        lfs: -1.0,
    }
}

fn pow2(exp: i32) -> f64 {
    f64::from_bits(((exp + 1023) as u64) << 52)
}

#[test]
fn orient2d_matches_simple_sign_and_exact_zero_cases() {
    let a = point(0.0, 0.0);
    let b = point(1.0, 0.0);
    let c = point(0.0, 1.0);
    let above = point(2.0, 2.0);

    assert_eq!(orient2d(&a, &b, &c).to_bits(), 1.0_f64.to_bits());
    assert_eq!(orient2d(&a, &c, &b).to_bits(), (-1.0_f64).to_bits());
    assert_eq!(
        orient2d(&a, &b, &point(2.0, 0.0)).to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(orient2d(&a, &b, &above).to_bits(), 2.0_f64.to_bits());
    assert_eq!(
        orient2d_xy(0.0, 0.0, 1.0, 0.0, 0.0, 1.0).to_bits(),
        orient2d(&a, &b, &c).to_bits()
    );
}

#[test]
fn mixed_scale_orient2d_recreates_the_float128_failure_case() {
    // Real determinant: (x+s)(x+d) - (x+d+s)x = s*d = 2^-52.
    // The double filter sees zero; a 117-bit fallback loses s next to x.
    let s = pow2(-60);
    let x = pow2(60);
    let d = pow2(8);
    let a = point(-s, 0.0);
    let b = point(x, x);
    let c = point(x + d, x + d);

    assert_eq!(orient2d(&a, &b, &c).to_bits(), pow2(-52).to_bits());
    assert_eq!(orient2d(&a, &c, &b).to_bits(), (-pow2(-52)).to_bits());
    assert_eq!(
        orient2d_xy(a.x, a.y, b.x, b.y, c.x, c.y).to_bits(),
        pow2(-52).to_bits()
    );
}

#[test]
fn incircle_matches_inside_and_exact_cocircular_cases() {
    let a = point(0.0, 0.0);
    let b = point(1.0, 0.0);
    let c = point(0.0, 1.0);

    assert!(in_circle(&a, &b, &c, &point(0.1, 0.1)) > 0.0);
    assert_eq!(
        in_circle(&a, &b, &c, &point(1.0, 1.0)).to_bits(),
        0.0_f64.to_bits()
    );
}
