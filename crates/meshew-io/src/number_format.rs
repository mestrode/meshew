// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Number formatting transliterated from `tangle.cpp`.
//!
//! The two C++ formatter families are intentionally separate. append_g17 uses
//! shortest round-trip formatting like std::to_chars; append_defaultfloat
//! reproduces ostream defaultfloat with an explicit significant-digit precision.
use std::cmp::Ordering;
use std::io::{self, Write};

/// Appends an integer with the hand-rolled C++ digit loop.
pub fn append_int(s: &mut String, v: i64) {
    let mut tmp = [0_u8; 24];
    let mut p = tmp.len();
    let mut u = if v < 0 {
        ((-(v + 1)) as u64) + 1
    } else {
        v as u64
    };
    loop {
        p -= 1;
        tmp[p] = b'0' + (u % 10) as u8;
        u /= 10;
        if u == 0 {
            break;
        }
    }
    if v < 0 {
        p -= 1;
        tmp[p] = b'-';
    }
    s.extend(tmp[p..].iter().map(|&byte| char::from(byte)));
}

fn append_special(s: &mut String, value: f64) -> bool {
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_nan() {
        s.push_str(sign);
        s.push_str("nan");
        true
    } else if value.is_infinite() {
        s.push_str(sign);
        s.push_str("inf");
        true
    } else {
        false
    }
}

fn scientific_parts(text: &str) -> (String, i32) {
    let (mantissa, exponent) = text
        .split_once('e')
        .expect("Rust scientific formatting contains e");
    let digits = mantissa.chars().filter(|&ch| ch != '.').collect::<String>();
    let exponent = exponent
        .parse::<i32>()
        .expect("Rust scientific exponent is an i32");
    (digits, exponent)
}

fn fixed_from_parts(digits: &str, exponent: i32) -> String {
    let point = exponent + 1;
    if point <= 0 {
        let mut out = String::from("0.");
        out.extend(std::iter::repeat_n('0', (-point) as usize));
        out.push_str(digits);
        out
    } else if point as usize >= digits.len() {
        let mut out = String::from(digits);
        out.extend(std::iter::repeat_n('0', point as usize - digits.len()));
        out
    } else {
        let point = point as usize;
        let mut out = String::from(&digits[..point]);
        out.push('.');
        out.push_str(&digits[point..]);
        out
    }
}

fn scientific_from_parts(digits: &str, exponent: i32) -> String {
    let mut out = String::new();
    out.push(digits.as_bytes()[0] as char);
    if digits.len() > 1 {
        out.push('.');
        out.push_str(&digits[1..]);
    }
    out.push('e');
    out.push(if exponent < 0 { '-' } else { '+' });
    let magnitude = exponent.unsigned_abs();
    if magnitude < 10 {
        out.push('0');
    }
    out.push_str(&magnitude.to_string());
    out
}

#[derive(Clone)]
struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    fn from_u64(value: u64) -> Self {
        let mut limbs = vec![value as u32];
        if value >> 32 != 0 {
            limbs.push((value >> 32) as u32);
        }
        let mut result = Self { limbs };
        result.normalize();
        result
    }

    fn from_decimal(digits: &str) -> Self {
        let mut result = Self::from_u64(0);
        for digit in digits.bytes() {
            result.mul_small(10);
            result.add_small(u32::from(digit - b'0'));
        }
        result
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn normalize(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn add_small(&mut self, addend: u32) {
        let mut carry = u64::from(addend);
        for limb in &mut self.limbs {
            let sum = u64::from(*limb) + carry;
            *limb = sum as u32;
            carry = sum >> 32;
            if carry == 0 {
                return;
            }
        }
        if carry != 0 {
            self.limbs.push(carry as u32);
        }
    }

    fn mul_small(&mut self, multiplier: u32) {
        self.mul_u64(u64::from(multiplier));
    }

    fn mul_u64(&mut self, multiplier: u64) {
        if multiplier == 0 || self.is_zero() {
            self.limbs.clear();
            return;
        }
        let mut carry = 0_u128;
        for limb in &mut self.limbs {
            let product = u128::from(*limb) * u128::from(multiplier) + carry;
            *limb = product as u32;
            carry = product >> 32;
        }
        while carry != 0 {
            self.limbs.push(carry as u32);
            carry >>= 32;
        }
    }

    fn shl_bits(&mut self, shift: usize) {
        if self.is_zero() || shift == 0 {
            return;
        }
        let word_shift = shift / 32;
        let bit_shift = shift % 32;
        if bit_shift != 0 {
            let mut carry = 0_u64;
            for limb in &mut self.limbs {
                let value = (u64::from(*limb) << bit_shift) | carry;
                *limb = value as u32;
                carry = value >> 32;
            }
            if carry != 0 {
                self.limbs.push(carry as u32);
            }
        }
        if word_shift != 0 {
            let mut shifted = vec![0; word_shift];
            shifted.extend_from_slice(&self.limbs);
            self.limbs = shifted;
        }
    }

    fn mul_pow10(&mut self, power: usize) {
        if power == 0 || self.is_zero() {
            return;
        }
        self.shl_bits(power);
        for _ in 0..power {
            self.mul_small(5);
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for (&left, &right) in self.limbs.iter().zip(&other.limbs).rev() {
            if left != right {
                return left.cmp(&right);
            }
        }
        Ordering::Equal
    }

    fn sub(&self, other: &Self) -> Self {
        debug_assert!(self.compare(other) != Ordering::Less);
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0_i64;
        for (index, &left) in self.limbs.iter().enumerate() {
            let right = other.limbs.get(index).copied().unwrap_or(0);
            let mut value = i64::from(left) - i64::from(right) - borrow;
            if value < 0 {
                value += 1_i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            limbs.push(value as u32);
        }
        let mut result = Self { limbs };
        result.normalize();
        result
    }
}

struct ShortestCandidate {
    digits: String,
    decimal_exponent: i32,
    text: String,
    style: u8,
    precision: usize,
}

fn target_decimal(value: f64) -> (BigUint, i32) {
    let bits = value.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let (mantissa, exponent) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1_u64 << 52), biased - 1075)
    };
    if exponent >= 0 {
        let mut coefficient = BigUint::from_u64(mantissa);
        coefficient.shl_bits(exponent as usize);
        (coefficient, 0)
    } else {
        let mut coefficient = BigUint::from_u64(1);
        for _ in 0..(-exponent) {
            coefficient.mul_small(5);
        }
        coefficient.mul_u64(mantissa);
        (coefficient, exponent)
    }
}

