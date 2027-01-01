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
pub use meshew_float256::Float256;
pub use metric::{TriMetricResult, tri_metric};
pub use options::{OptionsNumberError, parse_options};
pub use pbc::{build_pbc_twin_from_cdt, extract_edges};
pub use pipeline::run_mesh_pipeline;
pub use predicates::{in_circle, orient2d, orient2d_xy};
pub use refine::refine_quality;
pub use regions::{assign_regions, remove_holes};
pub use reorder::reorder_rcm;

// Interchange surface re-exported from meshew-io (ADR 0007).
pub use meshew_io::fem_reader::{
    FEM_INPUT_EXTENSIONS, age_ring_problem, fem_input_extension, parse_nums, probe_fem_input,
    read_fem_file, resolve_fem_input, starts_with_ignore_ascii_case, strip_key,
};
pub use meshew_io::file_io::{OpenMode, file_exists, fs_path, open_with_retry};
pub use meshew_io::intake::{InputFormat, ResolvedInput, read_input, resolve_input};
pub use meshew_io::mesh::{
    AGEDef, Hole, Marker, Mesh, Options, PBCDef, PBCNodePair, Point, Region, Segment, TangleError,
    TangleStatus, Triangle,
};
pub use meshew_io::number_format::{
    append_defaultfloat, append_g17, append_int, defaultfloat6, flush_if_big,
};
pub use meshew_io::outputs::{OutputSet, write_outputs, write_pslg_dump};
pub use meshew_io::poly_reader::{TokScan, read_node_file, read_poly_file};
pub use meshew_io::strtod_impl::strtod;
pub use meshew_io::topology::edge_key;
pub use meshew_io::writers::{
    write_edge_file, write_ele_file, write_neigh_file, write_node_file, write_pbc_file,
    write_poly_file, write_pslg_dump_file, write_stamp_file,
};
