// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh data structures transliterated from `tangle.cpp`.

#![allow(non_camel_case_types)]
#![allow(non_snake_case)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum TangleStatus {
    TANGLE_OK = 0,
    TANGLE_ERR_USAGE = 1,
    TANGLE_ERR_NO_FILE = 2,
    TANGLE_ERR_PARSE = 3,
    TANGLE_ERR_MESH = 4,
    TANGLE_ERR_OPTION = 5,
}

/// Result-based error taxonomy mirroring `TangleStatus` (ADR 0001, rung R1).
///
/// Each variant carries the stable reason text of the corresponding failure.
/// An empty message means the C++ original fails silently. The message is the
/// programmatic error surface for the compat layer; the CLI boundary prints it
/// unchanged where the C++ original prints its "Error:" lines. The one
/// exception is the quality-refinement limit failure, whose reason the
/// pipeline reports at the failure site (see [`TangleError::reported_at_source`]).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TangleError {
    Usage(String),
    NoFile(String),
    Parse(String),
    Mesh(String),
    Option(String),
}

/// The pinned prefix of the quality-refinement limit reason: the one
/// "Error:" line the C++ original prints inside the failing step, before
/// that step's advisory "Quality refinement: ..." summary. The refinement
/// step builds its message from this constant, and the reason texts are a
/// permanent byte-stable invariant (issue #33), so recognizing this prefix
/// identifies exactly that pre-reported failure.
pub const QUALITY_LIMIT_REASON_PREFIX: &str = "Error: quality refinement stopped at its limit of";

impl TangleError {
    /// The exit-status vocabulary this failure maps to.
    pub fn status(&self) -> TangleStatus {
        match self {
            TangleError::Usage(_) => TangleStatus::TANGLE_ERR_USAGE,
            TangleError::NoFile(_) => TangleStatus::TANGLE_ERR_NO_FILE,
            TangleError::Parse(_) => TangleStatus::TANGLE_ERR_PARSE,
            TangleError::Mesh(_) => TangleStatus::TANGLE_ERR_MESH,
            TangleError::Option(_) => TangleStatus::TANGLE_ERR_OPTION,
        }
    }

    /// The stable reason text ("" when the C++ original fails silently).
    pub fn message(&self) -> &str {
        match self {
            TangleError::Usage(message)
            | TangleError::NoFile(message)
            | TangleError::Parse(message)
            | TangleError::Mesh(message)
            | TangleError::Option(message) => message,
        }
    }

    /// True when the pipeline already reported this reason at the failure
    /// site. The C++ original prints the quality-refinement limit error
    /// inside the refinement step, before the step's advisory summary
    /// (refineQuality in vendor/tangle/tangle.cpp); the port reports that
    /// reason at the failure site too, so the CLI boundary (and the future
    /// compat layer) must not print it a second time. It is the only
    /// pre-reported failure; every other reason prints at the boundary.
    pub fn reported_at_source(&self) -> bool {
        matches!(
            self,
            TangleError::Mesh(reason) if reason.starts_with(QUALITY_LIMIT_REASON_PREFIX)
        )
    }
}

/// Reports the error's reason text on stderr, at the CLI boundary or at the
/// failure site (the pre-reported quality-refinement limit reason). Silent
/// failures print nothing.
pub fn reportError(error: &TangleError) {
    let message = error.message();
    if !message.is_empty() {
        eprintln!("{message}");
    }
}

pub const MINANGLE_MAX_VAL: f64 = 33.8;