fn decimal_distance(
    target: &BigUint,
    target_exponent: i32,
    candidate: &ShortestCandidate,
) -> (BigUint, i32) {
    let candidate_coefficient = BigUint::from_decimal(&candidate.digits);
    let common_exponent = target_exponent.min(candidate.decimal_exponent);
    let mut target_scaled = target.clone();
    target_scaled.mul_pow10((target_exponent - common_exponent) as usize);
    let mut candidate_scaled = candidate_coefficient;
    candidate_scaled.mul_pow10((candidate.decimal_exponent - common_exponent) as usize);
    if target_scaled.compare(&candidate_scaled) != Ordering::Less {
        (target_scaled.sub(&candidate_scaled), common_exponent)
    } else {
        (candidate_scaled.sub(&target_scaled), common_exponent)
    }
}

fn compare_distance(left: &(BigUint, i32), right: &(BigUint, i32)) -> Ordering {
    if left.1 == right.1 {
        return left.0.compare(&right.0);
    }
    let common_exponent = left.1.min(right.1);
    let mut left_scaled = left.0.clone();
    left_scaled.mul_pow10((left.1 - common_exponent) as usize);
    let mut right_scaled = right.0.clone();
    right_scaled.mul_pow10((right.1 - common_exponent) as usize);
    left_scaled.compare(&right_scaled)
}

fn normalize_decimal(mut digits: String, mut decimal_exponent: i32) -> (String, i32) {
    let leading = digits.bytes().take_while(|&byte| byte == b'0').count();
    if leading == digits.len() {
        return (String::from("0"), 0);
    }
    if leading != 0 {
        digits.replace_range(..leading, "");
    }
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
        decimal_exponent += 1;
    }
    (digits, decimal_exponent)
}

fn increment_decimal(digits: &str) -> String {
    let mut bytes = digits.as_bytes().to_vec();
    for index in (0..bytes.len()).rev() {
        if bytes[index] < b'9' {
            bytes[index] += 1;
            return String::from_utf8(bytes).expect("decimal digits are UTF-8");
        }
        bytes[index] = b'0';
    }
    bytes.insert(0, b'1');
    String::from_utf8(bytes).expect("decimal digits are UTF-8")
}

fn decrement_decimal(digits: &str) -> Option<String> {
    if digits == "0" {
        return None;
    }
    let mut bytes = digits.as_bytes().to_vec();
    for index in (0..bytes.len()).rev() {
        if bytes[index] > b'0' {
            bytes[index] -= 1;
            break;
        }
        bytes[index] = b'9';
    }
    let leading = bytes.iter().take_while(|&&byte| byte == b'0').count();
    if leading == bytes.len() {
        return Some(String::from("0"));
    }
    if leading != 0 {
        bytes.drain(..leading);
    }
    Some(String::from_utf8(bytes).expect("decimal digits are UTF-8"))
}

fn consider_decimal(
    digits: String,
    decimal_exponent: i32,
    style: u8,
    precision: usize,
    target_bits: u64,
    best_len: &mut usize,
    best: &mut Vec<ShortestCandidate>,
) {
    let exponent = decimal_exponent + digits.len() as i32 - 1;
    let text = if style == 1 {
        fixed_from_parts(&digits, exponent)
    } else {
        scientific_from_parts(&digits, exponent)
    };
    if text.len() > *best_len || text.parse::<f64>().ok().map(f64::to_bits) != Some(target_bits) {
        return;
    }
    if text.len() < *best_len {
        *best_len = text.len();
        best.clear();
    }
    if !best.iter().any(|candidate| candidate.text == text) {
        best.push(ShortestCandidate {
            digits,
            decimal_exponent,
            text,
            style,
            precision,
        });
    }
}

