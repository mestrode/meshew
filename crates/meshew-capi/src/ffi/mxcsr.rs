// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The MXCSR guard of ADR 0005 (issue #131: split out of ffi.rs): the
//! pinned x86-64 Default word, the platform-specific read/write and the
//! guard type, plus the permanent C1 test matrix.

/// The pinned x86-64 Default MXCSR word (ADR 0005).
#[cfg(target_arch = "x86_64")]
pub const MXCSR_DEFAULT: u32 = 0x1f80;

#[cfg(target_arch = "x86_64")]
#[allow(clippy::module_inception)]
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

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    //! The permanent C1 MXCSR gate (ADR 0005, issue #42): the pinned matrix
    //! of nondefault states, complete-dump invariance against the guarded
    //! Default result, exact host-word restoration on every return and error
    //! path, and the reader sticky-flag fixtures. The unsafe state setters
    //! live here because this is the crate's unsafe module.

    use super::super::inner::slice_of;
    use super::super::lock_call;
    use super::super::sinks::HostStderrSink;
    use super::super::tangle_femm_free_result;
    use super::super::tangle_femm_mesh;
    use super::super::tangle_free_result;
    use super::super::tangle_triangulate;
    use super::*;
    use crate::abi::TANGLE_ERR_MESH;
    use crate::abi::TANGLE_ERR_NO_FILE;
    use crate::abi::TANGLE_ERR_OPTION;
    use crate::abi::TANGLE_ERR_PARSE;
    use crate::abi::TANGLE_ERR_USAGE;
    use crate::abi::TANGLE_OK;
    use crate::abi::TangleFemmResult;
    use crate::abi::TangleInput;
    use crate::abi::TangleResult;
    use crate::abi::c_int;
    use meshew_io::fem_reader::read_fem_file;
    use meshew_io::mesh::Mesh;
    use meshew_io::mesh::Options;
    use meshew_io::mesh::TangleStatus;
    use std::ffi::CStr;
    use std::ffi::CString;
    use std::ffi::c_char;
    use std::mem::size_of;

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
