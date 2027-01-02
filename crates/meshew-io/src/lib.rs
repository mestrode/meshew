// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Interchange file formats of the tangle port (ADR 0007): the readers
//! (.node/.poly/.fem/.fee/.feh/.fec, plus the meshew-native .ele
//! result reader), the writers (.node/.ele/.edge/.neigh/
//! .poly/.pbc), the output-set policy (outputs), file access, both
//! number-formatter families and the strtod-compatible parser, over
//! neutral, self-contained types. Zero dependencies, no unsafe.

#![forbid(unsafe_code)]

pub mod console;
pub mod ele_reader;
pub mod fem_reader;
pub mod file_io;
pub mod intake;
pub mod mesh;
pub mod number_format;
pub mod outputs;
pub mod poly_reader;
#[path = "strtod.rs"]
pub mod strtod_impl;
pub mod topology;
pub mod writers;
