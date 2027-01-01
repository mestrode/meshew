// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew::{in_circle, orient2d, orient2d_xy};
use meshew_float256::Float256;
use meshew_io::mesh::{Marker, Point};

const EXPECTED_ARITHMETIC_LINES: usize = 1572;
const EXPECTED_PREDICATE_LINES: usize = 1041;

fn hex_field(fields: &[&str], index: usize, line: usize) -> u64 {
    u64::from_str_radix(fields[index], 16)
        .unwrap_or_else(|_| panic!("invalid hexadecimal field at line {line}"))
}

fn double_field(fields: &[&str], index: usize, line: usize) -> f64 {
    f64::from_bits(hex_field(fields, index, line))
}

fn float_field(fields: &[&str], start: usize, line: usize) -> Float256 {
    Float256::from_parts(
        double_field(fields, start, line),
        hex_field(fields, start + 1, line),
        hex_field(fields, start + 2, line),
        hex_field(fields, start + 3, line),
    )
}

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

fn check_float(actual: Float256, expected: Float256, id: &str, op: &str, line: usize) {
    assert_eq!(
        actual.hi.to_bits(),
        expected.hi.to_bits(),
        "A vector {id} {op} hi mismatch at line {line}"
    );
    assert_eq!(
        actual.lo, expected.lo,
        "A vector {id} {op} low words mismatch at line {line}"
    );
}

fn check_double(actual: f64, expected: f64, id: &str, predicate: &str, line: usize) {
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "P vector {id} {predicate} mismatch at line {line}: actual {:016x}, expected {:016x}",
        actual.to_bits(),
        expected.to_bits()
    );
}

pub fn assert_rust_matches(text: &str) -> (usize, usize) {
    let mut arithmetic_lines = 0;
    let mut predicate_lines = 0;

    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = trimmed.split_whitespace().collect();
        match fields[0] {
            "A" => {
                assert_eq!(fields.len(), 15, "malformed A vector at line {line_number}");
                let id = fields[1];
                let op = fields[2];
                let a = float_field(&fields, 3, line_number);
                let b = float_field(&fields, 7, line_number);
                let expected = float_field(&fields, 11, line_number);
                let actual = match op {
                    "add" => a + b,
                    "sub" => a - b,
                    "mul" => a * b,
                    _ => panic!("unknown arithmetic operation {op} at line {line_number}"),
                };
                check_float(actual, expected, id, op, line_number);
                arithmetic_lines += 1;
            }
            "P" => {
                assert_eq!(fields.len(), 13, "malformed P vector at line {line_number}");
                let id = fields[1];
                let a = point(
                    double_field(&fields, 2, line_number),
                    double_field(&fields, 3, line_number),
                );
                let b = point(
                    double_field(&fields, 4, line_number),
                    double_field(&fields, 5, line_number),
                );
                let c = point(
                    double_field(&fields, 6, line_number),
                    double_field(&fields, 7, line_number),
                );
                let d = point(
                    double_field(&fields, 8, line_number),
                    double_field(&fields, 9, line_number),
                );

                let xy = orient2d_xy(a.x, a.y, b.x, b.y, c.x, c.y);
                let orientation = orient2d(&a, &b, &c);
                let circle = in_circle(&a, &b, &c, &d);
                check_double(
                    xy,
                    double_field(&fields, 10, line_number),
                    id,
                    "orient2d_xy",
                    line_number,
                );
                check_double(
                    orientation,
                    double_field(&fields, 11, line_number),
                    id,
                    "orient2d",
                    line_number,
                );
                check_double(
                    circle,
                    double_field(&fields, 12, line_number),
                    id,
                    "inCircle",
                    line_number,
                );
                predicate_lines += 1;
            }
            tag => panic!("unknown vector tag {tag} at line {line_number}"),
        }
    }

    assert_eq!(
        arithmetic_lines, EXPECTED_ARITHMETIC_LINES,
        "unexpected arithmetic vector count"
    );
    assert_eq!(
        predicate_lines, EXPECTED_PREDICATE_LINES,
        "unexpected predicate vector count"
    );
    (arithmetic_lines, predicate_lines)
}
