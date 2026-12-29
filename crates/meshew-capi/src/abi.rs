// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#![forbid(unsafe_code)]

//! The C struct mirrors of capi/include/tangle_c.h and tangle_femm_c.h
//! (ADR 0002). Field order, types and the struct_size append-only rule mirror
//! the headers exactly; the headers are the contract, this module is the
//! Rust-side layout. No unsafe lives here.

pub use std::ffi::c_char;
pub use std::ffi::c_int;

/* Return codes. The first six are the tangle command line's exit codes. */
pub const TANGLE_OK: c_int = 0;
pub const TANGLE_ERR_USAGE: c_int = 1;
pub const TANGLE_ERR_NO_FILE: c_int = 2;
pub const TANGLE_ERR_PARSE: c_int = 3;
pub const TANGLE_ERR_MESH: c_int = 4;
pub const TANGLE_ERR_OPTION: c_int = 5;
pub const TANGLE_ERR_INTERNAL: c_int = 6;

/// The PSLG to mesh (tangle_c.h: TangleInput). Owned by the caller and never
/// modified by the library.
#[repr(C)]
#[derive(Default)]
pub struct TangleInput {
    pub struct_size: usize,

    pub pointlist: *const f64,
    pub pointattributelist: *const f64,
    pub pointmarkerlist: *const c_int,
    pub npoints: c_int,
    pub npointattributes: c_int,

    pub segmentlist: *const c_int,
    pub segmentmarkerlist: *const c_int,
    pub nsegments: c_int,

    pub holelist: *const f64,
    pub nholes: c_int,

    pub regionlist: *const f64,
    pub nregions: c_int,

    pub clean_tolerance: f64,
}

/// The mesh result (tangle_c.h: TangleResult). Owned by the library; released
/// only by tangle_free_result. Arrays not asked for are NULL.
#[repr(C)]
#[derive(Default)]
pub struct TangleResult {
    pub struct_size: usize,

    pub pointlist: *mut f64,
    pub pointattributelist: *mut f64,
    pub pointmarkerlist: *mut c_int,
    pub npoints: c_int,
    pub npointattributes: c_int,

    pub trianglelist: *mut c_int,
    pub triangleattributelist: *mut f64,
    pub neighborlist: *mut c_int,
    pub ntriangles: c_int,
    pub ntriangleattributes: c_int,

    pub segmentlist: *mut c_int,
    pub segmentmarkerlist: *mut c_int,
    pub nsegments: c_int,

    pub edgelist: *mut c_int,
    pub edgemarkerlist: *mut c_int,
    pub nedges: c_int,

    pub message: *mut c_char,
}

/// The file-based FEMM result (tangle_femm_c.h: TangleFemmResult). Owned by
/// the library; released only by tangle_femm_free_result. Carries exactly the
/// fields femm-qt host code reads (ADR 0002).
#[repr(C)]
#[derive(Default)]
pub struct TangleFemmResult {
    pub struct_size: usize,

    pub pointlist: *mut f64,
    pub pointmarkerlist: *mut c_int,
    pub npoints: c_int,

    pub trianglelist: *mut c_int,
    pub triangleattributelist: *mut f64,
    pub ntriangles: c_int,

    pub segmentlist: *mut c_int,
    pub segmentmarkerlist: *mut c_int,
    pub nsegments: c_int,

    pub edgelist: *mut c_int,
    pub nedges: c_int,

    pub pbclist: *mut c_int,
    pub npbcpairs: c_int,

    pub agename: *mut *mut c_char,
    pub ageformat: *mut c_int,
    pub ageinnerangle: *mut f64,
    pub ageouterangle: *mut f64,
    pub ageri: *mut f64,
    pub agero: *mut f64,
    pub agetotalarclength: *mut f64,
    pub agecx: *mut f64,
    pub agecy: *mut f64,
    pub agen: *mut c_int,
    pub ageringnodes: *mut c_int,
    pub ageringoffsets: *mut c_int,
    pub nagedefs: c_int,

    pub message: *mut c_char,
}
