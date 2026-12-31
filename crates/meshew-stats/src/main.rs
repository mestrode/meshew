// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The post-hoc mesh statistics binary (issue #82, ADR 0022): reads a
//! .node result file and its .ele sibling into the interchange Mesh and
//! prints the same StatsReport the CLI's -s switch produces after
//! meshing. Steiner and jettisoned counts are n/a on this path (result
//! files cannot reconstruct them); segments are not part of the
//! .node/.ele pair, so they read as zero.

use std::process::ExitCode;

use meshew_io::mesh::{Mesh, TangleError};
use meshew_stats::from_mesh;

const USAGE: &str = "Usage: meshew-stats <mesh>.node\n\nReads the .node file and its .ele sibling (same base) and prints the mesh\nstatistics report on stdout: the same block the meshew CLI's -s switch\nprints after meshing.\n";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 1 || !args[0].ends_with(".node") {
        eprint!("{USAGE}");
        return ExitCode::from(1);
    }
    let node = &args[0];
    let ele = format!("{}{}", node.strip_suffix(".node").unwrap(), ".ele");

    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    if let Err(error) =
        meshew_io::poly_reader::read_node_file(node, &mut mesh, &mut n_attribs, &mut n_markers)
    {
        return fail(&error);
    }
    if let Err(error) = meshew_io::ele_reader::read_ele_file(&ele, &mut mesh) {
        return fail(&error);
    }
    print!("{}", from_mesh(&mesh));
    ExitCode::SUCCESS
}

fn fail(error: &TangleError) -> ExitCode {
    eprintln!("{}", error.message());
    ExitCode::from(error.status() as u8)
}
