// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The compat behavior harnesses of issue #42: the R14 reason texts (the
//! "Error:" lines the host captures) and the R15 open-retry policy, plus the
//! tangle_triangulate/tangle_femm_mesh round-trips. The upstream selftest
//! (tangle_c_test.c) remains the authoritative compat gate; these pin the
//! behaviors that are cheap to assert in-process.

use meshew_capi::TANGLE_ERR_NO_FILE;
use meshew_capi::TANGLE_ERR_OPTION;
use meshew_capi::TANGLE_ERR_PARSE;
use meshew_capi::TANGLE_ERR_USAGE;
use meshew_capi::TANGLE_OK;
use meshew_capi::TangleFemmResult;
use meshew_capi::TangleInput;
use meshew_capi::TangleResult;
use meshew_capi::tangle_femm_free_result;
use meshew_capi::tangle_femm_mesh;
use meshew_capi::tangle_free_result;
use meshew_capi::tangle_triangulate;
use std::ffi::CString;
use std::fs;
use std::mem::size_of;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use std::time::Instant;

fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn readers_fixture(name: &str) -> String {
    format!(
        "{}/../meshew/tests/fixtures/readers/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("meshew-capi-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Calls tangle_femm_mesh and returns the status, the message text and the
/// result struct (to be freed by the caller through free_femm).
fn femm_call(filename: &str) -> (i32, String, TangleFemmResult) {
    let mut out = TangleFemmResult {
        struct_size: size_of::<TangleFemmResult>(),
        ..TangleFemmResult::default()
    };
    let name = CString::new(filename).unwrap();
    // SAFETY: out is a properly initialized TangleFemmResult; the arrays it
    // holds are released only through tangle_femm_free_result below.
    let rc = unsafe { tangle_femm_mesh(name.as_ptr(), &mut out) };
    let message = if out.message.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(out.message) }
            .to_string_lossy()
            .into_owned()
    };
    (rc, message, out)
}

/// Releases a TangleFemmResult.
fn free_femm(out: &mut TangleFemmResult) {
    // SAFETY: the struct was filled by tangle_femm_mesh or only initialized.
    unsafe { tangle_femm_free_result(out) };
}

/// Calls tangle_triangulate on the given input.
fn triangulate(input: &TangleInput, options: &str) -> (i32, String, TangleResult) {
    let mut out = TangleResult {
        struct_size: size_of::<TangleResult>(),
        ..TangleResult::default()
    };
    let options = CString::new(options).unwrap();
    // SAFETY: out is a properly initialized TangleResult; input points to a
    // caller-owned, initialized TangleInput.
    let rc = unsafe { tangle_triangulate(input, options.as_ptr(), &mut out) };
    let message = if out.message.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(out.message) }
            .to_string_lossy()
            .into_owned()
    };
    (rc, message, out)
}

/// Releases a TangleResult.
fn free_result(out: &mut TangleResult) {
    // SAFETY: the struct was filled by tangle_triangulate or only initialized.
    unsafe { tangle_free_result(out) };
}

fn message_of(out: &TangleResult) -> String {
    if out.message.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(out.message) }
            .to_string_lossy()
            .into_owned()
    }
}

// ---- R14: the failure reason texts ----------------------------------------

#[test]
fn femm_no_file_reason_text() {
    let dir = temp_dir("nofile");
    let base = dir.join("no-such-base").to_string_lossy().into_owned();
    let (rc, message, mut out) = femm_call(&base);
    assert_eq!(rc, TANGLE_ERR_NO_FILE);
    assert_eq!(message, format!("Could not find .fem file for: {base}\n"));
    assert_eq!(out.npoints, 0);
    assert!(out.pointlist.is_null());
    free_femm(&mut out);
}

#[test]
fn femm_parse_refusal_reason_text() {
    let dir = temp_dir("parse");
    let file = dir.join("refusal.fem");
    fs::copy(readers_fixture("pbc-refusal.fem"), &file).unwrap();
    let (rc, message, mut out) = femm_call(&file.to_string_lossy());
    assert_eq!(rc, TANGLE_ERR_PARSE);
    assert_eq!(
        message,
        "Error: periodic boundary 'pair' is assigned to 1 segments; it must be on exactly two, one per side.\n"
    );
    assert_eq!(out.npoints, 0);
    free_femm(&mut out);
}

#[test]
fn femm_reader_refusal_reason_text() {
    let dir = temp_dir("readerrefusal");
    let file = dir.join("badring.fem");
    fs::copy(readers_fixture("age-bad-ring.fem"), &file).unwrap();
    let (rc, message, mut out) = femm_call(&file.to_string_lossy());
    assert_eq!(rc, TANGLE_ERR_PARSE);
    assert_eq!(
        message,
        "Error: air-gap boundary 'gap' cannot form a sliding band: it spans 50 degrees, which does not tile a full circle (360 / span must be a whole number of copies).\n"
    );
    assert_eq!(out.ntriangles, 0);
    free_femm(&mut out);
}

