// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The single unsafe module of the meshew-capi crate (ADR 0001, ADR 0002,
//! issue #42). Every unsafe operation of the compat surface lives here: the
//! extern "C" entry points, the raw-pointer conversions, the MXCSR guard
//! (ADR 0005) and the global call lock. The safe modules (abi, switches,
//! convert) carry their own #![forbid(unsafe_code)].
//!
//! # MXCSR guard (ADR 0005)
//!
//! The pinned x86-64 Default word 0x1f80 is established at the outermost FFI
//! entry, before any Rust floating-point operation, and the exact host word
//! is restored on every return and error path, including panics (the guard
//! is a Drop type). Guarded results are invariant under the tested nondefault
//! states; the permanent test matrix lives in this module's test suite.
//! Non-x86-64 targets have no guard (ADR 0005 leaves them unproven).
//!
//! # Serialization
//!
//! Calls are serialized by a global lock, as upstream does
//! (g_tangleCallLock in vendor/tangle/tangle_c.cpp); the mesher is not
//! thread-safe internally (R6). The file-based entry takes the same lock.
//!
//! # Console
//!
//! The C++ interface captures std::cerr/std::cout for the duration of a
//! tangle_triangulate call (ConsoleCapture in vendor/tangle/tangle_c.cpp).
//! The triangulate path mirrors that with CaptureSink (issue #128, ADR 0031
//! amendment): event lines collect in a buffer that is discarded on success
//! and on the ApiError paths, and that prefixes the reason line in the
//! failure message on a pipeline failure. The femm path keeps the
//! pass-through HostStderrSink because tangle_mesh_fem does not capture.
//! The message buffer carries the failure reason text exactly, with the
//! "Error:" lines included, which is the load-bearing part of the contract
//! (R14).

use crate::abi::TANGLE_ERR_INTERNAL;
use crate::abi::TANGLE_ERR_NO_FILE;
use crate::abi::TANGLE_ERR_USAGE;
use crate::abi::TANGLE_OK;
use crate::abi::TangleFemmResult;
use crate::abi::TangleInput;
use crate::abi::TangleResult;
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
use meshew_io::console::{ConsoleSink, LineEvent, render_line};
use meshew_io::fem_reader::read_fem_file;
use meshew_io::fem_reader::resolve_fem_input;
use meshew_io::mesh::Mesh;
use meshew_io::mesh::Options;
use meshew_io::mesh::TangleError;
use std::ffi::CStr;
use std::ffi::CString;
use std::ffi::c_char;
use std::mem::size_of;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::ptr::copy_nonoverlapping;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::MutexGuard;

/// The capi pass-through console sink (issue #124, ADR 0031): renders
/// each event and writes it to the host stderr, exactly where the core's
/// eprintln! wrote before. This is the femm path sink (issue #128):
/// tangle_mesh_fem sets quiet but does not capture, so pass-through is
/// byte-identical there. The triangulate path uses CaptureSink.
struct HostStderrSink;

impl ConsoleSink for HostStderrSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        eprintln!("{}", render_line(&event));
    }
}

/// The capi console sink for the triangulate path (issue #128, ADR 0031
/// amendment): captures every event line into a buffer, mirroring the
/// ConsoleCapture rdbuf redirect in vendor/tangle/tangle_c.cpp. The buffer
/// is discarded on success and on the ApiError paths (the vendor
/// catch(ApiError) discards the capture too); on a pipeline failure it
/// prefixes the reason line in the failure message.
#[derive(Default)]
struct CaptureSink {
    buffer: String,
}

impl ConsoleSink for CaptureSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        self.buffer.push_str(&render_line(&event));
        self.buffer.push('\n');
    }
}

/// The pinned x86-64 Default MXCSR word (ADR 0005).
#[cfg(target_arch = "x86_64")]
pub const MXCSR_DEFAULT: u32 = 0x1f80;

static CALL_LOCK: Mutex<()> = Mutex::new(());

/// The global call lock. A poisoned lock continues like std::mutex in C++:
/// the previous call panicked, this call still runs.
fn lock_call() -> MutexGuard<'static, ()> {
    match CALL_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[cfg(target_arch = "x86_64")]
mod mxcsr {
    /// Reads the current MXCSR word.
    pub fn read() -> u32 {
        let mut word: u32 = 0;
        let ptr: *mut u32 = &mut word;
        // SAFETY: stmxcsr writes the caller-provided 4-byte slot; the
        // pointer is a valid local for the whole asm block.
        unsafe {
            core::arch::asm!("stmxcsr [{0}]", in(reg) ptr, options(nostack, preserves_flags));
        }
        word
    }

