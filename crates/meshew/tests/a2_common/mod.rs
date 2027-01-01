// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_io::number_format::{append_defaultfloat, append_g17, append_int};
use meshew_io::strtod_impl::strtod;

fn hex_field(text: &str, line: usize) -> u64 {
    u64::from_str_radix(text, 16)
        .unwrap_or_else(|_| panic!("invalid hexadecimal field at line {line}"))
}

fn input_bytes(text: &str, line: usize) -> Vec<u8> {
    if text == "-" {
        return Vec::new();
    }
    assert_eq!(text.len() % 2, 0, "odd input hex at line {line}");
    text.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let digit = |byte: u8| match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                _ => panic!("invalid input hex at line {line}"),
            };
            digit(pair[0]) << 4 | digit(pair[1])
        })
        .collect()
}

fn formatted(value: f64, precision: Option<usize>) -> String {
    let mut out = String::new();
    match precision {
        Some(precision) => append_defaultfloat(&mut out, value, precision),
        None => append_g17(&mut out, value),
    }
    out
}

pub fn assert_rust_matches(text: &str) -> (usize, usize, usize) {
    let mut expected = None;
    let mut integers = 0_usize;
    let mut formats = 0_usize;
    let mut parses = 0_usize;

    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "A2" => {
                assert_eq!(fields.len(), 4, "malformed A2 header at line {line_number}");
                expected = Some((
                    fields[1].parse().expect("integer count"),
                    fields[2].parse().expect("format count"),
                    fields[3].parse().expect("parse count"),
                ));
            }
            "I" => {
                assert_eq!(fields.len(), 3, "malformed I vector at line {line_number}");
                let value = fields[1].parse::<i64>().expect("I vector value");
                let mut actual = String::new();
                append_int(&mut actual, value);
                assert_eq!(actual, fields[2], "I vector at line {line_number}");
                integers += 1;
            }
            "F" => {
                assert_eq!(fields.len(), 5, "malformed F vector at line {line_number}");
                let bits = hex_field(fields[1], line_number);
                let value = f64::from_bits(bits);
                assert_eq!(
                    formatted(value, None),
                    fields[2],
                    "to_chars vector at line {line_number}, bits {bits:016x}"
                );
                assert_eq!(
                    formatted(value, Some(17)),
                    fields[3],
                    "defaultfloat17 vector at line {line_number}, bits {bits:016x}"
                );
                assert_eq!(
                    formatted(value, Some(15)),
                    fields[4],
                    "defaultfloat15 vector at line {line_number}, bits {bits:016x}"
                );
                formats += 1;
            }
            "S" => {
                assert_eq!(fields.len(), 4, "malformed S vector at line {line_number}");
                let input = input_bytes(fields[1], line_number);
                let consumed = fields[2].parse::<usize>().expect("S consumed count");
                let expected_bits = hex_field(fields[3], line_number);
                let actual = strtod(&input);
                if consumed == 0 {
                    assert!(
                        actual.is_none(),
                        "S vector unexpectedly parsed at line {line_number}"
                    );
                } else {
                    let (value, actual_consumed) = actual
                        .unwrap_or_else(|| panic!("S vector did not parse at line {line_number}"));
                    assert_eq!(actual_consumed, consumed, "S cursor at line {line_number}");
                    assert_eq!(
                        value.to_bits(),
                        expected_bits,
                        "S value at line {line_number}, input {input:?}"
                    );
                }
                parses += 1;
            }
            tag => panic!("unknown A2 vector tag {tag} at line {line_number}"),
        }
    }

    let actual = (integers, formats, parses);
    assert_eq!(
        Some(actual),
        expected,
        "A2 vector counts differ from header"
    );
    actual
}
