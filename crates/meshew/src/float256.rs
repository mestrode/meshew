// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Extended-precision arithmetic transliterated from `float256.cpp`.
//!
//! Rust's `u128` and `i128` implement the GNU/Clang C++ path used by the
//! reference oracle and by MinGW. Word order, truncation, and operation order
//! are kept identical to the vendored source.

// Stage-0 word indexes and comparison chains mirror the C++ source.
#![allow(clippy::comparison_chain, clippy::needless_range_loop)]

use core::ops::{Add, Mul, Neg, Sub};

/// Extended-precision floating point with a double high part and 192 low bits.
///
/// The low words extend the magnitude away from zero. Arithmetic truncates
/// rather than rounding to nearest, exactly as in the C++ original.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, Default)]
pub struct float256 {
    /// Sign, exponent, and top 52 mantissa bits.
    pub hi: f64,
    /// Next 192 mantissa bits, most significant word first.
    pub lo: [u64; 3],
}

impl float256 {
    /// Constructs positive zero with zero low words.
    pub const fn new() -> Self {
        Self {
            hi: 0.0,
            lo: [0, 0, 0],
        }
    }

    /// Constructs a value from the high double alone.
    pub const fn from_double(a: f64) -> Self {
        Self {
            hi: a,
            lo: [0, 0, 0],
        }
    }

    /// Constructs a value from all C++ data members.
    pub const fn from_parts(h: f64, l0: u64, l1: u64, l2: u64) -> Self {
        Self {
            hi: h,
            lo: [l0, l1, l2],
        }
    }
}

impl From<f64> for float256 {
    fn from(a: f64) -> Self {
        Self::from_double(a)
    }
}

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, Default)]
struct u256 {
    // w[0] is the most significant word.
    w: [u64; 4],
}

const U256_ZERO: u256 = u256 { w: [0, 0, 0, 0] };

fn u256_cmp(a: u256, b: u256) -> i32 {
    for i in 0..4 {
        if a.w[i] < b.w[i] {
            return -1;
        }
        if a.w[i] > b.w[i] {
            return 1;
        }
    }
    0
}

fn u256_add(a: u256, b: u256) -> (u256, i32) {
    let mut r = U256_ZERO;
    let mut c: u128 = 0;
    for i in (0..4).rev() {
        c += a.w[i] as u128 + b.w[i] as u128;
        r.w[i] = c as u64;
        c >>= 64;
    }
    (r, c as i32)
}

fn u256_sub(a: u256, b: u256) -> (u256, i32) {
    let mut r = U256_ZERO;
    let mut c: i128 = 0;
    for i in (0..4).rev() {
        c += a.w[i] as i128 - b.w[i] as i128;
        r.w[i] = c as u64;
        c >>= 64;
    }
    let borrow = if c < 0 { 1 } else { 0 };
    (r, borrow)
}

fn u256_shr(a: u256, s: i32) -> u256 {
    if s >= 256 {
        return U256_ZERO;
    }
    if s == 0 {
        return a;
    }
    let mut r = U256_ZERO;
    let ws = (s >> 6) as usize;
    let bs = (s & 63) as u32;
    if bs == 0 {
        for i in (ws..4).rev() {
            r.w[i] = a.w[i - ws];
        }
    } else {
        for i in (ws + 1..4).rev() {
            r.w[i] = (a.w[i - ws] >> bs) | (a.w[i - ws - 1] << (64 - bs));
        }
        r.w[ws] = a.w[0] >> bs;
    }
    r
}

fn u256_shl(a: u256, s: i32) -> u256 {
    if s >= 256 {
        return U256_ZERO;
    }
    if s == 0 {
        return a;
    }
    let mut r = U256_ZERO;
    let ws = (s >> 6) as usize;
    let bs = (s & 63) as u32;
    if bs == 0 {
        for i in 0..=3 - ws {
            r.w[i] = a.w[i + ws];
        }
    } else {
        for i in 0..3 - ws {
            r.w[i] = (a.w[i + ws] << bs) | (a.w[i + ws + 1] >> (64 - bs));
        }
        r.w[3 - ws] = a.w[3] << bs;
    }
    r
}

fn u256_clz(a: u256) -> i32 {
    for i in 0..4 {
        if a.w[i] != 0 {
            let mut z = 0;
            let mut v = a.w[i];
            if v & 0xffff_ffff_0000_0000 == 0 {
                z += 32;
                v <<= 32;
            }
            if v & 0xffff_0000_0000_0000 == 0 {
                z += 16;
                v <<= 16;
            }
            if v & 0xff00_0000_0000_0000 == 0 {
                z += 8;
                v <<= 8;
            }
            if v & 0xf000_0000_0000_0000 == 0 {
                z += 4;
                v <<= 4;
            }
            if v & 0xc000_0000_0000_0000 == 0 {
                z += 2;
                v <<= 2;
            }
            if v & 0x8000_0000_0000_0000 == 0 {
                z += 1;
            }
            return i as i32 * 64 + z;
        }
    }
    256
}

// 256x256 -> 512-bit multiply using the C++ GNU/Clang partial products.
fn u256_mul(a: u256, b: u256) -> (u256, u256) {
    let mut accum = [0_u128; 8];
    for i in 0..4 {
        for j in 0..4 {
            let prod = a.w[i] as u128 * b.w[j] as u128;
            accum[i + j] = accum[i + j].wrapping_add(prod >> 64);
            accum[i + j + 1] = accum[i + j + 1].wrapping_add(prod as u64 as u128);
        }
    }
    for k in (1..8).rev() {
        accum[k - 1] = accum[k - 1].wrapping_add(accum[k] >> 64);
        accum[k] &= u64::MAX as u128;
    }
    let mut rhi = U256_ZERO;
    let mut rlo = U256_ZERO;
    for k in 0..4 {
        rhi.w[k] = accum[k] as u64;
        rlo.w[k] = accum[k + 4] as u64;
    }
    (rhi, rlo)
}

