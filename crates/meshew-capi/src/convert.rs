// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

#![forbid(unsafe_code)]

//! The safe conversion layer between the C arrays and the interchange types,
//! transliterated from buildMesh and exportMesh in vendor/tangle/tangle_c.cpp
//! and the FEMM entry of vendor/tangle/tangle.cpp. No unsafe lives here: the
//! ffi module hands over borrowed slices and takes back Vecs.

use crate::abi::TANGLE_ERR_INTERNAL;
use crate::abi::TANGLE_ERR_PARSE;
use crate::abi::TANGLE_ERR_USAGE;
use crate::abi::c_int;
use meshew_io::mesh::{Marker, Mesh, Options, TangleError};
use meshew_io::topology::edge_key;
use std::collections::HashMap;
use std::ffi::CString;

/// A call-site failure with the exact status code and message text the C++
/// interface produces (ApiError in vendor/tangle/tangle_c.cpp).
#[derive(Clone, Debug)]
pub struct ApiError {
    pub code: c_int,
    pub text: String,
}

impl ApiError {
    pub fn new(code: c_int, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }

    pub fn internal(text: impl Into<String>) -> Self {
        Self::new(TANGLE_ERR_INTERNAL, text)
    }
}

impl From<TangleError> for ApiError {
    /// The single meshing-error mapping at the seam: the TangleStatus
    /// discriminant as the C return code, the reason line as the message.
    fn from(error: TangleError) -> Self {
        Self::new(error.status() as c_int, reason_line(error.message()))
    }
}

/// The caller's input arrays as borrowed slices, built by the ffi module
/// after the counts were validated non-negative. A None slice means the
/// pointer was NULL or the count zero; build_mesh enforces the C contract
/// between counts and pointers exactly as buildMesh does.
pub struct InputData<'a> {
    pub pointlist: Option<&'a [f64]>,
    pub pointattributelist: Option<&'a [f64]>,
    pub pointmarkerlist: Option<&'a [c_int]>,
    pub npoints: c_int,
    pub npointattributes: c_int,
    pub segmentlist: Option<&'a [c_int]>,
    pub segmentmarkerlist: Option<&'a [c_int]>,
    pub nsegments: c_int,
    pub holelist: Option<&'a [f64]>,
    pub nholes: c_int,
    pub regionlist: Option<&'a [f64]>,
    pub nregions: c_int,
}

fn finite2(x: f64, y: f64) -> bool {
    x.is_finite() && y.is_finite()
}

