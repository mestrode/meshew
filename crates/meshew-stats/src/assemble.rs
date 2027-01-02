// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Report assembly (issue #120, ADR 0022 amendment): the one seam that
//! turns a mesh plus its provenance context into a finished
//! `StatsReport`. The computation blocks (`from_mesh`,
//! `violations_from_options`, `reconstruct_counts`) stay
//! unchanged; this module owns the assembly policy that used to live in
//! the adapters: when the steiner and jettisoned counts are exact, when
//! they are n/a, when they are reconstructed, and when the violations
//! section exists.

use meshew_io::mesh::{Mesh, Options};

use crate::{StatsReport, from_mesh, reconstruct_counts, violations_from_options};

/// The provenance context of one report assembly: the raw facts the
/// policy derives from, nothing pre-decided.
#[derive(Debug)]
pub enum ReportContext<'a> {
    /// A normal CLI run: the pipeline just meshed the mesh under
    /// `opts`, and `n_input_vertices` is the vertex count before
    /// meshing.
    InPipeline {
        /// Vertices of the input before the pipeline ran.
        n_input_vertices: usize,
        /// The options the run was meshed with.
        opts: &'a Options,
    },
    /// Post-hoc assessment of an existing mesh, optionally against the
    /// original input the mesh was produced from.
    PostHoc {
        /// The original input mesh, when the caller has it.
        original_input: Option<&'a Mesh>,
    },
}

/// Assembles the finished report for `mesh` under `context`.
///
/// The policy, moved here from the adapters (issue #120):
/// - `InPipeline`: steiner is exact only while no pipeline stage
///   removed or merged input vertices (-j jettison, -C clean PSLG),
///   otherwise n/a; the jettisoned count stays n/a and nothing is
///   labeled reconstructed; the violations section follows the options.
/// - `PostHoc`: without the original input both counts stay n/a;
///   with it they are reconstructed by bit-exact coordinate matching and
///   labeled `(reconstructed)`; the violations section stays absent
///   (no options exist on this path).
pub fn assemble(mesh: &Mesh, context: &ReportContext<'_>) -> StatsReport {
    let mut report = from_mesh(mesh);
    match context {
        ReportContext::InPipeline {
            n_input_vertices,
            opts,
        } => {
            // Exact only while no pipeline stage removed or merged input
            // vertices: -j jettison drops unused ones, -C clean PSLG
            // merges near-duplicates. Otherwise the count stays n/a.
            if !opts.jettison && !opts.clean_pslg {
                // saturating_sub: the guard makes a shrink impossible on
                // the known pipeline stages; this is the belt for
                // unknown ones.
                report.steiner = Some(mesh.vertices.len().saturating_sub(*n_input_vertices));
            }
            report.violations = violations_from_options(mesh, opts);
        }
        ReportContext::PostHoc { original_input } => {
            if let Some(input) = original_input {
                let (steiner, jettisoned) = reconstruct_counts(mesh, input);
                report.steiner = Some(steiner);
                report.jettisoned = Some(jettisoned);
                report.reconstructed = true;
            }
        }
    }
    report
}