    /// Writes the MXCSR word. The pinned default 0x1f80 and every tested
    /// matrix state are valid words (no reserved bits set).
    pub fn write(word: u32) {
        let ptr: *const u32 = &word;
        // SAFETY: ldmxcsr reads the caller-provided 4-byte slot.
        unsafe {
            core::arch::asm!("ldmxcsr [{0}]", in(reg) ptr, options(nostack, preserves_flags));
        }
    }
}

/// The MXCSR guard of ADR 0005: pins Default at the outermost FFI entry and
/// restores the exact host word on every return and error path (Drop).
#[cfg(target_arch = "x86_64")]
pub struct MxcsrGuard {
    saved: u32,
}

#[cfg(target_arch = "x86_64")]
impl MxcsrGuard {
    pub fn new() -> Self {
        let saved = mxcsr::read();
        mxcsr::write(MXCSR_DEFAULT);
        Self { saved }
    }
}

#[cfg(target_arch = "x86_64")]
impl Default for MxcsrGuard {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "x86_64")]
impl Drop for MxcsrGuard {
    fn drop(&mut self) {
        mxcsr::write(self.saved);
    }
}

/// Non-x86-64 targets have no MXCSR (ADR 0005 leaves them unproven); the
/// guard is a no-op there.
#[cfg(not(target_arch = "x86_64"))]
pub struct MxcsrGuard;

#[cfg(not(target_arch = "x86_64"))]
impl MxcsrGuard {
    pub fn new() -> Self {
        MxcsrGuard
    }
}

#[cfg(not(target_arch = "x86_64"))]
impl Default for MxcsrGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// The outcome of a call body: status code, message text and, on success,
/// the arrays to hand out.
struct CallOutcome<T> {
    code: c_int,
    message: String,
    arrays: Option<T>,
}

fn internal_outcome<T>(text: &str) -> CallOutcome<T> {
    CallOutcome {
        code: TANGLE_ERR_INTERNAL,
        message: text.to_string(),
        arrays: None,
    }
}

/// The one CallOutcome construction at the seam: the inner functions report
/// failures as ApiError, and only the extern wrappers assemble the outcome
/// shape.
fn outcome_of<T>(result: Result<T, ApiError>) -> CallOutcome<T> {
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
unsafe fn slice_of<'a, T>(pointer: *const T, len: usize) -> Option<&'a [T]> {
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

/// Hands a Vec out as a C array: NULL when empty (allocArray(0) in the C++
/// original), otherwise a boxed slice handed to the caller for
/// tangle_free_result to reclaim.
fn into_raw<T>(vec: Vec<T>) -> *mut T {
    if vec.is_empty() {
        return null_mut();
    }
    Box::into_raw(vec.into_boxed_slice()).cast()
}

/// Reclaims one array handed out by into_raw.
///
/// SAFETY: ptr must come from into_raw with exactly this len.
unsafe fn free_boxed<T>(pointer: *mut T, len: usize) {
    if len > 0 && !pointer.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, len)) });
    }
}

/// Duplicates the message as a NUL-terminated C string; NULL only if the
/// allocation failed (dupMessage in the C++ original).
fn dup_message(message: &str) -> *mut c_char {
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(message.len() + 1).is_err() {
        return null_mut();
    }
    bytes.extend_from_slice(message.as_bytes());
    bytes.push(0);
    Box::into_raw(bytes.into_boxed_slice()).cast()
}

/// Releases every library-owned array of a TangleResult and nulls the struct,
/// mirroring freeArrays in vendor/tangle/tangle_c.cpp.
fn free_result_arrays(result: &mut TangleResult) {
    let npoints = result.npoints.max(0) as usize;
    let npointattributes = result.npointattributes.max(0) as usize;
    let ntriangles = result.ntriangles.max(0) as usize;
    let nsegments = result.nsegments.max(0) as usize;
    let nedges = result.nedges.max(0) as usize;
    // SAFETY: every pointer was handed out by into_raw with exactly these
    // lengths, or is NULL.
    unsafe {
        free_boxed(result.pointlist, 2 * npoints);
        free_boxed(result.pointattributelist, npointattributes * npoints);
        free_boxed(result.pointmarkerlist, npoints);
        free_boxed(result.trianglelist, 3 * ntriangles);
        free_boxed(result.triangleattributelist, ntriangles);
        free_boxed(result.neighborlist, 3 * ntriangles);
        free_boxed(result.segmentlist, 2 * nsegments);
        free_boxed(result.segmentmarkerlist, nsegments);
        free_boxed(result.edgelist, 2 * nedges);
        free_boxed(result.edgemarkerlist, nedges);
        if !result.message.is_null() {
            let len = CStr::from_ptr(result.message).to_bytes_with_nul().len();
            free_boxed(result.message.cast::<u8>(), len);
        }
    }
    *result = TangleResult::default();
}

