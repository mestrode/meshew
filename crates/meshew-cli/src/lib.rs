// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! CLI entry of the meshew binary (ADR 0007): option parsing and the
//! tangle_main driver, transliterated from `tangle.cpp`.
#![allow(clippy::needless_range_loop)]

use meshew::{OptionsNumberError, run_mesh_pipeline};
use meshew_io::console::{ConsoleSink, LineEvent, render_line};
use meshew_io::intake::{InputFormat, read_input, resolve_input};
use meshew_io::mesh::{Mesh, Options, TangleStatus, report_error};
use meshew_io::outputs::{write_outputs, write_pslg_dump};

/// The CLI console sink (issue #124, ADR 0031): renders each semantic
/// line event with the shared byte-exact renderer and writes it to
/// stderr, where the vendor console wrote. The core never prints.
pub struct StderrSink;

impl ConsoleSink for StderrSink {
    fn emit(&mut self, event: LineEvent<'_>) {
        eprintln!("{}", render_line(&event));
    }
}

/// The CLI boundary of the shared option parser (issue #42): the mapping
/// itself lives in the meshew core, shared with the compat layer; this
/// wrapper reproduces the C++ process termination when std::stod throws,
/// which the CLI inherits from upstream main() (an uncaught exception).
pub fn parse_options(switch_str: &str) -> Options {
    match meshew::parse_options(switch_str, &mut StderrSink) {
        Ok(opts) => opts,
        Err(error) => abort_stod(error),
    }
}

fn abort_stod(error: OptionsNumberError) -> ! {
    let exception = match error {
        OptionsNumberError::OutOfRange => "std::out_of_range",
        OptionsNumberError::InvalidArgument => "std::invalid_argument",
    };
    eprintln!("terminate called after throwing an instance of '{exception}'");
    eprintln!("  what():  stod");
    std::process::abort();
}

pub fn print_usage() {
    eprint!(
        "{}",
        concat!(
            "Usage: tangle [switches] inputfile\n",
            "\n",
            "Switches:\n",
            "  -p    Read a Planar Straight-Line Graph (.poly file) and triangulate it.\n",
            "  -P    Suppress output of .poly file.\n",
            "  -j    Jettison vertices not present in any triangle from .node output.\n",
            "  -q    Quality mesh generation (min angle, default 20 deg, e.g. -q28.5).\n",
            "  -e    Output .edge file.\n",
            "  -A    Assign regional attributes from .poly regions.\n",
            "  -a    Area constraints (optional global max, e.g. -a0.5).\n",
            "  -z    Number items starting from zero.\n",
            "  -Q    Quiet mode.\n",
            "  -I    Suppress iteration numbers on output file names.\n",
            "  -Y    No Steiner points on boundary segments.\n",
            "  -n    Output .neigh file.\n",
            "  -R    Reorder nodes (reverse Cuthill-McKee).\n",
            "  -s    Print mesh statistics (counts, areas, angles, quality) after meshing.\n",
            "  -g    Convert a FEMM file (.fem/.fee/.feh/.fec) to a standalone\n",
            "        <base>_pslg.poly and exit (no meshing).\n",
            "  -C    Clean PSLG: merge near-duplicate nodes, split intersecting\n",
            "        segments, remove duplicates. Optional tolerance (e.g. -C0.001);\n",
            "        default is bounding-box diagonal * 1e-6.\n",
            "\n",
            "Input: .node or .poly files. Output: .1.node .1.ele [.1.edge] [.1.neigh] [.1.poly]\n"
        )
    );
}

pub fn tangle_main(args: &[String]) -> TangleStatus {
    if args.len() < 2 {
        print_usage();
        return TangleStatus::TangleErrUsage;
    }

    let mut switch_str = String::new();
    let mut input_file = String::new();
    for arg in args.iter().skip(1) {
        if arg.as_bytes().first() == Some(&b'-') {
            switch_str.push_str(&arg[1..]);
        } else {
            input_file = arg.clone();
        }
    }
    if input_file.is_empty() {
        eprintln!("No input file specified.");
        return TangleStatus::TangleErrUsage;
    }

    // meshew-native -s extension (ADR 0022): parsed adapter-locally, the
    // core parser stays vendor-shaped and silently ignores the switch.
    let stats_requested = switch_str.contains('s');
    let mut opts = parse_options(&switch_str);
    let resolved = resolve_input(&input_file, &opts);
    let input_file = resolved.input_file;
    let base = resolved.base;

    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    let mut sink = StderrSink;
    let input_format = match read_input(
        &input_file,
        &mut mesh,
        &mut opts,
        &mut n_attribs,
        &mut n_markers,
        &mut sink,
    ) {
        Ok(input_format) => input_format,
        Err(error) => {
            report_error(&error);
            return error.status();
        }
    };

    let n_input_vertices = mesh.vertices.len();

    if !opts.quiet {
        eprint!("Input: {} vertices", mesh.vertices.len());
        if !mesh.segments.is_empty() {
            eprint!(", {} segments", mesh.segments.len());
        }
        if !mesh.holes.is_empty() {
            eprint!(", {} holes", mesh.holes.len());
        }
        if !mesh.regions.is_empty() {
            eprint!(", {} regions", mesh.regions.len());
        }
        eprintln!();
    }

    if opts.dump_poly {
        if input_format != InputFormat::Fem {
            eprintln!(
                "Error: -g generates a .poly from a FEMM input file (.fem/.fee/.feh/.fec); '{input_file}' is not one."
            );
            return TangleStatus::TangleErrOption;
        }
        write_pslg_dump(&base, &mesh, &opts, &mut sink);
        return TangleStatus::TangleOk;
    }

    if let Err(error) = run_mesh_pipeline(&mut mesh, &opts, &mut sink) {
        // The pipeline reports the quality-refinement limit reason at the
        // failure site, in the oracle's console order (before the step's
        // advisory summary); every other reason prints here.
        if !error.reported_at_source() {
            report_error(&error);
        }
        return error.status();
    }

    write_outputs(&base, &mesh, &opts, n_attribs, n_markers, &mut sink);

    // The -s statistics block (ADR 0022): a modifier on the normal run,
    // printed after the Wrote line and deliberately exempt from -Q, so
    // -sQ reports only the block. -g exits before meshing, so -sg never
    // reaches this point. The block has no oracle path.
    if stats_requested {
        // Report assembly (issue #120): the count-provenance policy and
        // the violations gate live in meshew-stats behind one seam;
        // this adapter only chooses the stream and calls write_report.
        let report = meshew_stats::assemble(
            &mesh,
            &meshew_stats::ReportContext::InPipeline {
                n_input_vertices,
                opts: &opts,
            },
        );
        // The styled block (ADR 0024): anstream strips the palette when
        // stderr is piped, redirected or NO_COLOR is set, so the plain
        // block and every captured consumer stay byte-identical. A write
        // failure leaves no working channel to report to.
        let mut stderr = anstream::stderr();
        let _ = meshew_stats::write_report(&report, &mut stderr);
    }
    TangleStatus::TangleOk
}

pub fn platform_main() -> i32 {
    let args: Vec<String> = std::env::args_os()
        .map(|arg| {
            arg.into_string()
                .unwrap_or_else(|arg| arg.to_string_lossy().into_owned())
        })
        .collect();
    tangle_main(&args) as i32
}