fn f256_is_zero(a: &float256) -> bool {
    a.hi == 0.0 && a.lo[0] == 0 && a.lo[1] == 0 && a.lo[2] == 0
}

fn f256_is_special(d: f64) -> bool {
    let bits = d.to_bits();
    ((bits >> 52) & 0x7ff) == 0x7ff
}

fn f256_unpack(hi: f64, lo: &[u64; 3]) -> (bool, i32, u256) {
    let bits = hi.to_bits();
    let sign = (bits >> 63) != 0;
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let frac = bits & 0x000f_ffff_ffff_ffff;

    let m = u256 {
        w: [
            (1_u64 << 63) | (frac << 11) | (lo[0] >> 53),
            (lo[0] << 11) | (lo[1] >> 53),
            (lo[1] << 11) | (lo[2] >> 53),
            lo[2] << 11,
        ],
    };
    (sign, exp, m)
}

fn f256_pack(sign: bool, exp: i32, m: u256) -> float256 {
    let biased = exp + 1023;
    if biased >= 2047 {
        return float256::from_double(if sign {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if biased <= 0 {
        return float256::from_double(if sign { -0.0 } else { 0.0 });
    }

    let frac = (m.w[0] >> 11) & 0x000f_ffff_ffff_ffff;
    let bits = ((sign as u64) << 63) | ((biased as u64) << 52) | frac;
    float256::from_parts(
        f64::from_bits(bits),
        (m.w[0] << 53) | (m.w[1] >> 11),
        (m.w[1] << 53) | (m.w[2] >> 11),
        (m.w[2] << 53) | (m.w[3] >> 11),
    )
}

impl Add for float256 {
    type Output = Self;

    fn add(self, b: Self) -> Self {
        if f256_is_zero(&self) {
            return b;
        }
        if f256_is_zero(&b) {
            return self;
        }
        if f256_is_special(self.hi) || f256_is_special(b.hi) {
            return Self::from_double(self.hi + b.hi);
        }

        let (mut s1, mut e1, mut m1) = f256_unpack(self.hi, &self.lo);
        let (mut s2, mut e2, mut m2) = f256_unpack(b.hi, &b.lo);

        // Make operand 1 the one with larger or equal exponent.
        let mut big = self;
        if e2 > e1 {
            core::mem::swap(&mut s1, &mut s2);
            core::mem::swap(&mut e1, &mut e2);
            core::mem::swap(&mut m1, &mut m2);
            big = b;
        }

        let shift = e1 - e2;
        if shift >= 256 {
            return big;
        }

        let m2a = u256_shr(m2, shift);
        let mut result_m: u256;
        let result_sign: bool;
        let mut result_exp = e1;

        if s1 == s2 {
            let (m, carry) = u256_add(m1, m2a);
            result_m = m;
            result_sign = s1;
            if carry != 0 {
                result_m = u256_shr(result_m, 1);
                result_m.w[0] |= 1_u64 << 63;
                result_exp += 1;
            }
        } else {
            let cmp = u256_cmp(m1, m2a);
            if cmp == 0 {
                return Self::from_double(0.0);
            }
            if cmp > 0 {
                result_m = u256_sub(m1, m2a).0;
                result_sign = s1;
            } else {
                result_m = u256_sub(m2a, m1).0;
                result_sign = s2;
            }
            let lz = u256_clz(result_m);
            if lz >= 256 {
                return Self::from_double(0.0);
            }
            result_m = u256_shl(result_m, lz);
            result_exp -= lz;
        }

        f256_pack(result_sign, result_exp, result_m)
    }
}

impl Neg for float256 {
    type Output = Self;

    fn neg(self) -> Self {
        Self::from_parts(-self.hi, self.lo[0], self.lo[1], self.lo[2])
    }
}

impl Sub for float256 {
    type Output = Self;

    fn sub(self, z: Self) -> Self {
        self + (-z)
    }
}

impl Mul for float256 {
    type Output = Self;

    fn mul(self, b: Self) -> Self {
        if f256_is_zero(&self) || f256_is_zero(&b) {
            // Preserve the sign of zero.
            return Self::from_double(self.hi * b.hi);
        }
        if f256_is_special(self.hi) || f256_is_special(b.hi) {
            return Self::from_double(self.hi * b.hi);
        }

        let (s1, e1, m1) = f256_unpack(self.hi, &self.lo);
        let (s2, e2, m2) = f256_unpack(b.hi, &b.lo);
        let (phi, plo) = u256_mul(m1, m2);

        let result_sign = s1 != s2;
        let mut result_exp = e1 + e2;
        let result_m: u256;

        if phi.w[0] >> 63 != 0 {
            // Product MSB at bit 511: mantissa = top 256 bits as-is.
            result_m = phi;
            result_exp += 1;
        } else {
            // Product MSB at bit 510: shift left by 1 to normalize.
            result_m = u256 {
                w: [
                    (phi.w[0] << 1) | (phi.w[1] >> 63),
                    (phi.w[1] << 1) | (phi.w[2] >> 63),
                    (phi.w[2] << 1) | (phi.w[3] >> 63),
                    (phi.w[3] << 1) | (plo.w[0] >> 63),
                ],
            };
        }

        f256_pack(result_sign, result_exp, result_m)
    }
}
