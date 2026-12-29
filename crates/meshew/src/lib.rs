// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Meshing core of the tangle port (ADR 0007): the pipeline stages over the
//! meshew-io interchange types. Stage-0 transliteration of the vendored
//! tangle mesher; the CLI surface lives in the meshew-cli crate.

#![forbid(unsafe_code)]

mod clean;
mod constraints;
mod cpp_sort;
mod delaunay;
#[path = "float256.rs"]
mod float256_impl;
mod geometry;
mod insertion;
mod metric;
mod pbc;
mod pipeline;
mod predicates;
mod refine;
mod regions;

pub use clean::{CleanStats, cleanPSLG};
pub use constraints::enforceConstraints;
#[doc(hidden)]
pub use cpp_sort::{cppHeapSortBy, cppSortBy};
pub use delaunay::buildDelaunay;
pub use float256_impl::float256;
pub use geometry::{PipelineState, locateTriangle};
pub use insertion::insertPointLawson;
pub use metric::{TriMetricResult, triMetric};
pub use pbc::{buildPbcTwinFromCDT, extractEdges};
pub use pipeline::runMeshPipeline;
pub use predicates::{inCircle, orient2d, orient2d_xy};
pub use refine::refineQuality;
pub use regions::{assignRegions, removeHoles};

// Interchange surface re-exported from meshew-io (ADR 0007).
pub use meshew_io::fem_reader::{ageRingProblem, iPrefix, parseNums, readFemFile, stripKey};
pub use meshew_io::file_io::{OpenMode, fileExists, fsPath, openWithRetry};
pub use meshew_io::geometry::edgeKey;
pub use meshew_io::mesh::{
    AGEDef, Hole, Marker, Mesh, Options, PBCDef, PBCNodePair, Point, Region, Segment, TangleError,
    TangleStatus, Triangle,
};
pub use meshew_io::number_format::{appendDefaultfloat, appendG17, appendInt, flushIfBig};
pub use meshew_io::poly_reader::{TokScan, readNodeFile, readPolyFile};
pub use meshew_io::strtod_impl::strtod;
pub use meshew_io::writers::{
    writeEdgeFile, writeEleFile, writeNeighFile, writeNodeFile, writePbcFile, writePolyFile,
};
