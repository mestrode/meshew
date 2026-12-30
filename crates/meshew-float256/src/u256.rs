// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! 256-bit unsigned mantissa helpers transliterated from the `u256` functions
//! of `float256.cpp`: comparison, wrapping add/sub with carry or borrow,
//! shifts, leading zeros, and the widening 256x256 multiply.

// Stage-0 word indexes and comparison chains mirror the C++ source.
#![allow(clippy::comparison_chain, clippy::needless_range_loop)]

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct U256 {
    // w[0] is the most significant word.
    pub(crate) w: [u64; 4],
}

const U256_ZERO: U256 = U256 { w: [0, 0, 0, 0] };

pub(crate) fn u256_cmp(a: U256, b: U256) -> i32 {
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

pub(crate) fn u256_add(a: U256, b: U256) -> (U256, i32) {
    let mut r = U256_ZERO;
    let mut c: u128 = 0;
    for i in (0..4).rev() {
        c += a.w[i] as u128 + b.w[i] as u128;
        r.w[i] = c as u64;
        c >>= 64;
    }
    (r, c as i32)
}

pub(crate) fn u256_sub(a: U256, b: U256) -> (U256, i32) {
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

pub(crate) fn u256_shr(a: U256, s: i32) -> U256 {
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

pub(crate) fn u256_shl(a: U256, s: i32) -> U256 {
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

pub(crate) fn u256_clz(a: U256) -> i32 {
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
pub(crate) fn u256_mul(a: U256, b: U256) -> (U256, U256) {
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
