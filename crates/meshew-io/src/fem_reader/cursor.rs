// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The FEMM reader's line cursor and number/text parsing helpers.
#![allow(clippy::manual_ignore_case_cmp)]

use crate::strtod_impl::strtod;

pub fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    if s.len() < prefix.len() {
        return false;
    }
    s.bytes()
        .zip(prefix.bytes())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

pub fn strip_key(line: &str) -> String {
    match line.find('=') {
        Some(equal) => line[equal + 1..].to_string(),
        None => String::new(),
    }
}

pub fn parse_nums(line: &str, out: &mut [f64], max_n: i32) -> i32 {
    let bytes = line.as_bytes();
    let mut cursor = 0_usize;
    let mut n = 0_i32;
    let limit = (max_n.max(0) as usize).min(out.len());
    while (n as usize) < limit {
        while bytes
            .get(cursor)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
        {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            break;
        }
        let Some((value, consumed)) = strtod(&bytes[cursor..]) else {
            break;
        };
        out[n as usize] = value;
        n += 1;
        cursor += consumed;
    }
    n
}

fn stream_cursor(line: &str) -> usize {
    let bytes = line.as_bytes();
    let mut cursor = 0;
    while bytes
        .get(cursor)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
    {
        cursor += 1;
    }
    cursor
}

// istringstream uses num_get rather than strtod for header fields. In the C
// locale it accepts decimal integers only, clamps overflow, and stores zero on
// a conversion failure. An empty stream fails before num_get and leaves the
// destination unchanged, represented by None here.
pub(super) fn parse_int(line: &str) -> Option<i32> {
    let bytes = line.as_bytes();
    let start = stream_cursor(line);
    let mut cursor = start;
    if cursor >= bytes.len() {
        return None;
    }
    if matches!(bytes[cursor], b'-' | b'+') {
        cursor += 1;
    }
    let first_digit = cursor;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == first_digit {
        return Some(0);
    }
    let Some((value, _)) = strtod(&bytes[start..cursor]) else {
        return Some(0);
    };
    if value <= -2_147_483_648.0 {
        Some(i32::MIN)
    } else if value >= 2_147_483_648.0 {
        Some(i32::MAX)
    } else {
        Some(value as i32)
    }
}

// libstdc++'s C-locale num_get double path shares strtod's decimal rounding,
// but rejects inf/nan, stops a hexadecimal-looking input after its leading
// zeroes, and clamps decimal overflow to DBL_MAX while setting failbit.
pub(super) fn parse_double(line: &str) -> Option<f64> {
    let bytes = line.as_bytes();
    let start = stream_cursor(line);
    if start >= bytes.len() {
        return None;
    }
    let mut cursor = start;
    if matches!(bytes[cursor], b'-' | b'+') {
        cursor += 1;
    }
    if cursor >= bytes.len() || bytes[cursor].is_ascii_alphabetic() {
        return Some(0.0);
    }
    let mut zeroes = cursor;
    while bytes.get(zeroes) == Some(&b'0') {
        zeroes += 1;
    }
    if zeroes > cursor && matches!(bytes.get(zeroes), Some(b'x' | b'X')) {
        return strtod(&bytes[start..zeroes])
            .map(|(value, _)| value)
            .or(Some(0.0));
    }
    match strtod(&bytes[start..]) {
        Some((value, _)) if value == f64::INFINITY => Some(f64::MAX),
        Some((value, _)) if value == f64::NEG_INFINITY => Some(-f64::MAX),
        Some((value, _)) => Some(value),
        None => Some(0.0),
    }
}

pub(super) struct LineCursor {
    pub(super) data: Vec<u8>,
    pub(super) pos: usize,
}

impl LineCursor {
    pub(super) fn getline(&mut self) -> Option<String> {
        if self.pos >= self.data.len() {
            return None;
        }
        let start = self.pos;
        while self.data.get(self.pos).is_some_and(|byte| *byte != b'\n') {
            self.pos += 1;
        }
        let end = self.pos;
        if self.pos < self.data.len() {
            self.pos += 1;
        }
        Some(String::from_utf8_lossy(&self.data[start..end]).into_owned())
    }
}