#[test]
fn femm_mesh_failure_reason_text() {
    let dir = temp_dir("meshfail");
    let file = dir.join("noarea.fem");
    fs::copy(readers_fixture("first-arc.fem"), &file).unwrap();
    let (rc, message, mut out) = femm_call(&file.to_string_lossy());
    assert_eq!(rc, 4);
    assert_eq!(
        message,
        "Error: no mesh was generated - the input encloses no area.\nCheck for points that are all collinear or coincident, or for\nboundary segments that do not enclose a region.\n"
    );
    assert_eq!(out.ntriangles, 0);
    free_femm(&mut out);
}

#[test]
fn femm_bad_call_reason_texts() {
    // NULL filename.
    let mut out = TangleFemmResult {
        struct_size: size_of::<TangleFemmResult>(),
        ..TangleFemmResult::default()
    };
    // SAFETY: out is properly initialized; filename is NULL by intent.
    let rc = unsafe { tangle_femm_mesh(std::ptr::null(), &mut out) };
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(!out.message.is_null());
    free_femm(&mut out);
    // NULL out.
    let name = CString::new("x").unwrap();
    // SAFETY: the NULL out pointer is the bad call under test.
    assert_eq!(
        unsafe { tangle_femm_mesh(name.as_ptr(), std::ptr::null_mut()) },
        TANGLE_ERR_USAGE
    );
    // out not initialised: the caller's struct stays untouched.
    let mut raw = TangleFemmResult {
        struct_size: 0,
        ..TangleFemmResult::default()
    };
    // SAFETY: the uninitialized out struct is the bad call under test.
    let rc = unsafe { tangle_femm_mesh(name.as_ptr(), &mut raw) };
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(raw.message.is_null());
}

// ---- input resolution (shared core reader path) ----------------------------

#[test]
fn femm_bare_base_probe_order_and_full_filename_honored() {
    let dir = temp_dir("probe");
    // A bare base with both .fem and .fee present resolves .fem first.
    fs::copy(fixture("wedge-reader.fem"), dir.join("model.fem")).unwrap();
    fs::copy(readers_fixture("pbc-refusal.fem"), dir.join("model.fee")).unwrap();
    let base = dir.join("model").to_string_lossy().into_owned();
    let (rc, _message, mut out) = femm_call(&base);
    assert_eq!(rc, TANGLE_OK, "the .fem must be probed first");
    assert!(out.npoints > 0);
    free_femm(&mut out);
    // With only the .fee present, it resolves and its parse refusal surfaces.
    fs::remove_file(dir.join("model.fem")).unwrap();
    let (rc, message, mut out) = femm_call(&base);
    assert_eq!(rc, TANGLE_ERR_PARSE);
    assert!(message.starts_with("Error: periodic boundary"));
    free_femm(&mut out);
    // A full filename is honored as-is: the refusal .fee is not re-probed.
    let full = dir.join("model.fee").to_string_lossy().into_owned();
    let (rc, _message, mut out) = femm_call(&full);
    assert_eq!(rc, TANGLE_ERR_PARSE);
    free_femm(&mut out);
    // A full name with a non-FEMM extension is treated as a bare base.
    fs::copy(fixture("wedge-reader.fem"), dir.join("model.txt.fem")).unwrap();
    let txt = dir.join("model.txt").to_string_lossy().into_owned();
    let (rc, _message, mut out) = femm_call(&txt);
    assert_eq!(rc, TANGLE_OK, "model.txt probes model.txt.fem");
    free_femm(&mut out);
}

// ---- R15: the bounded open-retry policy -------------------------------------

/// Makes the input unopenable for the retry window by binding a Unix domain
/// socket at the .fem path: open(2) fails with ENXIO on every host and every
/// user (a permission trick would not stop root), while the existence probe
/// still succeeds, so the full 8-attempt backoff runs before the failure.
/// This is the controlled stand-in for a host-locked file (R15).
#[cfg(unix)]
#[test]
fn femm_open_retry_backoff_then_failure() {
    let dir = temp_dir("locked");
    let full = dir.join("locked.fem");
    let _listener = std::os::unix::net::UnixListener::bind(&full).unwrap();
    let full_str = full.to_string_lossy().into_owned();
    let started = Instant::now();
    let (rc, message, mut out) = femm_call(&full_str);
    let elapsed = started.elapsed();
    assert_eq!(rc, TANGLE_ERR_PARSE);
    assert_eq!(message, format!("Cannot open {full_str}\n"));
    // 8 attempts with backoff 25+50+100+200+400+400+400 ms.
    assert!(
        elapsed >= Duration::from_millis(1500),
        "the retry policy must ride out transient locks (took {elapsed:?})"
    );
    free_femm(&mut out);
}