/// Builds the interchange Mesh from the input arrays, transliterated from
/// buildMesh in vendor/tangle/tangle_c.cpp. Every index starts at 0. The
/// validation order and the message texts mirror the original exactly; the
/// counts were already validated non-negative at the FFI boundary, before
/// any slice was built.
pub fn build_mesh(input: &InputData, opts: &Options) -> Result<Mesh, ApiError> {
    let np = input.npoints;
    let na = input.npointattributes;
    let mut mesh = Mesh::default();

    if np > 0 && input.pointlist.is_none() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: npoints is set but pointlist is NULL.\n",
        ));
    }
    if na > 0 && np > 0 && input.pointattributelist.is_none() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: npointattributes is set but pointattributelist is NULL.\n",
        ));
    }

    let pointlist = input.pointlist.unwrap_or(&[]);
    let pointattributelist = input.pointattributelist.unwrap_or(&[]);
    let pointmarkerlist = input.pointmarkerlist.unwrap_or(&[]);
    mesh.vertices.reserve(np as usize);
    for i in 0..np as usize {
        if !finite2(pointlist[2 * i], pointlist[2 * i + 1]) {
            return Err(ApiError::new(
                TANGLE_ERR_PARSE,
                format!("Error: point {i} has a coordinate that is not a finite number.\n"),
            ));
        }
        let marker = if !pointmarkerlist.is_empty() {
            pointmarkerlist[i]
        } else {
            0
        };
        let attribs = if na > 0 {
            pointattributelist[na as usize * i..na as usize * (i + 1)].to_vec()
        } else {
            Vec::new()
        };
        mesh.vertices.push(meshew_io::mesh::Point {
            x: pointlist[2 * i],
            y: pointlist[2 * i + 1],
            id: i as i32,
            marker: Marker::from_raw(marker),
            attribs,
            lfs: -1.0,
        });
    }
    if !opts.pslg {
        return Ok(mesh); // points only, as in Triangle without -p
    }

    if input.nsegments > 0 && input.segmentlist.is_none() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: nsegments is set but segmentlist is NULL.\n",
        ));
    }
    if input.nholes > 0 && input.holelist.is_none() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: nholes is set but holelist is NULL.\n",
        ));
    }
    if input.nregions > 0 && input.regionlist.is_none() {
        return Err(ApiError::new(
            TANGLE_ERR_USAGE,
            "Error: nregions is set but regionlist is NULL.\n",
        ));
    }

    let segmentlist = input.segmentlist.unwrap_or(&[]);
    let segmentmarkerlist = input.segmentmarkerlist.unwrap_or(&[]);
    mesh.segments.reserve(input.nsegments as usize);
    for i in 0..input.nsegments as usize {
        let (v0, v1) = (segmentlist[2 * i], segmentlist[2 * i + 1]);
        for v in [v0, v1] {
            if !(0..np).contains(&v) {
                return Err(ApiError::new(
                    TANGLE_ERR_PARSE,
                    format!(
                        "Error: segment {i} references vertex {v} but there are {np} vertices, numbered from 0.\n"
                    ),
                ));
            }
        }
        let marker = if !segmentmarkerlist.is_empty() {
            segmentmarkerlist[i]
        } else {
            0
        };
        mesh.segments.push(meshew_io::mesh::Segment {
            v0,
            v1,
            marker: Marker::from_raw(marker),
            ..meshew_io::mesh::Segment::default()
        });
    }

    let holelist = input.holelist.unwrap_or(&[]);
    mesh.holes.reserve(input.nholes as usize);
    for i in 0..input.nholes as usize {
        if !finite2(holelist[2 * i], holelist[2 * i + 1]) {
            return Err(ApiError::new(
                TANGLE_ERR_PARSE,
                "Error: a hole has a coordinate that is not a finite number.\n",
            ));
        }
        mesh.holes.push(meshew_io::mesh::Hole {
            x: holelist[2 * i],
            y: holelist[2 * i + 1],
        });
    }

    let regionlist = input.regionlist.unwrap_or(&[]);
    mesh.regions.reserve(input.nregions as usize);
    for i in 0..input.nregions as usize {
        let r = &regionlist[4 * i..4 * i + 4];
        if !finite2(r[0], r[1]) || !r[2].is_finite() || r[3].is_nan() {
            return Err(ApiError::new(
                TANGLE_ERR_PARSE,
                "Error: a region has a value that is not a finite number.\n",
            ));
        }
        mesh.regions.push(meshew_io::mesh::Region {
            x: r[0],
            y: r[1],
            attrib: r[2],
            max_area: if r[3] > 0.0 { r[3] } else { -1.0 },
        });
    }
    Ok(mesh)
}

/// A Vec reserved with the exact final length, so an allocation failure maps
/// to TANGLE_ERR_INTERNAL instead of aborting the host process (allocArray
/// throwing std::bad_alloc in the C++ original).
fn reserved<T>(len: usize) -> Result<Vec<T>, ApiError> {
    let mut vec = Vec::new();
    vec.try_reserve_exact(len)
        .map_err(|_| ApiError::internal("Error: out of memory.\n"))?;
    Ok(vec)
}

/// The mesh arrays of tangle_triangulate, mirroring exportMesh in
/// vendor/tangle/tangle_c.cpp. Arrays not asked for stay None (NULL in C).
#[derive(Default)]
pub struct ResultArrays {
    pub npoints: c_int,
    pub npointattributes: c_int,
    pub pointlist: Vec<f64>,
    pub pointmarkerlist: Vec<i32>,
    pub pointattributelist: Option<Vec<f64>>,
    pub ntriangles: c_int,
    pub ntriangleattributes: c_int,
    pub trianglelist: Vec<i32>,
    pub triangleattributelist: Option<Vec<f64>>,
    pub neighborlist: Option<Vec<i32>>,
    pub nsegments: c_int,
    pub segmentlist: Option<Vec<i32>>,
    pub segmentmarkerlist: Option<Vec<i32>>,
    pub nedges: c_int,
    pub edgelist: Option<Vec<i32>>,
    pub edgemarkerlist: Option<Vec<i32>>,
}

