// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_io::number_format::{append_defaultfloat, append_g17, append_int, flush_if_big};

fn g17(value: f64) -> String {
    let mut out = String::new();
    append_g17(&mut out, value);
    out
}

fn defaultfloat(value: f64, precision: usize) -> String {
    let mut out = String::new();
    append_defaultfloat(&mut out, value, precision);
    out
}

#[test]
fn append_int_matches_the_cpp_integer_boundaries() {
    let cases = [
        (0, "0"),
        (-1, "-1"),
        (i64::MAX, "9223372036854775807"),
        (i64::MIN, "-9223372036854775808"),
    ];
    for (value, expected) in cases {
        let mut out = String::new();
        append_int(&mut out, value);
        assert_eq!(out, expected);
    }
}

#[test]
fn append_g17_matches_live_cpp_to_chars_reference_cases() {
    let cases = [
        (0x0000_0000_0000_0000, "0"),
        (0x8000_0000_0000_0000, "-0"),
        (0x3ff0_0000_0000_0000, "1"),
        (0x3fb9_9999_9999_999a, "0.1"),
        (0x3f1a_36e2_eb1c_432d, "1e-04"),
        (0x3e7a_d7f2_9abc_af48, "1e-07"),
        (0x444b_1ae4_d6e2_ef50, "1e+21"),
        (0x7fef_ffff_ffff_ffff, "1.7976931348623157e+308"),
        (0x0010_0000_0000_0000, "2.2250738585072014e-308"),
        (0x0000_0000_0000_0001, "5e-324"),
        (0x7ff0_0000_0000_0000, "inf"),
        (0xfff0_0000_0000_0000, "-inf"),
        (0x7ff8_0000_0000_0000, "nan"),
        (0xfff8_0000_0000_0000, "-nan"),
        (0x4341_c379_37e0_8000, "1e+16"),
        (0x3eb0_c6f7_a0b5_ed8d, "1e-06"),
    ];
    for (bits, expected) in cases {
        assert_eq!(g17(f64::from_bits(bits)), expected, "bits {bits:016x}");
    }
}

#[test]
fn defaultfloat_matches_live_cpp_ostream_reference_cases() {
    let cases = [
        (0x0000_0000_0000_0000, "0", "0"),
        (0x8000_0000_0000_0000, "-0", "-0"),
        (0x3fb9_9999_9999_999a, "0.10000000000000001", "0.1"),
        (0x3f1a_36e2_eb1c_432d, "0.0001", "0.0001"),
        (0x3e7a_d7f2_9abc_af48, "9.9999999999999995e-08", "1e-07"),
        (0x444b_1ae4_d6e2_ef50, "1e+21", "1e+21"),
        (
            0x7fef_ffff_ffff_ffff,
            "1.7976931348623157e+308",
            "1.79769313486232e+308",
        ),
        (
            0x0010_0000_0000_0000,
            "2.2250738585072014e-308",
            "2.2250738585072e-308",
        ),
        (
            0x0000_0000_0000_0001,
            "4.9406564584124654e-324",
            "4.94065645841247e-324",
        ),
        (0x7ff0_0000_0000_0000, "inf", "inf"),
        (0xfff0_0000_0000_0000, "-inf", "-inf"),
        (0x7ff8_0000_0000_0000, "nan", "nan"),
        (0xfff8_0000_0000_0000, "-nan", "-nan"),
        (0x4341_c379_37e0_8000, "10000000000000000", "1e+16"),
        (0x3eb0_c6f7_a0b5_ed8d, "9.9999999999999995e-07", "1e-06"),
    ];
    for (bits, expected17, expected15) in cases {
        let value = f64::from_bits(bits);
        assert_eq!(defaultfloat(value, 17), expected17, "p17 bits {bits:016x}");
        assert_eq!(defaultfloat(value, 15), expected15, "p15 bits {bits:016x}");
    }
}

#[test]
fn flush_if_big_uses_the_cpp_one_mib_threshold() {
    let mut writer = Vec::new();
    let mut out = "x".repeat((1 << 20) - 1);
    flush_if_big(&mut writer, &mut out).unwrap();
    assert!(writer.is_empty());
    assert_eq!(out.len(), (1 << 20) - 1);

    out.push('x');
    flush_if_big(&mut writer, &mut out).unwrap();
    assert_eq!(writer.len(), 1 << 20);
    assert!(out.is_empty());
}