#[cfg(unix)]
#[test]
fn femm_open_retry_succeeds_when_the_file_appears() {
    let dir = temp_dir("retryok");
    let full = dir.join("late.fem");
    let listener = std::os::unix::net::UnixListener::bind(&full).unwrap();
    let full_str = full.to_string_lossy().into_owned();
    let unlock = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        drop(listener);
        fs::remove_file(&full).unwrap();
        fs::copy(
            format!(
                "{}/tests/fixtures/wedge-reader.fem",
                env!("CARGO_MANIFEST_DIR")
            ),
            &full,
        )
        .unwrap();
    });
    let started = Instant::now();
    let (rc, _message, mut out) = femm_call(&full_str);
    unlock.join().unwrap();
    assert_eq!(rc, TANGLE_OK, "the retry must succeed once the file opens");
    assert!(out.npoints > 0);
    assert!(started.elapsed() >= Duration::from_millis(25));
    free_femm(&mut out);
}

// ---- tangle_femm_mesh round-trip ---------------------------------------------

#[test]
fn femm_success_roundtrip_and_free() {
    let (rc, message, mut out) = femm_call(&fixture("wedge-reader.fem"));
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(message, "");
    assert!(!out.message.is_null());
    assert!(out.npoints > 3);
    assert!(!out.triangleattributelist.is_null());
    assert!(!out.pointlist.is_null());
    assert!(!out.trianglelist.is_null());
    assert!(!out.segmentlist.is_null());
    assert!(!out.edgelist.is_null());
    assert_eq!(out.npbcpairs, 0);
    assert_eq!(out.nagedefs, 0);
    assert!(out.agename.is_null());
    // Free nulls everything and is safe twice.
    free_femm(&mut out);
    assert!(out.pointlist.is_null());
    assert_eq!(out.npoints, 0);
    free_femm(&mut out);
}

// ---- tangle_triangulate sanity (the upstream selftest remains the gate) ------

const PTS: [f64; 8] = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0];
const SEGS: [i32; 8] = [0, 1, 1, 2, 2, 3, 3, 0];

fn square_input() -> TangleInput {
    TangleInput {
        struct_size: size_of::<TangleInput>(),
        pointlist: PTS.as_ptr(),
        npoints: 4,
        segmentlist: SEGS.as_ptr(),
        nsegments: 4,
        ..TangleInput::default()
    }
}

#[test]
fn triangulate_square_success_points_only_and_free() {
    let input = square_input();
    let (rc, message, mut out) = triangulate(&input, "pq30");
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(message, "");
    assert!(out.npoints >= 4);
    assert!(out.ntriangles > 0);
    assert!(!out.segmentlist.is_null());
    free_result(&mut out);
    assert!(out.pointlist.is_null());
    free_result(&mut out);

    // Points only: no p, segments ignored, two triangles.
    let (rc, _message, mut out) = triangulate(&input, "");
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(out.ntriangles, 2);
    assert_eq!(out.nsegments, 0);
    assert!(out.segmentlist.is_null());
    free_result(&mut out);

    // NULL options: points only.
    let mut out = TangleResult {
        struct_size: size_of::<TangleResult>(),
        ..TangleResult::default()
    };
    // SAFETY: out is properly initialized; input is a valid TangleInput.
    let rc = unsafe { tangle_triangulate(&input, std::ptr::null(), &mut out) };
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(out.ntriangles, 2);
    free_result(&mut out);
}

