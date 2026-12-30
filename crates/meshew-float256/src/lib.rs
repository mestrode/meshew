// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Extended-precision arithmetic transliterated from `float256.cpp`.
//!
//! Rust's `u128` and `i128` implement the GNU/Clang C++ path used by the
//! reference oracle and by MinGW. Word order, truncation, and operation order
//! are kept identical to the vendored source.

#![forbid(unsafe_code)]

mod float256;
mod u256;

pub use float256::Float256;