/// Exports the mesh to the tangle_triangulate arrays, transliterated from
/// exportMesh in vendor/tangle/tangle_c.cpp.
pub fn export_mesh(
    mesh: &Mesh,
    opts: &Options,
    n_attribs: c_int,
) -> Result<ResultArrays, ApiError> {
    let nv = mesh.vertices.len();
    let nt = mesh.triangles.len();
    if nv > c_int::MAX as usize / 3 || nt > c_int::MAX as usize / 3 {
        return Err(ApiError::internal(
            "Error: the mesh is too large for int counts.\n",
        ));
    }

    let mut out = ResultArrays {
        npoints: nv as c_int,
        npointattributes: n_attribs,
        pointlist: reserved(2 * nv)?,
        pointmarkerlist: reserved(nv)?,
        pointattributelist: (n_attribs > 0)
            .then(|| reserved(n_attribs as usize * nv))
            .transpose()?,
        ntriangles: nt as c_int,
        ntriangleattributes: 0,
        trianglelist: reserved(3 * nt)?,
        triangleattributelist: None,
        neighborlist: None,
        nsegments: 0,
        segmentlist: None,
        segmentmarkerlist: None,
        nedges: 0,
        edgelist: None,
        edgemarkerlist: None,
    };
    for point in &mesh.vertices {
        out.pointlist.push(point.x);
        out.pointlist.push(point.y);
        out.pointmarkerlist.push(point.marker.as_raw());
    }
    if let Some(attribs) = out.pointattributelist.as_mut() {
        // Vertices added by the mesher carry no attributes: report 0.
        for point in &mesh.vertices {
            for a in 0..n_attribs as usize {
                attribs.push(if a < point.attribs.len() {
                    point.attribs[a]
                } else {
                    0.0
                });
            }
        }
    }

    for triangle in &mesh.triangles {
        out.trianglelist.extend_from_slice(&triangle.v);
    }
    if opts.regions {
        let mut attribs = reserved(nt)?;
        for triangle in &mesh.triangles {
            attribs.push(triangle.region_attrib);
        }
        out.triangleattributelist = Some(attribs);
        out.ntriangleattributes = 1;
    }
    if opts.neighbors {
        let mut neighbors = reserved(3 * nt)?;
        for triangle in &mesh.triangles {
            for &nb in &triangle.neighbors {
                neighbors.push(if nb < 0 { -1 } else { nb });
            }
        }
        out.neighborlist = Some(neighbors);
    }

    if opts.pslg {
        let ns = mesh.segments.len();
        out.nsegments = ns as c_int;
        let mut segments = reserved(2 * ns)?;
        let mut markers = reserved(ns)?;
        for segment in &mesh.segments {
            segments.push(segment.v0);
            segments.push(segment.v1);
            markers.push(segment.marker.as_raw());
        }
        out.segmentlist = Some(segments);
        out.segmentmarkerlist = Some(markers);
    }

    if opts.edges {
        // Edge markers by the rule writeEdgeFile uses: a segment's own marker;
        // a boundary edge gets at least 1; an interior non-segment edge 0.
        let ne = mesh.edges.len();
        let mut seg_marker: HashMap<(i32, i32), i32> = HashMap::new();
        for segment in &mesh.segments {
            seg_marker.insert(edge_key(segment.v0, segment.v1), segment.marker.as_raw());
        }
        let have_flags = mesh.edge_boundary.len() == ne;
        let mut edge_count: HashMap<(i32, i32), i32> = HashMap::new();
        if !have_flags {
            for triangle in &mesh.triangles {
                if triangle.v[0] < 0 {
                    continue;
                }
                for j in 0..3 {
                    *edge_count
                        .entry(edge_key(triangle.v[j], triangle.v[(j + 1) % 3]))
                        .or_insert(0) += 1;
                }
            }
        }
        let mut edges = reserved(2 * ne)?;
        let mut markers = reserved(ne)?;
        for (i, &(a, b)) in mesh.edges.iter().enumerate() {
            let key = edge_key(a, b);
            let is_boundary = if have_flags {
                mesh.edge_boundary[i] != 0
            } else {
                edge_count.get(&key).copied().unwrap_or(0) == 1
            };
            let mut marker = 0;
            match seg_marker.get(&key) {
                Some(&segment_marker) => {
                    marker = segment_marker;
                    if marker == 0 && is_boundary {
                        marker = 1;
                    }
                }
                None => {
                    if is_boundary {
                        marker = 1;
                    }
                }
            }
            edges.push(a);
            edges.push(b);
            markers.push(marker);
        }
        out.nedges = ne as c_int;
        out.edgelist = Some(edges);
        out.edgemarkerlist = Some(markers);
    }
    Ok(out)
}

