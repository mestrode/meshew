// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Compat surface of the meshew port (issue #42, ADR 0002): the C ABI mirror
//! of the vendored tangle_c.h plus the file-based FEMM extension
//! tangle_femm_c.h, built on the meshew core and meshew-io interchange types.
//!
//! # Layout
//!
//! - abi: the #[repr(C)] struct mirrors of the headers.
//! - switches: the switch-string check of the C interface (checkSwitches).
//! - convert: the safe array conversion layer (buildMesh/exportMesh).
//! - ffi: the unsafe module group (ADR 0030, issue #131): the extern "C"
//!   entry-point facade plus the private mxcsr, sinks, result and inner
//!   siblings.
//!
//! The headers under include/ are the contract: tangle_c.h is a byte-identical
//! copy of vendor/tangle/tangle_c.h (a permanent test compares them), and
//! tangle_femm_c.h carries the file-based extension. Fields are only ever
//! appended at the end of both result structs (the struct_size rule); no ABI
//! stability is promised across releases, the stable contract is behavioral.
//!
//! Upstream's own tangle_c_test.c and test_tangle_c.py compile and run
//! unmodified against this crate; they are compat tests and are not ported.

mod abi;
mod convert;
mod ffi;
mod switches;

pub use abi::TANGLE_ERR_INTERNAL;
pub use abi::TANGLE_ERR_MESH;
pub use abi::TANGLE_ERR_NO_FILE;
pub use abi::TANGLE_ERR_OPTION;
pub use abi::TANGLE_ERR_PARSE;
pub use abi::TANGLE_ERR_USAGE;
pub use abi::TANGLE_OK;
pub use abi::TangleFemmResult;
pub use abi::TangleInput;
pub use abi::TangleResult;
pub use ffi::{tangle_femm_free_result, tangle_femm_mesh, tangle_free_result, tangle_triangulate};