/// Releases every library-owned array of a TangleFemmResult and nulls the
/// struct.
fn free_femm_arrays(result: &mut TangleFemmResult) {
    let npoints = result.npoints.max(0) as usize;
    let ntriangles = result.ntriangles.max(0) as usize;
    let nsegments = result.nsegments.max(0) as usize;
    let nedges = result.nedges.max(0) as usize;
    let npbcpairs = result.npbcpairs.max(0) as usize;
    let nagedefs = result.nagedefs.max(0) as usize;
    // SAFETY: every pointer was handed out by into_raw/CString::into_raw with
    // exactly these lengths, or is NULL.
    unsafe {
        free_boxed(result.pointlist, 2 * npoints);
        free_boxed(result.pointmarkerlist, npoints);
        free_boxed(result.trianglelist, 3 * ntriangles);
        free_boxed(result.triangleattributelist, ntriangles);
        free_boxed(result.segmentlist, 2 * nsegments);
        free_boxed(result.segmentmarkerlist, nsegments);
        free_boxed(result.edgelist, 2 * nedges);
        free_boxed(result.pbclist, 3 * npbcpairs);
        if !result.agename.is_null() {
            for i in 0..nagedefs {
                if !result.agename.add(i).read().is_null() {
                    drop(CString::from_raw(result.agename.add(i).read()));
                }
            }
            free_boxed(result.agename, nagedefs);
        }
        free_boxed(result.ageformat, nagedefs);
        free_boxed(result.ageinnerangle, nagedefs);
        free_boxed(result.ageouterangle, nagedefs);
        free_boxed(result.ageri, nagedefs);
        free_boxed(result.agero, nagedefs);
        free_boxed(result.agetotalarclength, nagedefs);
        free_boxed(result.agecx, nagedefs);
        free_boxed(result.agecy, nagedefs);
        free_boxed(result.agen, nagedefs);
        let ring_len = if nagedefs > 0 && !result.ageringoffsets.is_null() {
            result.ageringoffsets.add(nagedefs).read().max(0) as usize
        } else {
            0
        };
        free_boxed(result.ageringnodes, ring_len);
        free_boxed(result.ageringoffsets, nagedefs + 1);
        if !result.message.is_null() {
            let len = CStr::from_ptr(result.message).to_bytes_with_nul().len();
            free_boxed(result.message.cast::<u8>(), len);
        }
    }
    *result = TangleFemmResult::default();
}

/// Fills a TangleResult from the exported arrays.
fn fill_result(result: &mut TangleResult, arrays: ResultArrays) {
    result.npoints = arrays.npoints;
    result.npointattributes = arrays.npointattributes;
    result.pointlist = into_raw(arrays.pointlist);
    result.pointmarkerlist = into_raw(arrays.pointmarkerlist);
    result.pointattributelist = arrays.pointattributelist.map_or(null_mut(), into_raw);
    result.ntriangles = arrays.ntriangles;
    result.ntriangleattributes = arrays.ntriangleattributes;
    result.trianglelist = into_raw(arrays.trianglelist);
    result.triangleattributelist = arrays.triangleattributelist.map_or(null_mut(), into_raw);
    result.neighborlist = arrays.neighborlist.map_or(null_mut(), into_raw);
    result.nsegments = arrays.nsegments;
    result.segmentlist = arrays.segmentlist.map_or(null_mut(), into_raw);
    result.segmentmarkerlist = arrays.segmentmarkerlist.map_or(null_mut(), into_raw);
    result.nedges = arrays.nedges;
    result.edgelist = arrays.edgelist.map_or(null_mut(), into_raw);
    result.edgemarkerlist = arrays.edgemarkerlist.map_or(null_mut(), into_raw);
}

