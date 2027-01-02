// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh data structures transliterated from `tangle.cpp`.
use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::number_format::defaultfloat6;
use crate::topology::{EdgeKey, edge_key};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum TangleStatus {
    TangleOk = 0,
    TangleErrUsage = 1,
    TangleErrNoFile = 2,
    TangleErrParse = 3,
    TangleErrMesh = 4,
    TangleErrOption = 5,
}

/// Result-based error taxonomy mirroring `TangleStatus` (ADR 0001, rung R1).
///
/// Each variant carries the stable reason text of the corresponding failure.
/// An empty message means the C++ original fails silently. The message is the
/// programmatic error surface for the compat layer; the CLI boundary prints it
/// unchanged where the C++ original prints its "Error:" lines. The one
/// exception is the quality-refinement limit failure
/// ([`TangleError::QualityLimit`]), whose reason the pipeline reports at
/// the failure site (see [`TangleError::reported_at_source`]); it maps to
/// the same `TangleErrMesh` status as [`TangleError::Mesh`], so the
/// taxonomy mirrors `TangleStatus` many-to-one at the `status()` boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TangleError {
    Usage(String),
    NoFile(String),
    Parse(String),
    Mesh(String),
    QualityLimit(String),
    Option(String),
}

impl TangleError {
    /// The exit-status vocabulary this failure maps to.
    pub fn status(&self) -> TangleStatus {
        match self {
            TangleError::Usage(_) => TangleStatus::TangleErrUsage,
            TangleError::NoFile(_) => TangleStatus::TangleErrNoFile,
            TangleError::Parse(_) => TangleStatus::TangleErrParse,
            TangleError::Mesh(_) => TangleStatus::TangleErrMesh,
            TangleError::QualityLimit(_) => TangleStatus::TangleErrMesh,
            TangleError::Option(_) => TangleStatus::TangleErrOption,
        }
    }

    /// The stable reason text ("" when the C++ original fails silently).
    pub fn message(&self) -> &str {
        match self {
            TangleError::Usage(message)
            | TangleError::NoFile(message)
            | TangleError::Parse(message)
            | TangleError::Mesh(message)
            | TangleError::QualityLimit(message)
            | TangleError::Option(message) => message,
        }
    }

    /// True when the pipeline already reported this reason at the failure
    /// site. The C++ original prints the quality-refinement limit error
    /// inside the refinement step, before the step's advisory summary
    /// (refineQuality in vendor/tangle/tangle.cpp, `refine_quality` in the
    /// port); the port reports that
    /// reason at the failure site too, so the CLI boundary (and the future
    /// compat layer) must not print it a second time. The
    /// [`TangleError::QualityLimit`] variant is the only pre-reported
    /// failure; every other reason prints at the boundary, whatever its
    /// text.
    pub fn reported_at_source(&self) -> bool {
        matches!(self, TangleError::QualityLimit(_))
    }
}

/// Reports the error's reason text on stderr, at the CLI boundary or at the
/// failure site (the pre-reported quality-refinement limit reason). Silent
/// failures print nothing.
pub fn report_error(error: &TangleError) {
    let message = error.message();
    if !message.is_empty() {
        eprintln!("{message}");
    }
}

pub const MINANGLE_MAX_VAL: f64 = 33.8;

pub fn cpp_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

