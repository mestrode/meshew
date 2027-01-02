// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The post-hoc mesh statistics binary (issue #82, ADR 0022): reads a
//! .node result file and its .ele sibling into the interchange Mesh and
//! prints the same StatsReport the CLI's -s switch produces after
//! meshing. Steiner and jettisoned counts are n/a on this path (result
//! files cannot reconstruct them); segments are not part of the
//! .node/.ele pair, so they read as zero.

use std::process::ExitCode;

use meshew_io::console::{ConsoleSink, LineEvent, render_line};
use meshew_io::mesh::{Mesh, Options, TangleError};

/// The post-hoc console sink (issue #126, ADR 0031 amendment): reader
/// notes reached this binary's stderr via the old io eprintln!, so this
/// pass-through keeps them byte-identical. Adapters own their sinks.
struct StderrSink;

impl ConsoleSink for StderrSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        eprintln!("{}", render_line(&event));
    }
}

const USAGE: &str = "Usage: meshew-stats <mesh>.node [original input]\n\nReads the .node file and its .ele sibling (same base) and prints the mesh\nstatistics report on stdout: the same block the meshew CLI's -s switch\nprints after meshing. With an original input file (.node or .poly), the\nSteiner and jettisoned counts are reconstructed by bit-exact coordinate\nmatching and labeled (reconstructed); after a -C clean PSLG run they are\nestimates only.\n";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 || !args[0].ends_with(".node") {
        eprint!("{USAGE}");
        return ExitCode::from(1);
    }
    let node = &args[0];
    let ele = format!("{}{}", node.strip_suffix(".node").unwrap(), ".ele");

    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    let mut sink = StderrSink;
    if let Err(error) = meshew_io::poly_reader::read_node_file(
        node,
        &mut mesh,
        &mut n_attribs,
        &mut n_markers,
        &mut sink,
    ) {
        return fail(&error);
    }
    if let Err(error) = meshew_io::ele_reader::read_ele_file(&ele, &mut mesh) {
        return fail(&error);
    }
    // The original input, when given.
    let mut original_input = None;
    if let Some(input_path) = args.get(1) {
        // The intake seam derives the format itself (ADR 0018); pslg only
        // selects the .poly branch (and its default extension), anything
        // else reads as .node or FEM.
        let mut input_opts = Options {
            pslg: input_path.ends_with(".poly"),
            ..Options::default()
        };
        let resolved = meshew_io::intake::resolve_input(input_path, &input_opts);
        let mut input_mesh = Mesh::default();
        let mut n_attribs = 0;
        let mut n_markers = 0;
        if let Err(error) = meshew_io::intake::read_input(
            &resolved.input_file,
            &mut input_mesh,
            &mut input_opts,
            &mut n_attribs,
            &mut n_markers,
            &mut sink,
        ) {
            return fail(&error);
        }
        original_input = Some(input_mesh);
    }
    // Report assembly (issue #120): the count-provenance policy lives in
    // meshew-stats behind one seam; this adapter only reads inputs and
    // chooses the stream.
    let report = meshew_stats::assemble(
        &mesh,
        &meshew_stats::ReportContext::PostHoc {
            original_input: original_input.as_ref(),
        },
    );
    // The styled block (ADR 0024): anstream strips the palette when
    // stdout is piped, redirected or NO_COLOR is set, so the plain
    // block and every captured consumer stay byte-identical.
    let mut stdout = anstream::stdout();
    if let Err(error) = meshew_stats::write_report(&report, &mut stdout) {
        eprintln!("meshew-stats: cannot write the report: {error}");
        // A write failure is its own code, distinct from the usage (1)
        // and read-error (2, 3) codes of the input path (ADR 0024).
        return ExitCode::from(4);
    }
    ExitCode::SUCCESS
}

fn fail(error: &TangleError) -> ExitCode {
    eprintln!("{}", error.message());
    ExitCode::from(error.status() as u8)
}
