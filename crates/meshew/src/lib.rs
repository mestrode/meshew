// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Stage-0 transliteration of the vendored tangle mesher.

#![forbid(unsafe_code)]

#[path = "float256.rs"]
mod float256_impl;
mod predicates;

pub use float256_impl::float256;
pub use predicates::{Point, inCircle, orient2d, orient2d_xy};
