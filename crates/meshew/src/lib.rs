// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Stage-0 transliteration of the vendored tangle mesher.

#![forbid(unsafe_code)]

mod fem_reader;
mod file_io;
#[path = "float256.rs"]
mod float256_impl;
mod mesh;
mod number_format;
mod poly_reader;
mod predicates;
#[path = "strtod.rs"]
mod strtod_impl;

pub use fem_reader::{ageRingProblem, iPrefix, parseNums, readFemFile, stripKey};
pub use file_io::{fileExists, fsPath, openWithRetry};
pub use float256_impl::float256;
pub use mesh::{
    AGEDef, Hole, Mesh, Options, PBCDef, PBCNodePair, Point, Region, Segment, TangleStatus,
    Triangle,
};
pub use number_format::{appendDefaultfloat, appendG17, appendInt, flushIfBig};
pub use poly_reader::{TokScan, readNodeFile, readPolyFile};
pub use predicates::{inCircle, orient2d, orient2d_xy};
pub use strtod_impl::strtod;
