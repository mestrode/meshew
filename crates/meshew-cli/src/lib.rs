// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! CLI entry of the meshew binary (ADR 0007): option parsing and the
//! tangle_main driver, transliterated from `tangle.cpp`.
#![allow(clippy::needless_range_loop)]

use std::collections::BTreeSet;
use std::io::{self, Write};

use meshew::{OptionsNumberError, PipelineState, run_mesh_pipeline};
use meshew_io::fem_reader::{probe_fem_input, read_fem_file};
use meshew_io::file_io::{OpenMode, file_exists, open_with_retry};
use meshew_io::mesh::{Mesh, Options, TangleStatus, report_error};
use meshew_io::number_format::{append_defaultfloat, append_int};
use meshew_io::poly_reader::{read_node_file, read_poly_file};
use meshew_io::writers::{
    write_edge_file, write_ele_file, write_neigh_file, write_node_file, write_pbc_file,
    write_poly_file,
};

/// The CLI boundary of the shared option parser (issue #42): the mapping
/// itself lives in the meshew core, shared with the compat layer; this
/// wrapper reproduces the C++ process termination when std::stod throws,
/// which the CLI inherits from upstream main() (an uncaught exception).
pub fn parse_options(switch_str: &str) -> Options {
    match meshew::parse_options(switch_str) {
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

    let mut opts = parse_options(&switch_str);
    let mut base = input_file.clone();
    let mut ext = String::new();
    if let Some(dot) = base.rfind('.') {
        ext = base[dot..].to_string();
        base.truncate(dot);
    }
    if ext.is_empty() {
        if file_exists(&format!("{input_file}.poly")) {
            ext = ".poly".to_string();
            input_file.push_str(&ext);
        } else if let Some(resolved) = probe_fem_input(&input_file) {
            ext = resolved[input_file.len()..].to_string();
            base = resolved[..input_file.len()].to_string();
            input_file = resolved;
        }
    }
    if ext.is_empty() {
        ext = if opts.pslg { ".poly" } else { ".node" }.to_string();
        input_file.push_str(&ext);
    }

    if open_with_retry(&input_file, OpenMode::Input, true).is_none() {
        eprintln!("Cannot open {input_file}");
        return TangleStatus::TangleErrNoFile;
    }

    let mut mesh = Mesh::default();
    let mut n_attribs = 0;
    let mut n_markers = 0;
    let is_fem = matches!(ext.as_str(), ".fem" | ".fee" | ".feh" | ".fec");
    if is_fem {
        let Mesh {
            vertices,
            segments,
            holes,
            regions,
            age_defs,
            ..
        } = &mut mesh;
        if let Err(error) = read_fem_file(
            &input_file,
            vertices,
            segments,
            holes,
            regions,
            &mut opts,
            age_defs,
        ) {
            report_error(&error);
            return error.status();
        }
    } else if opts.pslg || ext == ".poly" {
        opts.pslg = true;
        if let Err(error) = read_poly_file(&input_file, &mut mesh, &mut n_attribs) {
            report_error(&error);
            return error.status();
        }
    } else if let Err(error) = read_node_file(
        &input_file,
        &mut mesh.vertices,
        &mut n_attribs,
        &mut n_markers,
    ) {
        report_error(&error);
        return error.status();
    }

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
        if !is_fem {
            eprintln!(
                "Error: -g generates a .poly from a FEMM input file (.fem/.fee/.feh/.fec); '{input_file}' is not one."
            );
            return TangleStatus::TangleErrOption;
        }
        let filename = format!("{base}_pslg.poly");
        let mut f: Box<dyn Write> = match open_with_retry(&filename, OpenMode::Output, false) {
            Some(file) => Box::new(file),
            None => {
                eprintln!("Cannot open output file {filename}");
                Box::new(io::sink())
            }
        };
        let off = if opts.zero_indexed { 0 } else { 1 };
        let mut out = String::new();
        append_int(&mut out, mesh.vertices.len() as i64);
        out.push_str(" 2 0 1\n");
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.vertices.len() {
            let point = &mesh.vertices[i];
            append_int(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            append_defaultfloat(&mut out, point.x, 17);
            out.push(' ');
            append_defaultfloat(&mut out, point.y, 17);
            out.push(' ');
            append_int(&mut out, i64::from(point.marker.as_raw()));
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        append_int(&mut out, mesh.segments.len() as i64);
        out.push_str(" 1\n");
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.segments.len() {
            let segment = &mesh.segments[i];
            append_int(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            append_int(&mut out, i64::from(segment.v0 + off));
            out.push(' ');
            append_int(&mut out, i64::from(segment.v1 + off));
            out.push(' ');
            append_int(&mut out, i64::from(segment.marker.as_raw()));
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        append_int(&mut out, mesh.holes.len() as i64);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.holes.len() {
            let hole = &mesh.holes[i];
            append_int(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            append_defaultfloat(&mut out, hole.x, 17);
            out.push(' ');
            append_defaultfloat(&mut out, hole.y, 17);
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        append_int(&mut out, mesh.regions.len() as i64);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.regions.len() {
            let region = &mesh.regions[i];
            append_int(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            append_defaultfloat(&mut out, region.x, 17);
            out.push(' ');
            append_defaultfloat(&mut out, region.y, 17);
            out.push(' ');
            append_defaultfloat(&mut out, region.attrib, 17);
            out.push(' ');
            append_defaultfloat(&mut out, region.max_area, 17);
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        if !opts.quiet {
            eprintln!(
                "Wrote PSLG to {filename} ({} verts, {} segs, {} holes, {} regions)",
                mesh.vertices.len(),
                mesh.segments.len(),
                mesh.holes.len(),
                mesh.regions.len()
            );
        }
        return TangleStatus::TangleOk;
    }

    let mut state = PipelineState::default();
    if let Err(error) = run_mesh_pipeline(&mut mesh, &opts, &mut state) {
        // The pipeline reports the quality-refinement limit reason at the
        // failure site, in the oracle's console order (before the step's
        // advisory summary); every other reason prints here.
        if !error.reported_at_source() {
            report_error(&error);
        }
        return error.status();
    }

    let out_base = format!("{base}{}", if opts.suppress_iter { "" } else { ".1" });
    write_node_file(
        &format!("{out_base}.node"),
        &mesh.vertices,
        n_attribs,
        n_markers > 0 || opts.pslg,
        &opts,
    );
    write_ele_file(&format!("{out_base}.ele"), &mesh, opts.regions, &opts);
    if opts.edges {
        write_edge_file(&format!("{out_base}.edge"), &mesh, &opts);
    }
    if opts.neighbors {
        write_neigh_file(&format!("{out_base}.neigh"), &mesh, &opts);
    }
    if opts.pslg && !opts.no_poly_out {
        write_poly_file(&format!("{out_base}.poly"), &mesh, &opts);
    }
    if !mesh.pbc_pairs.is_empty() || !mesh.age_defs.is_empty() {
        write_pbc_file(&format!("{out_base}.pbc"), &mesh, &opts);
    }

    if opts.stamp {
        let mut seg_edges = BTreeSet::new();
        for segment in &mesh.segments {
            seg_edges.insert((segment.v0.min(segment.v1), segment.v0.max(segment.v1)));
        }
        let mut stamp_edges = BTreeSet::new();
        for triangle in &mesh.triangles {
            for j in 0..3 {
                let a = triangle.v[j];
                let b = triangle.v[(j + 1) % 3];
                let edge = (a.min(b), a.max(b));
                if !seg_edges.contains(&edge) {
                    stamp_edges.insert(edge);
                }
            }
        }
        let nv = mesh.vertices.len() as i32;
        let stamp_file = format!("{base}.tstamp");
        let mut sf: Box<dyn Write> = match open_with_retry(&stamp_file, OpenMode::Output, false) {
            Some(file) => Box::new(file),
            None => {
                eprintln!("Cannot open output file {stamp_file}");
                Box::new(io::sink())
            }
        };
        let mut out = String::new();
        append_int(&mut out, i64::from(nv));
        out.push(' ');
        append_int(&mut out, stamp_edges.len() as i64);
        out.push('\n');
        let _ = sf.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.vertices.len() {
            append_int(&mut out, i as i64);
            out.push(' ');
            append_defaultfloat(&mut out, mesh.vertices[i].x, 15);
            out.push(' ');
            append_defaultfloat(&mut out, mesh.vertices[i].y, 15);
            out.push('\n');
            let _ = sf.write_all(out.as_bytes());
            out.clear();
        }
        for (a, b) in &stamp_edges {
            append_int(&mut out, i64::from(*a));
            out.push(' ');
            append_int(&mut out, i64::from(*b));
            out.push('\n');
            let _ = sf.write_all(out.as_bytes());
            out.clear();
        }
        if !opts.quiet {
            eprintln!(
                "Stamp: {nv} nodes, {} non-segment edges -> {stamp_file}",
                stamp_edges.len()
            );
        }
    }

    if !opts.quiet {
        eprint!("Wrote {out_base}.node, {out_base}.ele");
        if opts.edges {
            eprint!(", {out_base}.edge");
        }
        if opts.neighbors {
            eprint!(", {out_base}.neigh");
        }
        if opts.pslg && !opts.no_poly_out {
            eprint!(", {out_base}.poly");
        }
        if !mesh.pbc_pairs.is_empty() {
            eprint!(", {out_base}.pbc");
        }
        if opts.stamp {
            eprint!(", {base}.tstamp");
        }
        eprintln!();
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
