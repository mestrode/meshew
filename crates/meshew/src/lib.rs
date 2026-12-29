// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Stage-0 transliteration of the vendored tangle mesher.

#![forbid(unsafe_code)]

mod clean;
mod cli;
mod constraints;
mod cpp_sort;
mod delaunay;
mod fem_reader;
mod file_io;
#[path = "float256.rs"]
mod float256_impl;
mod geometry;
mod insertion;
mod mesh;
mod metric;
mod number_format;
mod pbc;
mod pipeline;
mod poly_reader;
mod predicates;
mod refine;
mod regions;
#[path = "strtod.rs"]
mod strtod_impl;
mod writers;

pub use clean::{CleanStats, cleanPSLG};
pub use cli::{parseOptions, platformMain, printUsage, tangleMain};
pub use constraints::enforceConstraints;
#[doc(hidden)]
pub use cpp_sort::{cppHeapSortBy, cppSortBy};
pub use delaunay::buildDelaunay;
pub use fem_reader::{ageRingProblem, iPrefix, parseNums, readFemFile, stripKey};
pub use file_io::{OpenMode, fileExists, fsPath, openWithRetry};
pub use float256_impl::float256;
pub use geometry::{PipelineState, edgeKey};
pub use insertion::insertPointLawson;
pub use mesh::{
    AGEDef, Hole, Mesh, Options, PBCDef, PBCNodePair, Point, Region, Segment, TangleError,
    TangleStatus, Triangle,
};
pub use metric::{TriMetricResult, triMetric};
pub use number_format::{appendDefaultfloat, appendG17, appendInt, flushIfBig};
pub use pbc::{buildPbcTwinFromCDT, extractEdges};
pub use pipeline::runMeshPipeline;
pub use poly_reader::{TokScan, readNodeFile, readPolyFile};
pub use predicates::{inCircle, orient2d, orient2d_xy};
pub use refine::refineQuality;
pub use regions::{assignRegions, removeHoles};
pub use strtod_impl::strtod;
pub use writers::{
    writeEdgeFile, writeEleFile, writeNeighFile, writeNodeFile, writePbcFile, writePolyFile,
};
