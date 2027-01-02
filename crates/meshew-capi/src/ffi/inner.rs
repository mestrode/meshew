// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The call bodies of the capi (issue #131: split out of ffi.rs): the
//! triangulate and femm inner functions, the outcome assembly and the
//! input plumbing behind the extern facade.

use super::sinks::CaptureSink;
use super::sinks::HostStderrSink;
use crate::abi::TANGLE_ERR_INTERNAL;
use crate::abi::TANGLE_ERR_NO_FILE;
use crate::abi::TANGLE_ERR_USAGE;
use crate::abi::TANGLE_OK;
use crate::abi::TangleInput;
use crate::abi::c_int;
use crate::convert::ApiError;
use crate::convert::FemmArrays;
use crate::convert::InputData;
use crate::convert::MESHING_FAILED_FALLBACK;
use crate::convert::ResultArrays;
use crate::convert::build_mesh;
use crate::convert::export_femm_arrays;
use crate::convert::export_mesh;
use crate::convert::reason_line;
use crate::switches::check_switches;
use meshew::{parse_options, run_mesh_pipeline};
use meshew_io::fem_reader::read_fem_file;
use meshew_io::fem_reader::resolve_fem_input;
use meshew_io::mesh::Mesh;
use meshew_io::mesh::Options;
use meshew_io::mesh::TangleError;
use std::ffi::CStr;
use std::ffi::c_char;
use std::mem::size_of;

/// The outcome of a call body: status code, message text and, on success,
/// the arrays to hand out.
pub(super) struct CallOutcome<T> {
    pub(super) code: c_int,
    pub(super) message: String,
    pub(super) arrays: Option<T>,
}

pub(super) fn internal_outcome<T>(text: &str) -> CallOutcome<T> {
    CallOutcome {
        code: TANGLE_ERR_INTERNAL,
        message: text.to_string(),
        arrays: None,
    }
}

/// The one CallOutcome construction at the seam: the inner functions report
/// failures as ApiError, and only the extern wrappers assemble the outcome
/// shape.
pub(super) fn outcome_of<T>(result: Result<T, ApiError>) -> CallOutcome<T> {
    match result {
        Ok(arrays) => CallOutcome {
            code: TANGLE_OK,
            message: String::new(),
            arrays: Some(arrays),
        },
        Err(error) => CallOutcome {
            code: error.code,
            message: error.text,
            arrays: None,
        },
    }
}

/// A borrowed slice over a caller array, or None when the count is zero (the
/// C++ original reads nothing in that case).
///
/// SAFETY: pointer must be null or valid for len reads of T whenever len > 0;
/// callers own their arrays per the tangle_c.h ownership contract.
pub(super) unsafe fn slice_of<'a, T>(pointer: *const T, len: usize) -> Option<&'a [T]> {
    if len == 0 || pointer.is_null() {
        None
    } else {
        Some(unsafe { core::slice::from_raw_parts(pointer, len) })
    }
}

/// Converts the caller's input struct into borrowed slices after validating
/// the counts non-negative (the first buildMesh check; it must precede any
/// slice construction, because a negative count cannot size a slice).
///
/// SAFETY: in must point to a caller-initialized TangleInput whose
/// struct_size was already validated.
unsafe fn input_data(input: &TangleInput) -> Result<InputData<'_>, ApiError> {
    let npoints = input.npoints;
    let npointattributes = input.npointattributes;
    let nsegments = input.nsegments;
    let nholes = input.nholes;
    let nregions = input.nregions;
    if npoints < 0 || npointattributes < 0 || nsegments < 0 || nholes < 0 || nregions < 0 {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: a count in the input struct is negative.\n",
        ));
    }
    let np = npoints as usize;
    let na = npointattributes as usize;
    Ok(InputData {
        // SAFETY: counts are non-negative; the caller owns the arrays.
        pointlist: unsafe { slice_of(input.pointlist, 2 * np) },
        pointattributelist: unsafe { slice_of(input.pointattributelist, na * np) },
        pointmarkerlist: unsafe { slice_of(input.pointmarkerlist, np) },
        npoints,
        npointattributes,
        segmentlist: unsafe { slice_of(input.segmentlist, 2 * nsegments as usize) },
        segmentmarkerlist: unsafe { slice_of(input.segmentmarkerlist, nsegments as usize) },
        nsegments,
        holelist: unsafe { slice_of(input.holelist, 2 * nholes as usize) },
        nholes,
        regionlist: unsafe { slice_of(input.regionlist, 4 * nregions as usize) },
        nregions,
    })
}

