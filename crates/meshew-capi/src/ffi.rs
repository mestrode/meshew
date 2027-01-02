// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The unsafe facade of the meshew-capi crate (ADR 0001, ADR 0002,
//! issue #42): the four extern "C" entry points and the global call lock,
//! in front of the private concern modules mxcsr, sinks, result and inner
//! (ADR 0030, issue #131). Every unsafe operation of the compat surface
//! lives in this module group; the safe modules (abi, switches, convert)
//! carry their own #![forbid(unsafe_code)].
//!
//! # MXCSR guard (ADR 0005)
//!
//! The pinned x86-64 Default word 0x1f80 is established at the outermost FFI
//! entry, before any Rust floating-point operation, and the exact host word
//! is restored on every return and error path, including panics (the guard
//! is a Drop type). Guarded results are invariant under the tested nondefault
//! states; the permanent test matrix lives in the mxcsr module's test
//! suite. Non-x86-64 targets have no guard (ADR 0005 leaves them unproven).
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

mod inner;
mod mxcsr;
mod result;
mod sinks;

use crate::abi::TANGLE_ERR_USAGE;
use crate::abi::TangleFemmResult;
use crate::abi::TangleInput;
use crate::abi::TangleResult;
use crate::abi::c_int;
use inner::femm_inner;
use inner::internal_outcome;
use inner::outcome_of;
use inner::triangulate_inner;
use mxcsr::MxcsrGuard;
use result::dup_message;
use result::fill_femm_result;
use result::fill_result;
use result::free_femm_arrays;
use result::free_result_arrays;
use result::write_back_femm;
use result::write_back_result;
use std::ffi::c_char;
use std::mem::size_of;
use std::panic::AssertUnwindSafe;
use std::panic::catch_unwind;
use std::ptr::copy_nonoverlapping;
use std::sync::Mutex;
use std::sync::MutexGuard;

static CALL_LOCK: Mutex<()> = Mutex::new(());

/// The global call lock. A poisoned lock continues like std::mutex in C++:
/// the previous call panicked, this call still runs.
fn lock_call() -> MutexGuard<'static, ()> {
    match CALL_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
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