/// Fills a TangleFemmResult from the exported arrays.
fn fill_femm_result(result: &mut TangleFemmResult, arrays: FemmArrays) {
    result.npoints = arrays.npoints;
    result.pointlist = into_raw(arrays.pointlist);
    result.pointmarkerlist = into_raw(arrays.pointmarkerlist);
    result.ntriangles = arrays.ntriangles;
    result.trianglelist = into_raw(arrays.trianglelist);
    result.triangleattributelist = into_raw(arrays.triangleattributelist);
    result.nsegments = arrays.nsegments;
    result.segmentlist = into_raw(arrays.segmentlist);
    result.segmentmarkerlist = into_raw(arrays.segmentmarkerlist);
    result.nedges = arrays.nedges;
    result.edgelist = into_raw(arrays.edgelist);
    result.npbcpairs = arrays.npbcpairs;
    result.pbclist = into_raw(arrays.pbclist);
    result.nagedefs = arrays.nagedefs;
    let names: Vec<*mut c_char> = arrays.agename.into_iter().map(CString::into_raw).collect();
    result.agename = into_raw(names);
    result.ageformat = into_raw(arrays.ageformat);
    result.ageinnerangle = into_raw(arrays.ageinnerangle);
    result.ageouterangle = into_raw(arrays.ageouterangle);
    result.ageri = into_raw(arrays.ageri);
    result.agero = into_raw(arrays.agero);
    result.agetotalarclength = into_raw(arrays.agetotalarclength);
    result.agecx = into_raw(arrays.agecx);
    result.agecy = into_raw(arrays.agecy);
    result.agen = into_raw(arrays.agen);
    result.ageringnodes = into_raw(arrays.ageringnodes);
    result.ageringoffsets = into_raw(arrays.ageringoffsets);
}

