// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Number formatting transliterated from `tangle.cpp`.
//!
//! The two C++ formatter families are intentionally separate. appendG17 uses
//! shortest round-trip formatting like std::to_chars; appendDefaultfloat
//! reproduces ostream defaultfloat with an explicit significant-digit precision.

#![allow(non_snake_case)]

use std::cmp::Ordering;
use std::io::{self, Write};

/// Appends an integer with the hand-rolled C++ digit loop.
pub fn appendInt(s: &mut String, v: i64) {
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

fn appendSpecial(s: &mut String, value: f64) -> bool {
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

fn scientificParts(text: &str) -> (String, i32) {
    let (mantissa, exponent) = text
        .split_once('e')
        .expect("Rust scientific formatting contains e");
    let digits = mantissa.chars().filter(|&ch| ch != '.').collect::<String>();
    let exponent = exponent
        .parse::<i32>()
        .expect("Rust scientific exponent is an i32");
    (digits, exponent)
}

fn fixedFromParts(digits: &str, exponent: i32) -> String {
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

fn scientificFromParts(digits: &str, exponent: i32) -> String {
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
    fn fromU64(value: u64) -> Self {
        let mut limbs = vec![value as u32];
        if value >> 32 != 0 {
            limbs.push((value >> 32) as u32);
        }
        let mut result = Self { limbs };
        result.normalize();
        result
    }

    fn fromDecimal(digits: &str) -> Self {
        let mut result = Self::fromU64(0);
        for digit in digits.bytes() {
            result.mulSmall(10);
            result.addSmall(u32::from(digit - b'0'));
        }
        result
    }

    fn isZero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn normalize(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn addSmall(&mut self, addend: u32) {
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

    fn mulSmall(&mut self, multiplier: u32) {
        self.mulU64(u64::from(multiplier));
    }

    fn mulU64(&mut self, multiplier: u64) {
        if multiplier == 0 || self.isZero() {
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

    fn shlBits(&mut self, shift: usize) {
        if self.isZero() || shift == 0 {
            return;
        }
        let wordShift = shift / 32;
        let bitShift = shift % 32;
        if bitShift != 0 {
            let mut carry = 0_u64;
            for limb in &mut self.limbs {
                let value = (u64::from(*limb) << bitShift) | carry;
                *limb = value as u32;
                carry = value >> 32;
            }
            if carry != 0 {
                self.limbs.push(carry as u32);
            }
        }
        if wordShift != 0 {
            let mut shifted = vec![0; wordShift];
            shifted.extend_from_slice(&self.limbs);
            self.limbs = shifted;
        }
    }

    fn mulPow10(&mut self, power: usize) {
        if power == 0 || self.isZero() {
            return;
        }
        self.shlBits(power);
        for _ in 0..power {
            self.mulSmall(5);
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
    decimalExponent: i32,
    text: String,
    style: u8,
    precision: usize,
}

fn targetDecimal(value: f64) -> (BigUint, i32) {
    let bits = value.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let (mantissa, exponent) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1_u64 << 52), biased - 1075)
    };
    if exponent >= 0 {
        let mut coefficient = BigUint::fromU64(mantissa);
        coefficient.shlBits(exponent as usize);
        (coefficient, 0)
    } else {
        let mut coefficient = BigUint::fromU64(1);
        for _ in 0..(-exponent) {
            coefficient.mulSmall(5);
        }
        coefficient.mulU64(mantissa);
        (coefficient, exponent)
    }
}

fn decimalDistance(
    target: &BigUint,
    targetExponent: i32,
    candidate: &ShortestCandidate,
) -> (BigUint, i32) {
    let candidateCoefficient = BigUint::fromDecimal(&candidate.digits);
    let commonExponent = targetExponent.min(candidate.decimalExponent);
    let mut targetScaled = target.clone();
    targetScaled.mulPow10((targetExponent - commonExponent) as usize);
    let mut candidateScaled = candidateCoefficient;
    candidateScaled.mulPow10((candidate.decimalExponent - commonExponent) as usize);
    if targetScaled.compare(&candidateScaled) != Ordering::Less {
        (targetScaled.sub(&candidateScaled), commonExponent)
    } else {
        (candidateScaled.sub(&targetScaled), commonExponent)
    }
}

fn compareDistance(left: &(BigUint, i32), right: &(BigUint, i32)) -> Ordering {
    if left.1 == right.1 {
        return left.0.compare(&right.0);
    }
    let commonExponent = left.1.min(right.1);
    let mut leftScaled = left.0.clone();
    leftScaled.mulPow10((left.1 - commonExponent) as usize);
    let mut rightScaled = right.0.clone();
    rightScaled.mulPow10((right.1 - commonExponent) as usize);
    leftScaled.compare(&rightScaled)
}

fn normalizeDecimal(mut digits: String, mut decimalExponent: i32) -> (String, i32) {
    let leading = digits.bytes().take_while(|&byte| byte == b'0').count();
    if leading == digits.len() {
        return (String::from("0"), 0);
    }
    if leading != 0 {
        digits.replace_range(..leading, "");
    }
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
        decimalExponent += 1;
    }
    (digits, decimalExponent)
}

fn incrementDecimal(digits: &str) -> String {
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

fn decrementDecimal(digits: &str) -> Option<String> {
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

fn considerDecimal(
    digits: String,
    decimalExponent: i32,
    style: u8,
    precision: usize,
    targetBits: u64,
    bestLen: &mut usize,
    best: &mut Vec<ShortestCandidate>,
) {
    let exponent = decimalExponent + digits.len() as i32 - 1;
    let text = if style == 1 {
        fixedFromParts(&digits, exponent)
    } else {
        scientificFromParts(&digits, exponent)
    };
    if text.len() > *bestLen || text.parse::<f64>().ok().map(f64::to_bits) != Some(targetBits) {
        return;
    }
    if text.len() < *bestLen {
        *bestLen = text.len();
        best.clear();
    }
    if !best.iter().any(|candidate| candidate.text == text) {
        best.push(ShortestCandidate {
            digits,
            decimalExponent,
            text,
            style,
            precision,
        });
    }
}

fn generateAtPrecision(
    magnitude: f64,
    precision: usize,
    styles: u8,
    targetBits: u64,
    bestLen: &mut usize,
    best: &mut Vec<ShortestCandidate>,
) {
    let scientific = format!("{:.*e}", precision - 1, magnitude);
    let (digits, exponent) = scientificParts(&scientific);
    let decimalExponent = exponent + 1 - digits.len() as i32;
    let mut neighbors = Vec::with_capacity(3);
    if let Some(decremented) = decrementDecimal(&digits) {
        neighbors.push(decremented);
    }
    neighbors.push(digits.clone());
    neighbors.push(incrementDecimal(&digits));

    for neighbor in neighbors {
        let (digits, decimalExponent) = normalizeDecimal(neighbor, decimalExponent);
        if styles & 1 != 0 {
            considerDecimal(
                digits.clone(),
                decimalExponent,
                1,
                precision,
                targetBits,
                bestLen,
                best,
            );
        }
        if styles & 2 != 0 {
            considerDecimal(
                digits,
                decimalExponent,
                0,
                precision,
                targetBits,
                bestLen,
                best,
            );
        }
    }
}

fn selectShortest(best: &[ShortestCandidate], magnitude: f64) -> &ShortestCandidate {
    assert!(!best.is_empty(), "17 significant digits always round-trip");
    if best.len() == 1 {
        return &best[0];
    }
    let (target, targetExponent) = targetDecimal(magnitude);
    let mut selected = &best[0];
    let mut selectedDistance = decimalDistance(&target, targetExponent, selected);
    for candidate in &best[1..] {
        let distance = decimalDistance(&target, targetExponent, candidate);
        let ordering = compareDistance(&distance, &selectedDistance);
        let tied = ordering == Ordering::Equal && {
            if candidate.style != selected.style {
                candidate.style > selected.style
            } else {
                let candidateEven = candidate.digits.as_bytes().last().unwrap() % 2 == 0;
                let selectedEven = selected.digits.as_bytes().last().unwrap() % 2 == 0;
                candidateEven != selectedEven && candidateEven
                    || candidateEven == selectedEven && candidate.precision > selected.precision
            }
        };
        if ordering == Ordering::Less || tied {
            selected = candidate;
            selectedDistance = distance;
        }
    }
    selected
}

/// Appends the shortest round-trip representation produced by C++ std::to_chars.
pub fn appendG17(s: &mut String, v: f64) {
    if appendSpecial(s, v) {
        return;
    }

    let negative = v.is_sign_negative();
    let magnitude = v.abs();
    let targetBits = magnitude.to_bits();
    let mut bestLen = usize::MAX;
    let mut best = Vec::new();
    for precision in 1..=17 {
        generateAtPrecision(magnitude, precision, 3, targetBits, &mut bestLen, &mut best);
    }

    let initialExponent = scientificParts(&format!("{:e}", magnitude)).1;
    let integerDigits = initialExponent + 1;
    if integerDigits > 17 && bestLen >= integerDigits as usize {
        for precision in 18..=(integerDigits as usize) {
            generateAtPrecision(magnitude, precision, 1, targetBits, &mut bestLen, &mut best);
        }
    }

    let selected = selectShortest(&best, magnitude);
    if negative {
        s.push('-');
    }
    s.push_str(&selected.text);
}

/// Appends ostream defaultfloat output at the requested significant precision.
pub fn appendDefaultfloat(s: &mut String, v: f64, precision: usize) {
    if appendSpecial(s, v) {
        return;
    }

    let precision = precision.max(1);
    let negative = v.is_sign_negative();
    let scientific = format!("{:.*e}", precision - 1, v.abs());
    let (mut digits, exponent) = scientificParts(&scientific);
    let useScientific = exponent < -4 || exponent >= precision as i32;

    if negative {
        s.push('-');
    }
    if useScientific {
        while digits.len() > 1 && digits.ends_with('0') {
            digits.pop();
        }
        s.push_str(&scientificFromParts(&digits, exponent));
    } else {
        let mut fixed = fixedFromParts(&digits, exponent);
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

/// Flushes a row buffer at the same 1 MiB threshold as the C++ helper.
pub fn flushIfBig<W: Write>(f: &mut W, s: &mut String) -> io::Result<()> {
    if s.len() >= (1 << 20) {
        let result = f.write_all(s.as_bytes());
        s.clear();
        result?;
    }
    Ok(())
}
