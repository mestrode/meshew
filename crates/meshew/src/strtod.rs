// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! C-locale strtod-compatible numeric prefix parsing for the A3 readers.
//!
//! The returned byte count is the C endptr offset, including leading whitespace.
//! None means that no conversion was performed and the C endptr would equal the
//! original input pointer. Non-C locales are outside the port's parity contract.

#![allow(non_snake_case)]

fn isSpace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn hexValue(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn matchesWord(input: &[u8], pos: usize, word: &[u8]) -> bool {
    input
        .get(pos..pos + word.len())
        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(word))
}

fn parseExponent(input: &[u8], pos: usize, marker: u8) -> Option<(usize, i64)> {
    if input.get(pos) != Some(&marker)
        && input.get(pos) != Some(&marker.to_ascii_lowercase())
        && input.get(pos) != Some(&marker.to_ascii_uppercase())
    {
        return None;
    }
    let mut cursor = pos + 1;
    let negative = match input.get(cursor) {
        Some(b'-') => {
            cursor += 1;
            true
        }
        Some(b'+') => {
            cursor += 1;
            false
        }
        _ => false,
    };
    let digitStart = cursor;
    let mut value = 0_i64;
    while let Some(byte @ b'0'..=b'9') = input.get(cursor) {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(*byte - b'0'))
            .min(1_000_000);
        cursor += 1;
    }
    if cursor == digitStart {
        return None;
    }
    Some((cursor, if negative { -value } else { value }))
}

fn parseDecimal(input: &[u8], pos: usize, negative: bool) -> Option<(f64, usize)> {
    let mut cursor = pos;
    let mut digits = 0_usize;
    while input.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
        digits += 1;
    }
    if input.get(cursor) == Some(&b'.') {
        cursor += 1;
        while input.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let mantissaEnd = cursor;
    if let Some((end, _)) = parseExponent(input, cursor, b'e') {
        cursor = end;
    } else {
        cursor = mantissaEnd;
    }

    let text = std::str::from_utf8(input.get(pos..cursor)?).ok()?;
    let exponentPos = text.find(['e', 'E']).unwrap_or(text.len());
    let (mantissa, exponent) = text.split_at(exponentPos);
    let mut normalized = String::with_capacity(text.len() + 1);
    if mantissa.starts_with('.') {
        normalized.push('0');
    }
    normalized.push_str(mantissa);
    if mantissa.ends_with('.') {
        normalized.push('0');
    }
    normalized.push_str(exponent);
    let value = normalized.parse::<f64>().ok()?;
    Some((if negative { -value } else { value }, cursor))
}

fn roundRight(mut mantissa: u64, sticky: bool, shift: u32) -> u64 {
    debug_assert!((1..=54).contains(&shift));
    let quotient = mantissa >> shift;
    let roundBit = (mantissa >> (shift - 1)) & 1;
    let lowerMask = if shift == 1 {
        0
    } else {
        (1_u64 << (shift - 1)) - 1
    };
    let lowerBits = sticky || (mantissa & lowerMask) != 0;
    if roundBit != 0 && (lowerBits || quotient & 1 != 0) {
        mantissa = quotient + 1;
    } else {
        mantissa = quotient;
    }
    mantissa
}

fn hexFloat(digits: &[u8], integerDigits: usize, exponent: i64, negative: bool) -> f64 {
    let sign = if negative { 1_u64 << 63 } else { 0 };
    let Some(first) = digits.iter().position(|&digit| digit != 0) else {
        return f64::from_bits(sign);
    };
    let firstDigit = digits[first];
    let highestBit = if firstDigit >= 8 {
        3_i64
    } else if firstDigit >= 4 {
        2_i64
    } else if firstDigit >= 2 {
        1_i64
    } else {
        0_i64
    };
    let mut binaryExponent = exponent + 4 * (integerDigits as i64 - first as i64 - 1) + highestBit;

    let mut mantissa = 0_u64;
    let mut sticky = false;
    let mut digitIndex = first;
    let mut bitIndex = highestBit as i32;
    let mut position = 0_usize;
    while digitIndex < digits.len() {
        let bit = (digits[digitIndex] >> bitIndex) & 1;
        if position < 54 {
            mantissa = (mantissa << 1) | u64::from(bit);
        } else if bit != 0 {
            sticky = true;
        }
        position += 1;
        if bitIndex == 0 {
            bitIndex = 3;
            digitIndex += 1;
        } else {
            bitIndex -= 1;
        }
    }
    if position < 54 {
        mantissa <<= 54 - position;
    }

    if binaryExponent >= -1022 {
        let mut rounded = roundRight(mantissa, sticky, 1);
        if rounded == (1_u64 << 53) {
            rounded >>= 1;
            binaryExponent += 1;
        }
        if binaryExponent > 1023 {
            return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
        }
        let fraction = rounded - (1_u64 << 52);
        let biased = (binaryExponent + 1023) as u64;
        f64::from_bits(sign | (biased << 52) | fraction)
    } else {
        let shift = -(binaryExponent + 1021);
        if shift > 54 {
            return f64::from_bits(sign);
        }
        let rounded = roundRight(mantissa, sticky, shift as u32);
        f64::from_bits(sign | rounded)
    }
}

