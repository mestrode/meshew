// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_io::strtod_impl::strtod;

fn check(input: &[u8], consumed: usize, bits: u64) {
    let (value, actual_consumed) = strtod(input).expect("strtod conversion");
    assert_eq!(actual_consumed, consumed, "input {input:?}");
    assert_eq!(value.to_bits(), bits, "input {input:?}");
}

#[test]
fn decimal_prefixes_match_c_strtod() {
    check(b"0x1", 3, 0x3ff0_0000_0000_0000);
    check(b"1e", 1, 0x3ff0_0000_0000_0000);
    check(b"1e+", 1, 0x3ff0_0000_0000_0000);
    check(b".5", 2, 0x3fe0_0000_0000_0000);
    check(b"1.", 2, 0x3ff0_0000_0000_0000);
    check(b"1.e2", 4, 0x4059_0000_0000_0000);
    check(b".5e2", 4, 0x4049_0000_0000_0000);
    check(b"  +.5e-2x", 8, 0x3f74_7ae1_47ae_147b);
    check(b"1e999", 5, 0x7ff0_0000_0000_0000);
    check(b"1e-999", 6, 0x0000_0000_0000_0000);
    assert!(strtod(b".").is_none());
    assert!(strtod(b" \t.").is_none());
}

#[test]
fn hexadecimal_prefixes_match_c_strtod() {
    check(b"0x1.8", 5, 0x3ff8_0000_0000_0000);
    check(b"0x1p", 3, 0x3ff0_0000_0000_0000);
    check(b"0x1p+", 3, 0x3ff0_0000_0000_0000);
    check(b"0x.8p1", 6, 0x3ff0_0000_0000_0000);
    check(b" \t-0x1.8p+2z", 11, 0xc018_0000_0000_0000);
    check(b"0x", 1, 0x0000_0000_0000_0000);
    check(b"0xg", 1, 0x0000_0000_0000_0000);
    check(b"0x0.0000000000001p-1022", 23, 0x0000_0000_0000_0001);
    check(b"0x1.fffffffffffffp1023", 22, 0x7fef_ffff_ffff_ffff);
    check(b"0x1.00000000000008p0", 20, 0x3ff0_0000_0000_0000);
    check(b"0x1.00000000000018p0", 20, 0x3ff0_0000_0000_0002);
    check(b"0x1.00000000000028p0", 20, 0x3ff0_0000_0000_0002);
    check(b"0x1p-1075", 9, 0x0000_0000_0000_0000);
    check(b"0x1.00000000000001p-1075", 24, 0x0000_0000_0000_0001);
}

#[test]
fn infinity_and_nan_match_c_strtod() {
    check(b"inf", 3, 0x7ff0_0000_0000_0000);
    check(b"infinity", 8, 0x7ff0_0000_0000_0000);
    check(b"infinite", 3, 0x7ff0_0000_0000_0000);
    check(b"-INF", 4, 0xfff0_0000_0000_0000);
    check(b"nan", 3, 0x7ff8_0000_0000_0000);
    check(b"-nan", 4, 0xfff8_0000_0000_0000);
    check(b"nan(foo)", 8, 0x7ff8_0000_0000_0000);
    check(b"nan(0x123)", 10, 0x7ff8_0000_0000_0123);
    check(b"nan()", 5, 0x7ff8_0000_0000_0000);
    check(b"nan(,)", 3, 0x7ff8_0000_0000_0000);
    check(b"+nan(123)x", 9, 0x7ff8_0000_0000_007b);
    check(b"nan(0123)", 9, 0x7ff8_0000_0000_0053);
    check(b"nan(0xffffffff)", 15, 0x7ff8_0000_ffff_ffff);
}
