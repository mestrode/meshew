// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Quality refinement transliterated from `tangle.cpp`.
#![allow(unused_assignments)]
// Stage 0 preserves C++ comparisons, nesting, index loops, and literals.
#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::collapsible_if,
    clippy::needless_range_loop
)]

mod encroach;
mod lfs;
mod quality;

use std::collections::{HashMap, HashSet};

use crate::geometry::PipelineState;
use meshew_io::console::ConsoleSink;
use meshew_io::mesh::{Mesh, Options, TangleError};

use self::encroach::{SegBounds, SegCellKey, SegLevel};
use self::quality::{NBUCK, PQItem};

struct QualityParams {
    min_ang: f64,
    cos_min_ang: f64,
    global_max_a: f64,
    use_region_area: bool,
}

struct SteinerBudget {
    max_steiner: i32,
    steiner_count: i32,
}

struct EncroachGrid {
    n_input_verts: i32,
    acute_apices: HashSet<i32>,
    shell_apex: Vec<i32>,
    constrained_edges: HashSet<(i32, i32)>,
    levels: Vec<SegLevel>,
    active_levels: Vec<i32>,
    seg_next: Vec<i32>,
    seg_prev: Vec<i32>,
    seg_lev: Vec<i32>,
    seg_cell: Vec<SegCellKey>,
    ibx0: f64,
    iby0: f64,
    ibx1: f64,
    iby1: f64,
    qscale: f64,
    q_xmax: i64,
    q_ymax: i64,
    tri_hint: Vec<i32>,
    seg_bounds: Vec<SegBounds>,
    edge_to_seg: HashMap<(i32, i32), i32>,
    seg_side: Vec<u8>,
    seg_adj: Vec<Vec<i32>>,
}

struct PriorityQueue {
    buckets: Vec<Vec<PQItem>>,
    n_q: i64,
    cur_b: i32,
}

struct Refiner<'a> {
    mesh: &'a mut Mesh,
    opts: &'a Options,
    state: &'a PipelineState,
    sink: &'a mut dyn ConsoleSink,
    quality: QualityParams,
    steiner: SteinerBudget,
    encroach: EncroachGrid,
    queue: PriorityQueue,
}

impl<'a> Refiner<'a> {
    fn new(
        mesh: &'a mut Mesh,
        opts: &'a Options,
        state: &'a PipelineState,
        n_input_verts: i32,
        sink: &'a mut dyn ConsoleSink,
    ) -> Self {
        let min_ang = if opts.quality { opts.min_angle } else { 0.0 };
        let cos_min_ang = if min_ang > 0.0 {
            (min_ang * std::f64::consts::PI / 180.0).cos()
        } else {
            -1.0
        };
        let global_max_a = if opts.area_limit { opts.max_area } else { -1.0 };
        let use_region_area = opts.area_limit;
        let constrained_edges = mesh.segment_edge_set();
        let seg_count = mesh.segments.len();
        let vertex_count = mesh.vertices.len();
        Self {
            mesh,
            opts,
            state,
            sink,
            quality: QualityParams {
                min_ang,
                cos_min_ang,
                global_max_a,
                use_region_area,
            },
            steiner: SteinerBudget {
                max_steiner: 0,
                steiner_count: 0,
            },
            encroach: EncroachGrid {
                n_input_verts,
                acute_apices: HashSet::new(),
                shell_apex: vec![-1; vertex_count],
                constrained_edges,
                levels: (0..40).map(|_| SegLevel::new()).collect(),
                active_levels: vec![],
                seg_next: vec![-1; seg_count],
                seg_prev: vec![-1; seg_count],
                seg_lev: vec![-1; seg_count],
                seg_cell: vec![SegCellKey::default(); seg_count],
                ibx0: 1e300,
                iby0: 1e300,
                ibx1: -1e300,
                iby1: -1e300,
                qscale: 1.0,
                q_xmax: 0,
                q_ymax: 0,
                tri_hint: vec![-1; vertex_count],
                seg_bounds: vec![SegBounds::default(); seg_count],
                edge_to_seg: HashMap::new(),
                seg_side: vec![0; seg_count],
                seg_adj: vec![vec![]; vertex_count],
            },
            queue: PriorityQueue {
                buckets: (0..NBUCK).map(|_| vec![]).collect(),
                n_q: 0,
                cur_b: NBUCK,
            },
        }
    }

    fn run(&mut self) -> Result<(), TangleError> {
        let nv = self.mesh.vertices.len() as i32;
        let nt = self.mesh.triangles.len() as i32;
        let (lfs, bg_size) = self.compute_lfs(nv, nt);
        self.estimate_steiner_cap(nv, nt, &lfs, &bg_size);
        self.init_encroach_grid();
        self.detect_acute_apices();
        let (dbg_insert, dbg_encroach, dbg_skip, dbg_fail) = self.quality_pass();
        self.finish_quality_pass(dbg_insert, dbg_encroach, dbg_skip, dbg_fail)
    }
}

#[doc(hidden)]
pub fn refine_quality(
    mesh: &mut Mesh,
    opts: &Options,
    n_input_verts: i32,
    state: &PipelineState,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    if !opts.quality && !opts.area_limit {
        return Ok(());
    }
    Refiner::new(mesh, opts, state, n_input_verts, sink).run()
}