fn parseHex(input: &[u8], pos: usize, negative: bool) -> Option<(f64, usize)> {
    if input.get(pos) != Some(&b'0') || !matches!(input.get(pos + 1), Some(b'x' | b'X')) {
        return None;
    }
    let mut cursor = pos + 2;
    let mut digits = Vec::new();
    let mut integerDigits = None;
    while cursor < input.len() {
        if let Some(value) = hexValue(input[cursor]) {
            digits.push(value);
            cursor += 1;
        } else if input[cursor] == b'.' && integerDigits.is_none() {
            integerDigits = Some(digits.len());
            cursor += 1;
        } else {
            break;
        }
    }
    if digits.is_empty() {
        return None;
    }
    let integerDigits = integerDigits.unwrap_or(digits.len());
    let mantissaEnd = cursor;
    let mut exponent = 0_i64;
    if let Some((end, value)) = parseExponent(input, cursor, b'p') {
        cursor = end;
        exponent = value;
    } else {
        cursor = mantissaEnd;
    }
    Some((hexFloat(&digits, integerDigits, exponent, negative), cursor))
}

fn nanPayload(text: &[u8]) -> u64 {
    let (base, digits) = if text.starts_with(b"0x") || text.starts_with(b"0X") {
        (16_u64, &text[2..])
    } else if text.starts_with(b"0") {
        (8_u64, text)
    } else {
        (10_u64, text)
    };
    let mut value = 0_u64;
    let mut any = false;
    for &byte in digits {
        let digit = match byte {
            b'0'..=b'9' => u64::from(byte - b'0'),
            b'a'..=b'f' => u64::from(byte - b'a' + 10),
            b'A'..=b'F' => u64::from(byte - b'A' + 10),
            _ => break,
        };
        if digit >= base {
            break;
        }
        any = true;
        value = value.saturating_mul(base).saturating_add(digit);
    }
    if any { value } else { 0 }
}

/// Parses one C-locale strtod prefix and returns its value and endptr byte offset.
pub fn strtod(input: &[u8]) -> Option<(f64, usize)> {
    let mut start = 0_usize;
    while input.get(start).is_some_and(|&byte| isSpace(byte)) {
        start += 1;
    }
    let (negative, pos) = match input.get(start) {
        Some(b'-') => (true, start + 1),
        Some(b'+') => (false, start + 1),
        _ => (false, start),
    };
    let sign = if negative { 1_u64 << 63 } else { 0 };

    if matchesWord(input, pos, b"infinity") {
        return Some((f64::from_bits(sign | 0x7ff0_0000_0000_0000), pos + 8));
    }
    if matchesWord(input, pos, b"inf") {
        return Some((f64::from_bits(sign | 0x7ff0_0000_0000_0000), pos + 3));
    }
    if matchesWord(input, pos, b"nan") {
        let mut end = pos + 3;
        let mut payload = 0_u64;
        if input.get(end) == Some(&b'(') {
            let mut cursor = end + 1;
            while input
                .get(cursor)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                cursor += 1;
            }
            if input.get(cursor) == Some(&b')') {
                payload = nanPayload(input.get(end + 1..cursor)?);
                end = cursor + 1;
            }
        }
        let bits = sign | 0x7ff8_0000_0000_0000 | (payload & 0x000f_ffff_ffff_ffff);
        return Some((f64::from_bits(bits), end));
    }

    if let Some(parsed) = parseHex(input, pos, negative) {
        return Some(parsed);
    }
    parseDecimal(input, pos, negative)
}