/// The mesh arrays of tangle_femm_mesh: exactly the fields femm-qt host code
/// reads (ADR 0002). AGE rings are flattened per definition, inner ring then
/// outer ring, with nagedefs+1 prefix-sum offsets.
#[derive(Default)]
pub struct FemmArrays {
    pub npoints: c_int,
    pub pointlist: Vec<f64>,
    pub pointmarkerlist: Vec<i32>,
    pub ntriangles: c_int,
    pub trianglelist: Vec<i32>,
    pub triangleattributelist: Vec<f64>,
    pub nsegments: c_int,
    pub segmentlist: Vec<i32>,
    pub segmentmarkerlist: Vec<i32>,
    pub nedges: c_int,
    pub edgelist: Vec<i32>,
    pub npbcpairs: c_int,
    pub pbclist: Vec<i32>,
    pub nagedefs: c_int,
    pub agename: Vec<CString>,
    pub ageformat: Vec<i32>,
    pub ageinnerangle: Vec<f64>,
    pub ageouterangle: Vec<f64>,
    pub ageri: Vec<f64>,
    pub agero: Vec<f64>,
    pub agetotalarclength: Vec<f64>,
    pub agecx: Vec<f64>,
    pub agecy: Vec<f64>,
    pub agen: Vec<i32>,
    pub ageringnodes: Vec<i32>,
    pub ageringoffsets: Vec<i32>,
}

/// Exports the host-read fields of a FEMM mesh (ADR 0002, research #4
/// section 3). Marker packing, RCM ordering and the 1-based region attribute
/// are produced by the core; this is pure data movement.
pub fn export_femm_arrays(mesh: &Mesh) -> Result<FemmArrays, ApiError> {
    let nv = mesh.vertices.len();
    let nt = mesh.triangles.len();
    if nv > c_int::MAX as usize / 3 || nt > c_int::MAX as usize / 3 {
        return Err(ApiError::internal(
            "Error: the mesh is too large for int counts.\n",
        ));
    }
    let mut out = FemmArrays {
        npoints: nv as c_int,
        pointlist: reserved(2 * nv)?,
        pointmarkerlist: reserved(nv)?,
        ntriangles: nt as c_int,
        trianglelist: reserved(3 * nt)?,
        triangleattributelist: reserved(nt)?,
        nsegments: mesh.segments.len() as c_int,
        segmentlist: reserved(2 * mesh.segments.len())?,
        segmentmarkerlist: reserved(mesh.segments.len())?,
        nedges: mesh.edges.len() as c_int,
        edgelist: reserved(2 * mesh.edges.len())?,
        npbcpairs: mesh.pbc_pairs.len() as c_int,
        pbclist: reserved(3 * mesh.pbc_pairs.len())?,
        nagedefs: mesh.age_defs.len() as c_int,
        ..FemmArrays::default()
    };
    for point in &mesh.vertices {
        out.pointlist.push(point.x);
        out.pointlist.push(point.y);
        out.pointmarkerlist.push(point.marker.as_raw());
    }
    for triangle in &mesh.triangles {
        out.trianglelist.extend_from_slice(&triangle.v);
        out.triangleattributelist.push(triangle.region_attrib);
    }
    for segment in &mesh.segments {
        out.segmentlist.push(segment.v0);
        out.segmentlist.push(segment.v1);
        out.segmentmarkerlist.push(segment.marker.as_raw());
    }
    for &(a, b) in &mesh.edges {
        out.edgelist.push(a);
        out.edgelist.push(b);
    }
    for pair in &mesh.pbc_pairs {
        out.pbclist.push(pair.node_a);
        out.pbclist.push(pair.node_b);
        out.pbclist.push(pair.type_);
    }
    out.ageringoffsets.push(0);
    for age in &mesh.age_defs {
        let name = CString::new(age.name.as_str())
            .map_err(|_| ApiError::internal("Error: internal error.\n"))?;
        out.agename.push(name);
        out.ageformat.push(age.format);
        out.ageinnerangle.push(age.inner_angle);
        out.ageouterangle.push(age.outer_angle);
        out.ageri.push(age.ri);
        out.agero.push(age.ro);
        out.agetotalarclength.push(age.total_arc_length);
        out.agecx.push(age.cx);
        out.agecy.push(age.cy);
        out.agen.push(age.n);
        out.ageringnodes.extend_from_slice(&age.inner_nodes);
        out.ageringnodes.extend_from_slice(&age.outer_nodes);
        out.ageringoffsets.push(out.ageringnodes.len() as i32);
    }
    Ok(out)
}

/// The upstream fallback message line when a call fails without any
/// console output (the vendor returns it when its capture buffer is
/// empty). Single owner of the text; reason_line and the capi
/// pipeline_failure_message both use it (issue #128 review).
pub const MESHING_FAILED_FALLBACK: &str = "Error: meshing failed.\n";

/// The message-buffer text of a failure: the stable reason text with the
/// trailing newline the C++ console stream carries, or the upstream fallback
/// line when the original fails silently.
pub fn reason_line(reason: &str) -> String {
    if reason.is_empty() {
        MESHING_FAILED_FALLBACK.to_string()
    } else if reason.ends_with('\n') {
        reason.to_string()
    } else {
        format!("{reason}\n")
    }
}
