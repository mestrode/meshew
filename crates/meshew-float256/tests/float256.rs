// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_float256::Float256;

fn assert_parts(value: Float256, hi: f64, lo: [u64; 3]) {
    assert_eq!(value.hi.to_bits(), hi.to_bits());
    assert_eq!(value.lo, lo);
}

#[test]
fn constructors_preserve_the_cpp_representation() {
    assert_parts(Float256::new(), 0.0, [0, 0, 0]);
    assert_parts(Float256::from_double(-2.5), -2.5, [0, 0, 0]);
    assert_parts(
        Float256::from_parts(
            1.0,
            0x0123_4567_89ab_cdef,
            0x1111_2222_3333_4444,
            0x5555_6666_7777_8888,
        ),
        1.0,
        [
            0x0123_4567_89ab_cdef,
            0x1111_2222_3333_4444,
            0x5555_6666_7777_8888,
        ],
    );
    assert_parts(Float256::from(3.25), 3.25, [0, 0, 0]);
}

#[test]
fn addition_and_subtraction_match_simple_cpp_results() {
    assert_parts(Float256::from(1.0) + Float256::from(2.0), 3.0, [0, 0, 0]);
    assert_parts(Float256::from(1.0) - Float256::from(1.0), 0.0, [0, 0, 0]);
    assert_parts(-Float256::from(2.0), -2.0, [0, 0, 0]);
}

#[test]
fn zero_shortcuts_preserve_the_cpp_operand_and_sign_behavior() {
    let positive_zero = Float256::from(0.0);
    let negative_zero = Float256::from(-0.0);

    assert_parts(positive_zero + negative_zero, -0.0, [0, 0, 0]);
    assert_parts(negative_zero + positive_zero, 0.0, [0, 0, 0]);
    assert_parts(positive_zero * negative_zero, -0.0, [0, 0, 0]);
    assert_parts(negative_zero * negative_zero, 0.0, [0, 0, 0]);
}

#[test]
fn overflow_and_special_values_follow_the_cpp_pack_path() {
    let max = Float256::from(f64::MAX);
    assert_parts(max + max, f64::INFINITY, [0, 0, 0]);
    assert_parts(
        Float256::from(f64::INFINITY) + Float256::from(1.0),
        f64::INFINITY,
        [0, 0, 0],
    );
    assert_parts(
        Float256::from(f64::NEG_INFINITY) * Float256::from(2.0),
        f64::NEG_INFINITY,
        [0, 0, 0],
    );
}
