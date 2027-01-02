// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Interchange-side mesh topology helpers transliterated from `tangle.cpp`.

#[doc(hidden)]
pub fn edge_key(a: i32, b: i32) -> (i32, i32) {
    if b < a { (b, a) } else { (a, b) }
}

/// The packed undirected-edge key: the normalized endpoint pair in one i64,
/// the smaller endpoint in the high half and the larger in the low half
/// (rung R3, ADR 0008). The vendor hashes the same pattern (vendor/tangle/
/// tangle.cpp, PairHash and the adjacency rebuild) and femm-qt's edge lookup
/// packs it identically, so this is the interop form.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeKey(i64);

impl EdgeKey {
    /// Wraps the raw packed key, preserving the exact bit pattern.
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// The raw packed key, bits unchanged.
    pub const fn as_raw(self) -> i64 {
        self.0
    }

    /// Packs the endpoint pair, normalizing the order exactly like the pair
    /// form of [edge_key].
    pub fn from_pair(a: i32, b: i32) -> Self {
        let (mn, mx) = edge_key(a, b);
        Self(((mn as i64) << 32) | (mx as u32 as i64))
    }

    /// The smaller endpoint: the high half, sign-extended.
    pub const fn min(self) -> i32 {
        (self.0 >> 32) as i32
    }

    /// The larger endpoint: the low half.
    pub const fn max(self) -> i32 {
        self.0 as u32 as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_keys_normalize_order() {
        assert_eq!(edge_key(7, -2), (-2, 7));
        assert_eq!(edge_key(-2, 7), (-2, 7));
    }
}
