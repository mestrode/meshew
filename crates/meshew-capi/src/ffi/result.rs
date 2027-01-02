// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Result conversion of the capi (issue #131: split out of ffi.rs): the
//! raw array hand-out and reclaim, the result struct fills and the
//! write-back into the caller's structs.

use crate::abi::TangleFemmResult;
use crate::abi::TangleResult;
use crate::convert::FemmArrays;
use crate::convert::ResultArrays;
use std::ffi::CStr;
use std::ffi::CString;
use std::ffi::c_char;
use std::mem::size_of;
use std::ptr::copy_nonoverlapping;
use std::ptr::null_mut;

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
pub(super) fn dup_message(message: &str) -> *mut c_char {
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
pub(super) fn free_result_arrays(result: &mut TangleResult) {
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
pub(super) fn free_femm_arrays(result: &mut TangleFemmResult) {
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
pub(super) fn fill_result(result: &mut TangleResult, arrays: ResultArrays) {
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
pub(super) fn fill_femm_result(result: &mut TangleFemmResult, arrays: FemmArrays) {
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

/// Writes the local result struct back into the caller's struct, prefix of
/// min(struct_size, sizeof) bytes (the append-only rule).
pub(super) fn write_back_result(out: &mut TangleResult, local: &TangleResult) {
    let bytes = out.struct_size.min(size_of::<TangleResult>());
    let src: *const u8 = (local as *const TangleResult).cast();
    let dst: *mut u8 = (out as *mut TangleResult).cast();
    // SAFETY: both structs are valid for this many bytes of raw copy.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}

pub(super) fn write_back_femm(out: &mut TangleFemmResult, local: &TangleFemmResult) {
    let bytes = out.struct_size.min(size_of::<TangleFemmResult>());
    let src: *const u8 = (local as *const TangleFemmResult).cast();
    let dst: *mut u8 = (out as *mut TangleFemmResult).cast();
    // SAFETY: both structs are valid for this many bytes of raw copy.
    unsafe { copy_nonoverlapping(src, dst, bytes) };
}