pub fn cppMin(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

pub fn cppMax(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

/// GCC's x86-64 cvttsd2si result for the C++ floating-to-int casts.
pub fn cppIntCast(value: f64) -> i32 {
    if value.is_nan() || value < -2_147_483_648.0 || value >= 2_147_483_648.0 {
        i32::MIN
    } else {
        value.trunc() as i32
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub pslg: bool,
    pub no_poly_out: bool,
    pub dump_poly: bool,
    pub jettison: bool,
    pub quality: bool,
    pub min_angle: f64,
    pub edges: bool,
    pub regions: bool,
    pub area_limit: bool,
    pub max_area: f64,
    pub zero_indexed: bool,
    pub quiet: bool,
    pub suppress_iter: bool,
    pub no_holes: bool,
    pub no_steiner: bool,
    pub neighbors: bool,
    pub stamp: bool,
    pub clean_pslg: bool,
    pub clean_tol: f64,
    pub no_lfs_output: bool,
    pub reorder: bool,
    pub first_index: i32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            pslg: false,
            no_poly_out: false,
            dump_poly: false,
            jettison: false,
            quality: false,
            min_angle: 20.0,
            edges: false,
            regions: false,
            area_limit: false,
            max_area: -1.0,
            zero_indexed: false,
            quiet: false,
            suppress_iter: false,
            no_holes: false,
            no_steiner: false,
            neighbors: false,
            stamp: false,
            clean_pslg: false,
            clean_tol: -1.0,
            no_lfs_output: false,
            reorder: false,
            first_index: 1,
        }
    }
}

/// The marker value carried by interchange points, segments and PBC defs
/// (rung R3, ADR 0008).
///
/// On the FEM path the marker is the FEMM-packed value: the conductor index
/// in the high 16 bits and the boundary marker in the low 16 bits, positive
/// on nodes and negated on segments and arcs. On the .poly/.node paths the
/// marker is the plain file value. The type carries the raw i32 and offers
/// the packed interpretation as accessors, never as an always-packed
/// invariant.
///
/// FFI transparency: the future capi (ADR 0002) exposes markers as plain
/// int with the exact packed bit pattern, and femm-qt unpacks conductor and
/// bmark itself, so the type never re-encodes at a boundary. The type is
/// repr(transparent) over i32 and from_raw/as_raw round-trip the bits
/// exactly, so the C ABI converts by reinterpreting the value.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Marker(i32);

impl Marker {
    /// The zero marker: no boundary, no conductor.
    pub const ZERO: Self = Self(0);

    /// Wraps the raw value, preserving the exact bit pattern (FFI boundary).
    pub const fn from_raw(raw: i32) -> Self {
        Self(raw)
    }

    /// The raw value, bits unchanged (FFI boundary).
    pub const fn as_raw(self) -> i32 {
        self.0
    }

    /// Packs a node marker from its parts, exactly as the vendor FEM reader
    /// does (vendor/tangle/tangle.cpp, the \[numpoints\] branch): the conductor
    /// shifts into the high half, a positive bmark adds one into the low
    /// half, and a marker with neither is zero. Wrapping semantics included.
    pub fn from_parts(bmark: i32, conductor: i32) -> Self {
        if bmark > 0 || conductor > 0 {
            Self(conductor.wrapping_shl(16) | if bmark > 0 { bmark.wrapping_add(1) } else { 0 })
        } else {
            Self(0)
        }
    }

    /// Packs a segment or arc marker: the node packing, negated (the FEM
    /// sign convention: nodes positive, segments and arcs negated).
    pub fn from_parts_negated(bmark: i32, conductor: i32) -> Self {
        Self(Self::from_parts(bmark, conductor).0.wrapping_neg())
    }

    /// The conductor half of the packed form (the file's conductor column):
    /// the high 16 bits, sign-extended. Exact on the packing's 16-bit domain.
    pub const fn conductor(self) -> i32 {
        self.0 >> 16
    }

    /// The boundary-marker half of the packed form: the low 16 bits with
    /// the packing's +1 undone (zero when the low half is empty). Exact on
    /// the packing's 16-bit domain.
    pub const fn boundary_marker(self) -> i32 {
        let low = self.0 & 0xFFFF;
        if low > 0 { low - 1 } else { 0 }
    }

    /// The .fem boundary-property index carried by a segment or arc marker:
    /// the vendor's (-bmark) - 2 lookup (vendor/tangle/tangle.cpp), with
    /// wrapping semantics. Exact for the conductor-free packed form; callers
    /// range-check the result like the vendor when a conductor occupies the
    /// high half.
    pub const fn boundary_index(self) -> i32 {
        self.0.wrapping_neg().wrapping_sub(2)
    }
}

impl fmt::Display for Marker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub id: i32,
    pub marker: Marker,
    pub attribs: Vec<f64>,
    pub lfs: f64,
}

impl Default for Point {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            id: 0,
            marker: Marker::ZERO,
            attribs: Vec::new(),
            lfs: -1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub v0: i32,
    pub v1: i32,
    pub marker: Marker,
    pub lfs: f64,
    pub pbc_type: i32,
    pub no_split: bool,
    pub pbc_side: i32,
    pub pbc_partner: i32,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            v0: 0,
            v1: 0,
            marker: Marker::ZERO,
            lfs: -1.0,
            pbc_type: -1,
            no_split: false,
            pbc_side: -1,
            pbc_partner: -1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hole {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub attrib: f64,
    pub max_area: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Triangle {
    pub v: [i32; 3],
    pub neighbors: [i32; 3],
    pub region_attrib: f64,
    pub region_max_area: f64,
    pub marker: i32,
    pub generation: i32,
}

impl Default for Triangle {
    fn default() -> Self {
        Self {
            v: [0; 3],
            neighbors: [0; 3],
            region_attrib: 0.0,
            region_max_area: 0.0,
            marker: 0,
            generation: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PBCNodePair {
    pub node_a: i32,
    pub node_b: i32,
    pub type_: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PBCDef {
    pub marker_a: Marker,
    pub marker_b: Marker,
    pub type_: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AGEDef {
    pub name: String,
    pub format: i32,
    pub innerAngle: f64,
    pub outerAngle: f64,
    pub ri: f64,
    pub ro: f64,
    pub totalArcLength: f64,
    pub cx: f64,
    pub cy: f64,
    pub n: i32,
    pub innerNodes: Vec<i32>,
    pub outerNodes: Vec<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Point>,
    pub triangles: Vec<Triangle>,
    pub segments: Vec<Segment>,
    pub holes: Vec<Hole>,
    pub regions: Vec<Region>,
    pub edges: Vec<(i32, i32)>,
    pub edge_boundary: Vec<u8>,
    pub pbc_pairs: Vec<PBCNodePair>,
    pub pbc_twin: BTreeMap<i32, i32>,
    pub pbc_node_type: BTreeMap<i32, i32>,
    pub pbc_defs: Vec<PBCDef>,
    pub age_defs: Vec<AGEDef>,
}