pub fn cpp_max(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

/// GCC's x86-64 cvttsd2si result for the C++ floating-to-int casts.
pub fn cpp_int_cast(value: f64) -> i32 {
    if value.is_nan() || value < -2_147_483_648.0 || value >= 2_147_483_648.0 {
        i32::MIN
    } else {
        value.trunc() as i32
    }
}

fn cpp_lround(value: f64) -> i64 {
    let rounded = value.round();
    if !rounded.is_finite()
        || rounded < -9_223_372_036_854_775_808.0
        || rounded >= 9_223_372_036_854_775_808.0
    {
        i64::MIN
    } else {
        rounded as i64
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
    pub inner_angle: f64,
    pub outer_angle: f64,
    pub ri: f64,
    pub ro: f64,
    pub total_arc_length: f64,
    pub cx: f64,
    pub cy: f64,
    pub n: i32,
    pub inner_nodes: Vec<i32>,
    pub outer_nodes: Vec<i32>,
}

impl AGEDef {
    /// Validates that the inner and outer node rings can form a sliding
    /// band: equal node counts, a positive angle span, and a span that
    /// tiles the full circle. Returns an empty string when valid, otherwise
    /// the reason text (byte-identical to the upstream ageRingProblem).
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn ring_problem(&self) -> String {
        let ni = self.inner_nodes.len();
        let no = self.outer_nodes.len();
        if ni < 1 || ni != no || self.n != ni as i32 {
            return format!(
                "its inner and outer arcs carry different numbers of nodes ({ni} vs {no})"
            );
        }
        if !(self.total_arc_length > 0.0) {
            return "it spans no angle".to_string();
        }
        let n = self.n;
        let dtta = self.total_arc_length / n as f64;
        let n0 = cpp_lround(360.0 / dtta);
        let n1 = cpp_lround(360.0 / self.total_arc_length);
        if n1 < 1 || n1.wrapping_mul(i64::from(n)) != n0 {
            return format!(
                "it spans {} degrees, which does not tile a full circle (360 / span must be a whole number of copies)",
                defaultfloat6(self.total_arc_length)
            );
        }
        String::new()
    }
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
    pub pbc_twin: HashMap<i32, i32>,
    pub pbc_node_type: HashMap<i32, i32>,
    pub pbc_defs: Vec<PBCDef>,
    pub age_defs: Vec<AGEDef>,
}

impl Mesh {
    #[doc(hidden)]
    pub fn rebuild_adjacency(&mut self) {
        let nt = self.triangles.len() as i32;
        let mut edge_to_tri_edge: HashMap<EdgeKey, i32> = HashMap::with_capacity(nt as usize * 2);
        for t in &mut self.triangles {
            t.neighbors = [-1, -1, -1];
        }
        for i in 0..nt {
            if self.triangles[i as usize].v[0] < 0 {
                continue;
            }
            for j in 0..3 {
                let a = self.triangles[i as usize].v[j];
                let b = self.triangles[i as usize].v[(j + 1) % 3];
                let key = EdgeKey::from_pair(a, b);
                if let Some(packed) = edge_to_tri_edge.remove(&key) {
                    let ot = packed >> 2;
                    let oe = (packed & 3) as usize;
                    self.triangles[i as usize].neighbors[j] = ot;
                    self.triangles[ot as usize].neighbors[oe] = i;
                } else {
                    edge_to_tri_edge.insert(key, (i << 2) | j as i32);
                }
            }
        }
    }

    /// The undirected edge set of the current segments: the derived cache the
    /// pipeline stages re-derive (ADR 0021). One owner for the loop that
    /// previously lived at five call sites.
    #[doc(hidden)]
    pub fn segment_edge_set(&self) -> HashSet<(i32, i32)> {
        let mut set = HashSet::new();
        for s in &self.segments {
            set.insert(edge_key(s.v0, s.v1));
        }
        set
    }
}

#[cfg(test)]
mod tests {
    use crate::mesh::{Mesh, Point, Triangle};

    fn point(x: f64, y: f64) -> Point {
        Point {
            x,
            y,
            ..Point::default()
        }
    }

    #[test]
    fn adjacency_covers_boundaries() {
        let mut mesh = Mesh {
            vertices: vec![
                point(0.0, 0.0),
                point(1.0, 0.0),
                point(1.0, 1.0),
                point(0.0, 1.0),
            ],
            triangles: vec![
                Triangle {
                    v: [0, 1, 2],
                    ..Triangle::default()
                },
                Triangle {
                    v: [0, 2, 3],
                    ..Triangle::default()
                },
            ],
            ..Mesh::default()
        };
        mesh.rebuild_adjacency();
        assert_eq!(mesh.triangles[0].neighbors, [-1, -1, 1]);
        assert_eq!(mesh.triangles[1].neighbors, [0, -1, -1]);
    }
}