fn generate_at_precision(
    magnitude: f64,
    precision: usize,
    styles: u8,
    target_bits: u64,
    best_len: &mut usize,
    best: &mut Vec<ShortestCandidate>,
) {
    let scientific = format!("{:.*e}", precision - 1, magnitude);
    let (digits, exponent) = scientific_parts(&scientific);
    let decimal_exponent = exponent + 1 - digits.len() as i32;
    let mut neighbors = Vec::with_capacity(3);
    if let Some(decremented) = decrement_decimal(&digits) {
        neighbors.push(decremented);
    }
    neighbors.push(digits.clone());
    neighbors.push(increment_decimal(&digits));

    for neighbor in neighbors {
        let (digits, decimal_exponent) = normalize_decimal(neighbor, decimal_exponent);
        if styles & 1 != 0 {
            consider_decimal(
                digits.clone(),
                decimal_exponent,
                1,
                precision,
                target_bits,
                best_len,
                best,
            );
        }
        if styles & 2 != 0 {
            consider_decimal(
                digits,
                decimal_exponent,
                0,
                precision,
                target_bits,
                best_len,
                best,
            );
        }
    }
}

fn select_shortest(best: &[ShortestCandidate], magnitude: f64) -> &ShortestCandidate {
    assert!(!best.is_empty(), "17 significant digits always round-trip");
    if best.len() == 1 {
        return &best[0];
    }
    let (target, target_exponent) = target_decimal(magnitude);
    let mut selected = &best[0];
    let mut selected_distance = decimal_distance(&target, target_exponent, selected);
    for candidate in &best[1..] {
        let distance = decimal_distance(&target, target_exponent, candidate);
        let ordering = compare_distance(&distance, &selected_distance);
        let tied = ordering == Ordering::Equal && {
            if candidate.style != selected.style {
                candidate.style > selected.style
            } else {
                let candidate_even = candidate.digits.as_bytes().last().unwrap() % 2 == 0;
                let selected_even = selected.digits.as_bytes().last().unwrap() % 2 == 0;
                candidate_even != selected_even && candidate_even
                    || candidate_even == selected_even && candidate.precision > selected.precision
            }
        };
        if ordering == Ordering::Less || tied {
            selected = candidate;
            selected_distance = distance;
        }
    }
    selected
}

/// Appends the shortest round-trip representation produced by C++ std::to_chars.
pub fn append_g17(s: &mut String, v: f64) {
    if append_special(s, v) {
        return;
    }

    let negative = v.is_sign_negative();
    let magnitude = v.abs();
    let target_bits = magnitude.to_bits();
    let mut best_len = usize::MAX;
    let mut best = Vec::new();
    for precision in 1..=17 {
        generate_at_precision(
            magnitude,
            precision,
            3,
            target_bits,
            &mut best_len,
            &mut best,
        );
    }

    let initial_exponent = scientific_parts(&format!("{:e}", magnitude)).1;
    let integer_digits = initial_exponent + 1;
    if integer_digits > 17 && best_len >= integer_digits as usize {
        for precision in 18..=(integer_digits as usize) {
            generate_at_precision(
                magnitude,
                precision,
                1,
                target_bits,
                &mut best_len,
                &mut best,
            );
        }
    }

    let selected = select_shortest(&best, magnitude);
    if negative {
        s.push('-');
    }
    s.push_str(&selected.text);
}

/// Appends ostream defaultfloat output at the requested significant precision.
pub fn append_defaultfloat(s: &mut String, v: f64, precision: usize) {
    if append_special(s, v) {
        return;
    }

    let precision = precision.max(1);
    let negative = v.is_sign_negative();
    let scientific = format!("{:.*e}", precision - 1, v.abs());
    let (mut digits, exponent) = scientific_parts(&scientific);
    let use_scientific = exponent < -4 || exponent >= precision as i32;

    if negative {
        s.push('-');
    }
    if use_scientific {
        while digits.len() > 1 && digits.ends_with('0') {
            digits.pop();
        }
        s.push_str(&scientific_from_parts(&digits, exponent));
    } else {
        let mut fixed = fixed_from_parts(&digits, exponent);
        if fixed.contains('.') {
            while fixed.ends_with('0') {
                fixed.pop();
            }
            if fixed.ends_with('.') {
                fixed.pop();
            }
        }
        s.push_str(&fixed);
    }
}

/// Formats one f64 the way std::cerr << prints it by default
/// (defaultfloat, 6 significant digits). Every console float of the port
/// goes through here so the advisory and warning lines stay byte-identical
/// to the vendor (issue #74).
pub fn defaultfloat6(v: f64) -> String {
    let mut out = String::new();
    append_defaultfloat(&mut out, v, 6);
    out
}

/// Flushes a row buffer at the same 1 MiB threshold as the C++ helper.
pub fn flush_if_big<W: Write>(f: &mut W, s: &mut String) -> io::Result<()> {
    if s.len() >= (1 << 20) {
        let result = f.write_all(s.as_bytes());
        s.clear();
        result?;
    }
    Ok(())
}