/// Assembles the triangulate failure message the way tangle_triangulate
/// assembles it from its ConsoleCapture buffer (issue #128): the captured
/// console lines, then the reason line unless the pipeline already reported
/// the reason at the failure site (reported_at_source, the quality-limit
/// case whose text the capture already carries), and the upstream fallback
/// when nothing was captured at all. A silent failure after warnings keeps
/// the warnings only, like the vendor capture.
fn pipeline_failure_message(captured: String, error: &TangleError) -> String {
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
fn triangulate_inner(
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
fn femm_inner(filename: *const c_char) -> Result<FemmArrays, ApiError> {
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

/// Writes the local result struct back into the caller's struct, prefix of
/// min(struct_size, sizeof) bytes (the append-only rule).
fn write_back_result(out: &mut TangleResult, local: &TangleResult) {
    let bytes = out.struct_size.min(size_of::<TangleResult>());
    let src: *const u8 = (local as *const TangleResult).cast();
    let dst: *mut u8 = (out as *mut TangleResult).cast();
    // SAFETY: both structs are valid for this many bytes of raw copy.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}

fn write_back_femm(out: &mut TangleFemmResult, local: &TangleFemmResult) {
    let bytes = out.struct_size.min(size_of::<TangleFemmResult>());
    let src: *const u8 = (local as *const TangleFemmResult).cast();
    let dst: *mut u8 = (out as *mut TangleFemmResult).cast();
    // SAFETY: both structs are valid for this many bytes of raw copy.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}

/// Meshes the PSLG held in memory (tangle_c.h: tangle_triangulate).
///
/// # Safety
///
/// The C contract of tangle_c.h: input and options point to caller-owned,
/// correctly initialized and sized structs and arrays (or are NULL where the
/// header allows it); out points to a caller-initialized TangleResult whose
/// arrays are released only by tangle_free_result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tangle_triangulate(
    input: *const TangleInput,
    options: *const c_char,
    out: *mut TangleResult,
) -> c_int {
    let _mxcsr = MxcsrGuard::new();
    let out = match unsafe { out.as_mut() } {
        Some(out) => out,
        None => return TANGLE_ERR_USAGE,
    };
    // Cannot even hold a message; the caller's struct stays untouched.
    if out.struct_size < size_of::<TangleResult>() {
        return TANGLE_ERR_USAGE;
    }
    let _lock = lock_call();
    let outcome = match catch_unwind(AssertUnwindSafe(|| triangulate_inner(input, options))) {
        Ok(result) => outcome_of(result),
        Err(_) => internal_outcome("Error: internal error.\n"),
    };
    let mut local = TangleResult {
        struct_size: out.struct_size,
        ..TangleResult::default()
    };
    if let Some(arrays) = outcome.arrays {
        fill_result(&mut local, arrays);
    }
    local.message = dup_message(&outcome.message);
    write_back_result(out, &local);
    outcome.code
}

/// Releases everything tangle_triangulate put into out (tangle_c.h:
/// tangle_free_result). Safe on an only-initialised struct and safe to call
/// twice.
///
/// # Safety
///
/// out points to a caller-initialized TangleResult or is NULL; the struct's
/// counts must be intact as the library wrote them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tangle_free_result(out: *mut TangleResult) {
    let out = match unsafe { out.as_mut() } {
        Some(out) => out,
        None => return,
    };
    if out.struct_size < size_of::<TangleResult>() {
        return;
    }
    let bytes = out.struct_size.min(size_of::<TangleResult>());
    let mut local = TangleResult::default();
    let src: *const u8 = (out as *const TangleResult).cast();
    let dst: *mut u8 = (&mut local as *mut TangleResult).cast();
    // SAFETY: raw copy of the caller's prefix into the local struct.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
    free_result_arrays(&mut local);
    local.struct_size = out.struct_size;
    let src: *const u8 = (&local as *const TangleResult).cast();
    let dst: *mut u8 = (out as *mut TangleResult).cast();
    // SAFETY: raw copy of the freed local struct back to the caller.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}

/// Meshes a FEMM input file (tangle_femm_c.h: tangle_femm_mesh).
///
/// # Safety
///
/// The C contract of tangle_femm_c.h: filename is NULL or a NUL-terminated
/// caller-owned string; out points to a caller-initialized TangleFemmResult
/// whose arrays are released only by tangle_femm_free_result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tangle_femm_mesh(
    filename: *const c_char,
    out: *mut TangleFemmResult,
) -> c_int {
    let _mxcsr = MxcsrGuard::new();
    let out = match unsafe { out.as_mut() } {
        Some(out) => out,
        None => return TANGLE_ERR_USAGE,
    };
    if out.struct_size < size_of::<TangleFemmResult>() {
        return TANGLE_ERR_USAGE;
    }
    let _lock = lock_call();
    let outcome = match catch_unwind(AssertUnwindSafe(|| femm_inner(filename))) {
        Ok(result) => outcome_of(result),
        Err(_) => internal_outcome("Error: internal error.\n"),
    };
    let mut local = TangleFemmResult {
        struct_size: out.struct_size,
        ..TangleFemmResult::default()
    };
    if let Some(arrays) = outcome.arrays {
        fill_femm_result(&mut local, arrays);
    }
    local.message = dup_message(&outcome.message);
    write_back_femm(out, &local);
    outcome.code
}

/// Releases everything tangle_femm_mesh put into out (tangle_femm_c.h:
/// tangle_femm_free_result).
///
/// # Safety
///
/// out points to a caller-initialized TangleFemmResult or is NULL; the
/// struct's counts must be intact as the library wrote them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tangle_femm_free_result(out: *mut TangleFemmResult) {
    let out = match unsafe { out.as_mut() } {
        Some(out) => out,
        None => return,
    };
    if out.struct_size < size_of::<TangleFemmResult>() {
        return;
    }
    let bytes = out.struct_size.min(size_of::<TangleFemmResult>());
    let mut local = TangleFemmResult::default();
    let src: *const u8 = (out as *const TangleFemmResult).cast();
    let dst: *mut u8 = (&mut local as *mut TangleFemmResult).cast();
    // SAFETY: raw copy of the caller's prefix into the local struct.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
    free_femm_arrays(&mut local);
    local.struct_size = out.struct_size;
    let src: *const u8 = (&local as *const TangleFemmResult).cast();
    let dst: *mut u8 = (out as *mut TangleFemmResult).cast();
    // SAFETY: raw copy of the freed local struct back to the caller.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}

#[cfg(test)]
mod console_capture_tests {
    //! The compat-rung console capture (issue #128, ADR 0031 amendment):
    //! the triangulate path captures every event line like the vendor
    //! ConsoleCapture, and the failure message assembles from the buffer.

    use super::*;

    #[test]
    fn capture_sink_buffers_rendered_lines_in_order() {
        let mut sink = CaptureSink::default();
        sink.emit(LineEvent::MinAngleClamped {
            requested: 61.0,
            limit: 33.8,
        });
        sink.emit(LineEvent::PointsNotInserted { count: 1 });
        assert_eq!(
            sink.buffer,
            "Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit; clamping to 33.8.\nWarning: 1 point could not be inserted (duplicate or unlocatable); left unconnected.\n"
        );
    }

    #[test]
    fn failure_message_prefixes_the_captured_lines() {
        let error = TangleError::Mesh("Error: no mesh was generated.".to_string());
        assert_eq!(
            pipeline_failure_message("Warning: x.\n".to_string(), &error),
            "Warning: x.\nError: no mesh was generated.\n"
        );
    }

    #[test]
    fn failure_message_does_not_duplicate_a_pre_reported_reason() {
        let error = TangleError::QualityLimit("Error: quality refinement stopped.".to_string());
        assert_eq!(
            pipeline_failure_message("Error: quality refinement stopped.\n".to_string(), &error),
            "Error: quality refinement stopped.\n"
        );
    }

    #[test]
    fn failure_message_falls_back_only_when_nothing_was_captured() {
        let silent = TangleError::Mesh(String::new());
        assert_eq!(
            pipeline_failure_message(String::new(), &silent),
            "Error: meshing failed.\n"
        );
        assert_eq!(
            pipeline_failure_message("Warning: x.\n".to_string(), &silent),
            "Warning: x.\n"
        );
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    //! The permanent C1 MXCSR gate (ADR 0005, issue #42): the pinned matrix
    //! of nondefault states, complete-dump invariance against the guarded
    //! Default result, exact host-word restoration on every return and error
    //! path, and the reader sticky-flag fixtures. The unsafe state setters
    //! live here because this is the crate's unsafe module.

    use super::*;
    use crate::abi::TANGLE_ERR_MESH;
    use crate::abi::TANGLE_ERR_OPTION;
    use crate::abi::TANGLE_ERR_PARSE;
    use meshew_io::mesh::TangleStatus;

    /// The pinned matrix of ADR 0005: Default, FTZ, DAZ, FTZ|DAZ, round-down,
    /// round-up, round-toward-zero, round-down|FTZ|DAZ.
    const MXCSR_STATES: [u32; 8] = [
        0x1f80, 0x9f80, 0x1fc0, 0x9fc0, 0x3f80, 0x5f80, 0x7f80, 0xbfc0,
    ];

    fn fixture_path(name: &str) -> String {
        format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// Reads a library-owned message back as bytes.
    ///
    /// SAFETY: pointer must be null or a NUL-terminated library-owned buffer.
    unsafe fn message_bytes(pointer: *const c_char) -> Vec<u8> {
        if pointer.is_null() {
            Vec::new()
        } else {
            // SAFETY: caller-checked NUL-terminated library-owned buffer.
            unsafe { CStr::from_ptr(pointer) }.to_bytes().to_vec()
        }
    }

    fn append_f64s(dump: &mut Vec<u8>, pointer: *const f64, len: usize) {
        // SAFETY: library-owned array with exactly len elements, or NULL.
        let slice = unsafe { slice_of(pointer, len) }.unwrap_or(&[]);
        for value in slice {
            dump.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }

    fn append_i32s(dump: &mut Vec<u8>, pointer: *const c_int, len: usize) {
        // SAFETY: library-owned array with exactly len elements, or NULL.
        let slice = unsafe { slice_of(pointer, len) }.unwrap_or(&[]);
        for value in slice {
            dump.extend_from_slice(&value.to_le_bytes());
        }
    }

    /// The complete dump of a tangle_femm_mesh call: status, every count,
    /// every array (f64 bits included) and the message text.
    fn femm_dump(filename: &str) -> Vec<u8> {
        let mut out = TangleFemmResult {
            struct_size: size_of::<TangleFemmResult>(),
            ..TangleFemmResult::default()
        };
        let filename = CString::new(filename).unwrap();
        // SAFETY: out is a properly initialized TangleFemmResult.
        let rc = unsafe { tangle_femm_mesh(filename.as_ptr(), &mut out) };
        let mut dump = Vec::new();
        dump.extend_from_slice(&rc.to_le_bytes());
        for count in [
            out.npoints,
            out.ntriangles,
            out.nsegments,
            out.nedges,
            out.npbcpairs,
            out.nagedefs,
        ] {
            dump.extend_from_slice(&count.to_le_bytes());
        }
        append_f64s(&mut dump, out.pointlist, 2 * out.npoints.max(0) as usize);
        append_i32s(&mut dump, out.pointmarkerlist, out.npoints.max(0) as usize);
        append_i32s(
            &mut dump,
            out.trianglelist,
            3 * out.ntriangles.max(0) as usize,
        );
        append_f64s(
            &mut dump,
            out.triangleattributelist,
            out.ntriangles.max(0) as usize,
        );
        append_i32s(
            &mut dump,
            out.segmentlist,
            2 * out.nsegments.max(0) as usize,
        );
        append_i32s(
            &mut dump,
            out.segmentmarkerlist,
            out.nsegments.max(0) as usize,
        );
        append_i32s(&mut dump, out.edgelist, 2 * out.nedges.max(0) as usize);
        append_i32s(&mut dump, out.pbclist, 3 * out.npbcpairs.max(0) as usize);
        append_i32s(&mut dump, out.ageformat, out.nagedefs.max(0) as usize);
        append_i32s(&mut dump, out.agen, out.nagedefs.max(0) as usize);
        append_i32s(&mut dump, out.ageringnodes, {
            let nagedefs = out.nagedefs.max(0) as usize;
            if nagedefs > 0 && !out.ageringoffsets.is_null() {
                unsafe { out.ageringoffsets.add(nagedefs).read().max(0) as usize }
            } else {
                0
            }
        });
        // SAFETY: library-owned message buffer.
        dump.extend(unsafe { message_bytes(out.message) });
        // SAFETY: out was filled by tangle_femm_mesh above.
        unsafe { tangle_femm_free_result(&mut out) };
        dump
    }

    /// The complete dump of a tangle_triangulate call on the square-with-
    /// quality model, exercising the in-memory pipeline path.
    fn triangulate_dump() -> Vec<u8> {
        const PTS: [f64; 8] = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        const SEGS: [c_int; 8] = [0, 1, 1, 2, 2, 3, 3, 0];
        let input = TangleInput {
            struct_size: size_of::<TangleInput>(),
            pointlist: PTS.as_ptr(),
            npoints: 4,
            segmentlist: SEGS.as_ptr(),
            nsegments: 4,
            ..TangleInput::default()
        };
        let mut out = TangleResult {
            struct_size: size_of::<TangleResult>(),
            ..TangleResult::default()
        };
        let options = CString::new("pq30a0.05enA").unwrap();
        // SAFETY: out is a properly initialized TangleResult; input points
        // to a caller-owned, initialized TangleInput.
        let rc = unsafe { tangle_triangulate(&input, options.as_ptr(), &mut out) };
        assert_eq!(rc, TANGLE_OK);
        let mut dump = Vec::new();
        dump.extend_from_slice(&out.npoints.to_le_bytes());
        dump.extend_from_slice(&out.ntriangles.to_le_bytes());
        dump.extend_from_slice(&out.nedges.to_le_bytes());
        append_f64s(&mut dump, out.pointlist, 2 * out.npoints.max(0) as usize);
        append_i32s(&mut dump, out.pointmarkerlist, out.npoints.max(0) as usize);
        append_i32s(
            &mut dump,
            out.trianglelist,
            3 * out.ntriangles.max(0) as usize,
        );
        append_f64s(
            &mut dump,
            out.triangleattributelist,
            out.ntriangles.max(0) as usize,
        );
        append_i32s(
            &mut dump,
            out.neighborlist,
            3 * out.ntriangles.max(0) as usize,
        );
        append_i32s(
            &mut dump,
            out.segmentlist,
            2 * out.nsegments.max(0) as usize,
        );
        append_i32s(
            &mut dump,
            out.segmentmarkerlist,
            out.nsegments.max(0) as usize,
        );
        append_i32s(&mut dump, out.edgelist, 2 * out.nedges.max(0) as usize);
        append_i32s(&mut dump, out.edgemarkerlist, out.nedges.max(0) as usize);
        // SAFETY: out was filled by tangle_triangulate above.
        unsafe { tangle_free_result(&mut out) };
        dump
    }

    #[test]
    fn mxcsr_matrix_femm_invariance_and_restoration() {
        // Success paths (both MXCSR fixtures), a parse refusal and a missing
        // base: restoration is verified on every return and error path.
        let missing = format!(
            "{}/meshew-capi-mxcsr-missing-{}",
            std::env::temp_dir().display(),
            std::process::id()
        );
        let cases = [
            fixture_path("wedge-reader.fem"),
            fixture_path("reader-sticky-flags.fem"),
            format!(
                "{}/../meshew/tests/fixtures/readers/pbc-refusal.fem",
                env!("CARGO_MANIFEST_DIR")
            ),
            missing,
        ];
        for case in &cases {
            mxcsr::write(MXCSR_DEFAULT);
            let reference = femm_dump(case);
            for state in MXCSR_STATES {
                mxcsr::write(state);
                let dump = femm_dump(case);
                let restored = mxcsr::read();
                assert_eq!(
                    restored, state,
                    "exact host word restored ({case}, state {state:#x})"
                );
                assert_eq!(
                    dump, reference,
                    "complete dump invariant ({case}, state {state:#x})"
                );
            }
            mxcsr::write(MXCSR_DEFAULT);
        }
    }

    #[test]
    fn mxcsr_matrix_triangulate_invariance_and_restoration() {
        mxcsr::write(MXCSR_DEFAULT);
        let reference = triangulate_dump();
        for state in MXCSR_STATES {
            mxcsr::write(state);
            let dump = triangulate_dump();
            let restored = mxcsr::read();
            assert_eq!(
                restored, state,
                "exact host word restored (state {state:#x})"
            );
            assert_eq!(
                dump, reference,
                "complete dump invariant (state {state:#x})"
            );
        }
        mxcsr::write(MXCSR_DEFAULT);
    }

    #[test]
    fn mxcsr_restored_with_preexisting_sticky_flags() {
        // The prototype's open question (ADR 0005 consequences): preexisting
        // exception-flag combinations. These words carry set sticky flags
        // through the guarded call.
        for word in [0x1f80 | 0x20, 0x1f80 | 0x3f, 0x9fc0 | 0x3f] {
            mxcsr::write(word);
            let dump = femm_dump(&fixture_path("wedge-reader.fem"));
            assert_eq!(
                mxcsr::read(),
                word,
                "exact host word incl. sticky flags restored ({word:#x})"
            );
            assert_eq!(&dump[..4], &0i32.to_le_bytes());
        }
        mxcsr::write(MXCSR_DEFAULT);
    }

    #[test]
    fn reader_sticky_flag_fixture_raises_flags_unguarded() {
        // Control for the matrix above: the unguarded core reader on this
        // fixture must raise sticky exception flags, so exact restoration is
        // a real property of the guard, not of an FP-quiet reader.
        let _lock = lock_call();
        mxcsr::write(MXCSR_DEFAULT); // clears the sticky flags
        let mut mesh = Mesh::default();
        let mut opts = Options::default();
        let result = read_fem_file(
            &fixture_path("reader-sticky-flags.fem"),
            &mut mesh,
            &mut opts,
            &mut HostStderrSink,
        );
        assert!(result.is_ok());
        let after = mxcsr::read();
        assert_ne!(
            after, MXCSR_DEFAULT,
            "the reader must raise sticky exception flags (got {after:#x})"
        );
        mxcsr::write(MXCSR_DEFAULT);
    }

    #[test]
    fn wedge_reader_is_rounding_sensitive_without_the_guard() {
        // Control for the matrix above: the unguarded core reader on the
        // wedge-reader fixture produces different arc points under
        // round-down than under Default, so the dump invariance above is
        // the guard's work (the ADR 0005 prototype's finding).
        let _lock = lock_call();
        let read_vertices = |state: u32| -> Vec<u8> {
            mxcsr::write(state);
            let mut mesh = Mesh::default();
            let mut opts = Options::default();
            read_fem_file(
                &fixture_path("wedge-reader.fem"),
                &mut mesh,
                &mut opts,
                &mut HostStderrSink,
            )
            .unwrap();
            let mut dump = Vec::new();
            for point in &mesh.vertices {
                dump.extend_from_slice(&point.x.to_bits().to_le_bytes());
                dump.extend_from_slice(&point.y.to_bits().to_le_bytes());
            }
            dump
        };
        let reference = read_vertices(MXCSR_DEFAULT);
        let round_down = read_vertices(0x3f80);
        mxcsr::write(MXCSR_DEFAULT);
        assert_ne!(
            reference, round_down,
            "the wedge-reader arc points must be rounding-sensitive without the guard"
        );
    }

    #[test]
    fn status_codes_map_to_the_upstream_values() {
        assert_eq!(TANGLE_OK, TangleStatus::TangleOk as c_int);
        assert_eq!(TANGLE_ERR_USAGE, TangleStatus::TangleErrUsage as c_int);
        assert_eq!(TANGLE_ERR_NO_FILE, TangleStatus::TangleErrNoFile as c_int);
        assert_eq!(TANGLE_ERR_PARSE, TangleStatus::TangleErrParse as c_int);
        assert_eq!(TANGLE_ERR_MESH, TangleStatus::TangleErrMesh as c_int);
        assert_eq!(TANGLE_ERR_OPTION, TangleStatus::TangleErrOption as c_int);
    }
}