#[test]
fn triangulate_refusals_and_usage_errors() {
    let input = square_input();
    // Refused switches carry the exact compat texts.
    let (rc, message, mut out) = triangulate(&input, "pr");
    assert_eq!(rc, TANGLE_ERR_OPTION);
    assert_eq!(
        message,
        "Error: switch 'r' is not supported (tangle does not implement refining an existing mesh).\n"
    );
    free_result(&mut out);
    // 1-based indices are refused.
    let mut bad = square_input();
    bad.segmentlist = [1, 2, 2, 3, 3, 4, 4, 1].as_ptr();
    let (rc, message, mut out) = triangulate(&bad, "pq30");
    assert_eq!(rc, 3);
    assert!(message.contains("references vertex 4"));
    free_result(&mut out);
    // Two points: mesh failure with text.
    let mut two = square_input();
    two.npoints = 2;
    two.nsegments = 0;
    let (rc, message, mut out) = triangulate(&two, "p");
    assert_eq!(rc, 4);
    assert!(message.contains("at least 3"));
    free_result(&mut out);
    // NaN coordinate.
    let nan_pts: [f64; 8] = [0.0, 0.0, 1.0, f64::NAN, 1.0, 1.0, 0.0, 1.0];
    let mut nan = square_input();
    nan.pointlist = nan_pts.as_ptr();
    let (rc, message, mut out) = triangulate(&nan, "p");
    assert_eq!(rc, 3);
    assert!(message.contains("not a finite number"));
    free_result(&mut out);
    // NULL in.
    let mut out = TangleResult {
        struct_size: size_of::<TangleResult>(),
        ..TangleResult::default()
    };
    // SAFETY: out is properly initialized; the NULL input is the bad call.
    let rc = unsafe { tangle_triangulate(std::ptr::null(), std::ptr::null(), &mut out) };
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(!out.message.is_null());
    free_result(&mut out);
    // out not initialised: the caller's struct stays untouched.
    let mut uninit = TangleResult {
        struct_size: 0,
        ..TangleResult::default()
    };
    // SAFETY: the uninitialized out struct is the bad call under test.
    let rc = unsafe { tangle_triangulate(&input, std::ptr::null(), &mut uninit) };
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(
        uninit.message.is_null(),
        "the caller's struct stays untouched"
    );
    // NULL out.
    // SAFETY: the NULL out pointer is the bad call under test.
    assert_eq!(
        unsafe { tangle_triangulate(&input, std::ptr::null(), std::ptr::null_mut()) },
        TANGLE_ERR_USAGE
    );
    // Negative count.
    let mut negative = square_input();
    negative.npoints = -1;
    let (rc, message, mut out) = triangulate(&negative, "p");
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(message.contains("negative"));
    free_result(&mut out);
    // NULL pointlist.
    let mut nulllist = square_input();
    nulllist.pointlist = std::ptr::null();
    let (rc, message, mut out) = triangulate(&nulllist, "p");
    assert_eq!(rc, TANGLE_ERR_USAGE);
    assert!(message.contains("pointlist is NULL"));
    free_result(&mut out);
    assert_eq!(message_of(&out), "");
}

// ---- ConsoleCapture parity (issue #128) -------------------------------------

#[test]
fn triangulate_failure_message_prefixes_captured_warnings() {
    // q61 clamps with a non-gated warning inside parse_options; the vendor
    // capture carries it into the failure message ahead of the reason line.
    let mut two = square_input();
    two.npoints = 2;
    two.nsegments = 0;
    let (rc, message, mut out) = triangulate(&two, "q61");
    assert_eq!(rc, 4);
    assert_eq!(
        message,
        "Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit; clamping to 33.8.\nError: nothing to mesh - the input has 2 point(s); at least 3 are needed to form a triangle.\n"
    );
    free_result(&mut out);

    // Coincident points: the build_delaunay warning precedes the multi-line
    // no-mesh reason.
    let dup_pts: [f64; 6] = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0];
    let mut dup = square_input();
    dup.pointlist = dup_pts.as_ptr();
    dup.npoints = 3;
    dup.nsegments = 0;
    let (rc, message, mut out) = triangulate(&dup, "");
    assert_eq!(rc, 4);
    assert_eq!(
        message,
        "Warning: 1 point could not be inserted (duplicate or unlocatable); left unconnected.\nError: no mesh was generated - the input encloses no area.\nCheck for points that are all collinear or coincident, or for\nboundary segments that do not enclose a region.\n"
    );
    free_result(&mut out);

    // Both warnings together: emission order spans parse_options (q61)
    // and the pipeline (duplicate point).
    let (rc, message, mut out) = triangulate(&dup, "q61");
    assert_eq!(rc, 4);
    assert_eq!(
        message,
        "Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit; clamping to 33.8.\nWarning: 1 point could not be inserted (duplicate or unlocatable); left unconnected.\nError: no mesh was generated - the input encloses no area.\nCheck for points that are all collinear or coincident, or for\nboundary segments that do not enclose a region.\n"
    );
    free_result(&mut out);
}

#[test]
fn triangulate_success_discards_the_capture() {
    // Warnings on the success path never reach the message, like the
    // vendor clearing its capture buffer.
    let input = square_input();
    let (rc, message, mut out) = triangulate(&input, "q61");
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(message, "");
    free_result(&mut out);

    // Duplicate points on a valid square: warning captured, then discarded.
    let dup_pts: [f64; 12] = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.5, 0.5, 0.5, 0.5];
    let mut dup = square_input();
    dup.pointlist = dup_pts.as_ptr();
    dup.npoints = 6;
    let (rc, message, mut out) = triangulate(&dup, "");
    assert_eq!(rc, TANGLE_OK);
    assert_eq!(message, "");
    free_result(&mut out);
}
