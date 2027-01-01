// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Meshing core of the tangle port (ADR 0007): the pipeline stages over the
//! meshew-io interchange types. Stage-0 transliteration of the vendored
//! tangle mesher; the CLI surface lives in the meshew-cli crate.

#![forbid(unsafe_code)]

mod age;
mod clean;
mod compact;
mod constraints;
mod cpp_sort;
mod delaunay;
mod ear_clip;
mod geometry;
mod insertion;
mod jettison;
mod metric;
mod options;
mod pbc;
mod pipeline;
mod predicates;
mod refine;
mod regions;
mod reorder;
mod shift;
mod v2t;

pub use clean::{CleanStats, clean_pslg};
pub use constraints::enforce_constraints;
#[doc(hidden)]
pub use cpp_sort::{cpp_heap_sort_by, cpp_sort_by};
pub use delaunay::build_delaunay;
pub use geometry::{PipelineState, locate_triangle, min_angle};
pub use insertion::insert_point_lawson;
pub use jettison::jettison_unused;
pub use metric::{TriMetricResult, tri_metric};
pub use options::{OptionsNumberError, parse_options};
pub use pbc::{build_pbc_twin_from_cdt, extract_edges};
pub use pipeline::run_mesh_pipeline;
pub use predicates::{in_circle, orient2d, orient2d_xy};
pub use refine::refine_quality;
pub use regions::{assign_regions, remove_holes};
pub use reorder::reorder_rcm;
