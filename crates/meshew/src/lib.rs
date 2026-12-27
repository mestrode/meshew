// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Stage-0 transliteration of the vendored tangle mesher.

#![forbid(unsafe_code)]

#[path = "float256.rs"]
mod float256_impl;
mod number_format;
mod predicates;
#[path = "strtod.rs"]
mod strtod_impl;

pub use float256_impl::float256;
pub use number_format::{appendDefaultfloat, appendG17, appendInt, flushIfBig};
pub use predicates::{Point, inCircle, orient2d, orient2d_xy};
pub use strtod_impl::strtod;