/// Assembles the triangulate failure message the way tangle_triangulate
/// assembles it from its ConsoleCapture buffer (issue #128): the captured
/// console lines, then the reason line unless the pipeline already reported
/// the reason at the failure site (reported_at_source, the quality-limit
/// case whose text the capture already carries), and the upstream fallback
/// when nothing was captured at all. A silent failure after warnings keeps
/// the warnings only, like the vendor capture.
pub(super) fn pipeline_failure_message(captured: String, error: &TangleError) -> String {
    let mut message = captured;
    if !error.reported_at_source() && !error.message().is_empty() {
        message.push_str(&reason_line(error.message()));
    }
    if message.is_empty() {
        message.push_str(MESHING_FAILED_FALLBACK);
    }
    message
}

/// The tangle_triangulate call body, mirroring the try block of
/// tangle_triangulate in vendor/tangle/tangle_c.cpp. Failures are reported
/// as ApiError; the extern wrapper assembles the CallOutcome once.
pub(super) fn triangulate_inner(
    input: *const TangleInput,
    options: *const c_char,
) -> Result<ResultArrays, ApiError> {
    let input = match unsafe { input.as_ref() } {
        Some(input) => input,
        None => {
            return Err(ApiError::new(
                TANGLE_ERR_USAGE,
                "Error: the input struct is NULL.\n",
            ));
        }
    };
    if input.struct_size < size_of::<TangleInput>() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: the input struct was not set up with tangle_input_init() (struct_size is too small).\n",
        ));
    }
    let options_bytes: &[u8] = if options.is_null() {
        b""
    } else {
        // SAFETY: options is a caller-owned NUL-terminated C string.
        unsafe { CStr::from_ptr(options) }.to_bytes()
    };
    let filtered = check_switches(options_bytes)?;
    // One capture buffer for the whole call, like the vendor ConsoleCapture
    // around the entire tangle_triangulate body. Every ApiError return below
    // drops it unread, mirroring catch(ApiError).
    let mut sink = CaptureSink::default();
    let mut opts = match parse_options(&filtered, &mut sink) {
        Ok(opts) => opts,
        // std::stod throws out_of_range/invalid_argument; the C++ call site
        // catches std::exception and reports the internal error.
        Err(_) => return Err(ApiError::internal("Error: internal error: stod\n")),
    };
    opts.quiet = true;
    let clean = input.clean_tolerance;
    if clean.is_nan() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: clean_tolerance is not a number.\n",
        ));
    }
    if clean != 0.0 {
        opts.clean_pslg = true;
        opts.clean_tol = if clean > 0.0 { clean } else { -1.0 };
    }
    let data = unsafe { input_data(input) }?;
    let mut mesh = build_mesh(&data, &opts)?;
    if let Err(error) = run_mesh_pipeline(&mut mesh, &opts, &mut sink) {
        // A pipeline failure returns the captured console lines with the
        // reason line, where the vendor returns its capture buffer.
        return Err(ApiError::new(
            error.status() as c_int,
            pipeline_failure_message(std::mem::take(&mut sink.buffer), &error),
        ));
    }
    export_mesh(&mesh, &opts, data.npointattributes)
}

/// The tangle_femm_mesh call body, mirroring tangle_mesh_fem in
/// vendor/tangle/tangle.cpp over the shared core reader path. Failures are
/// reported as ApiError; the extern wrapper assembles the CallOutcome once.
pub(super) fn femm_inner(filename: *const c_char) -> Result<FemmArrays, ApiError> {
    let filename = if filename.is_null() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: the filename is NULL.\n",
        ));
    } else {
        // SAFETY: filename is a caller-owned NUL-terminated C string.
        String::from_utf8_lossy(unsafe { CStr::from_ptr(filename) }.to_bytes()).into_owned()
    };
    // Input resolution lives in the core reader path (ADR 0002): full
    // filename honored, bare base probed .fem then .fee/.feh/.fec.
    let input_file = match resolve_fem_input(&filename) {
        Some(input_file) => input_file,
        None => {
            return Err(ApiError::new(
                TANGLE_ERR_NO_FILE,
                format!("Could not find .fem file for: {filename}\n"),
            ));
        }
    };
    let mut mesh = Mesh::default();
    let mut opts = Options::default();
    read_fem_file(&input_file, &mut mesh, &mut opts, &mut HostStderrSink)?;
    opts.quiet = true; // suppress meshing diagnostics when called as library
    run_mesh_pipeline(&mut mesh, &opts, &mut HostStderrSink)?;
    export_femm_arrays(&mesh)
}
