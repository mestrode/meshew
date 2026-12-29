// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! CLI entry of the meshew binary (ADR 0007): option parsing and the
//! tangleMain driver, transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
#![allow(clippy::needless_range_loop)]

use std::collections::BTreeSet;
use std::io::{self, Write};

use meshew::{PipelineState, runMeshPipeline};
use meshew_io::fem_reader::readFemFile;
use meshew_io::file_io::{OpenMode, fileExists, openWithRetry};
use meshew_io::mesh::{MINANGLE_MAX_VAL, Mesh, Options, TangleStatus, reportError};
use meshew_io::number_format::{appendDefaultfloat, appendInt};
use meshew_io::poly_reader::{readNodeFile, readPolyFile};
use meshew_io::strtod_impl::strtod;
use meshew_io::writers::{
    writeEdgeFile, writeEleFile, writeNeighFile, writeNodeFile, writePbcFile, writePolyFile,
};

fn stodOrAbort(num: &str) -> f64 {
    match strtod(num.as_bytes()) {
        Some((value, consumed)) if value.is_finite() => {
            let nonzero = num.as_bytes()[..consumed]
                .iter()
                .any(|byte| matches!(byte, b'1'..=b'9'));
            if (value == 0.0 && nonzero) || (value != 0.0 && value.abs() < f64::MIN_POSITIVE) {
                eprintln!("terminate called after throwing an instance of 'std::out_of_range'");
                eprintln!("  what():  stod");
                std::process::abort();
            }
            value
        }
        Some(_) => {
            eprintln!("terminate called after throwing an instance of 'std::out_of_range'");
            eprintln!("  what():  stod");
            std::process::abort();
        }
        None => {
            eprintln!("terminate called after throwing an instance of 'std::invalid_argument'");
            eprintln!("  what():  stod");
            std::process::abort();
        }
    }
}

pub fn parseOptions(switchStr: &str) -> Options {
    let mut opts = Options::default();
    let bytes = switchStr.as_bytes();
    let mut i = 0_usize;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        match c {
            b'p' => opts.pslg = true,
            b'P' => opts.no_poly_out = true,
            b'g' => opts.dump_poly = true,
            b'j' => opts.jettison = true,
            b'q' => {
                opts.quality = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    let mut req = stodOrAbort(&switchStr[start..i]);
                    if req > MINANGLE_MAX_VAL {
                        eprintln!(
                            "Warning: requested minimum angle {req} exceeds the {MINANGLE_MAX_VAL} deg termination limit; clamping to {MINANGLE_MAX_VAL}."
                        );
                        req = MINANGLE_MAX_VAL;
                    }
                    opts.min_angle = req;
                }
            }
            b'e' => opts.edges = true,
            b'A' => opts.regions = true,
            b'a' => {
                opts.area_limit = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    opts.max_area = stodOrAbort(&switchStr[start..i]);
                }
            }
            b'z' => {
                opts.zero_indexed = true;
                opts.first_index = 0;
            }
            b'Q' => opts.quiet = true,
            b'I' => opts.suppress_iter = true,
            b'O' => opts.no_holes = true,
            b'Y' => opts.no_steiner = true,
            b'n' => opts.neighbors = true,
            b'x' => opts.stamp = true,
            b'R' => opts.reorder = true,
            b'C' => {
                opts.clean_pslg = true;
                if i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    let start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                        i += 1;
                    }
                    opts.clean_tol = stodOrAbort(&switchStr[start..i]);
                }
            }
            _ => {}
        }
    }
    opts
}

pub fn printUsage() {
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

pub fn tangleMain(args: &[String]) -> TangleStatus {
    if args.len() < 2 {
        printUsage();
        return TangleStatus::TANGLE_ERR_USAGE;
    }

    let mut switchStr = String::new();
    let mut inputFile = String::new();
    for arg in args.iter().skip(1) {
        if arg.as_bytes().first() == Some(&b'-') {
            switchStr.push_str(&arg[1..]);
        } else {
            inputFile = arg.clone();
        }
    }
    if inputFile.is_empty() {
        eprintln!("No input file specified.");
        return TangleStatus::TANGLE_ERR_USAGE;
    }

    let mut opts = parseOptions(&switchStr);
    let mut base = inputFile.clone();
    let mut ext = String::new();
    if let Some(dot) = base.rfind('.') {
        ext = base[dot..].to_string();
        base.truncate(dot);
    }
    if ext.is_empty() {
        if fileExists(&format!("{inputFile}.poly")) {
            ext = ".poly".to_string();
            inputFile.push_str(&ext);
        } else {
            for tryExt in [".fem", ".fee", ".feh", ".fec"] {
                if fileExists(&format!("{inputFile}{tryExt}")) {
                    ext = tryExt.to_string();
                    inputFile.push_str(&ext);
                    base = inputFile[..inputFile.len() - 4].to_string();
                    break;
                }
            }
        }
    }
    if ext.is_empty() {
        ext = if opts.pslg { ".poly" } else { ".node" }.to_string();
        inputFile.push_str(&ext);
    }

    if openWithRetry(&inputFile, OpenMode::Input, true).is_none() {
        eprintln!("Cannot open {inputFile}");
        return TangleStatus::TANGLE_ERR_NO_FILE;
    }

    let mut mesh = Mesh::default();
    let mut nAttribs = 0;
    let mut nMarkers = 0;
    let isFem = matches!(ext.as_str(), ".fem" | ".fee" | ".feh" | ".fec");
    if isFem {
        let Mesh {
            vertices,
            segments,
            holes,
            regions,
            age_defs,
            ..
        } = &mut mesh;
        if let Err(error) = readFemFile(
            &inputFile, vertices, segments, holes, regions, &mut opts, age_defs,
        ) {
            reportError(&error);
            return error.status();
        }
    } else if opts.pslg || ext == ".poly" {
        opts.pslg = true;
        if let Err(error) = readPolyFile(&inputFile, &mut mesh, &mut nAttribs) {
            reportError(&error);
            return error.status();
        }
    } else if let Err(error) =
        readNodeFile(&inputFile, &mut mesh.vertices, &mut nAttribs, &mut nMarkers)
    {
        reportError(&error);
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
        if !isFem {
            eprintln!(
                "Error: -g generates a .poly from a FEMM input file (.fem/.fee/.feh/.fec); '{inputFile}' is not one."
            );
            return TangleStatus::TANGLE_ERR_OPTION;
        }
        let filename = format!("{base}_pslg.poly");
        let mut f: Box<dyn Write> = match openWithRetry(&filename, OpenMode::Output, false) {
            Some(file) => Box::new(file),
            None => {
                eprintln!("Cannot open output file {filename}");
                Box::new(io::sink())
            }
        };
        let off = if opts.zero_indexed { 0 } else { 1 };
        let mut out = String::new();
        appendInt(&mut out, mesh.vertices.len() as i64);
        out.push_str(" 2 0 1\n");
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.vertices.len() {
            let point = &mesh.vertices[i];
            appendInt(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            appendDefaultfloat(&mut out, point.x, 17);
            out.push(' ');
            appendDefaultfloat(&mut out, point.y, 17);
            out.push(' ');
            appendInt(&mut out, i64::from(point.marker.as_raw()));
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        appendInt(&mut out, mesh.segments.len() as i64);
        out.push_str(" 1\n");
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.segments.len() {
            let segment = &mesh.segments[i];
            appendInt(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            appendInt(&mut out, i64::from(segment.v0 + off));
            out.push(' ');
            appendInt(&mut out, i64::from(segment.v1 + off));
            out.push(' ');
            appendInt(&mut out, i64::from(segment.marker.as_raw()));
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        appendInt(&mut out, mesh.holes.len() as i64);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.holes.len() {
            let hole = &mesh.holes[i];
            appendInt(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            appendDefaultfloat(&mut out, hole.x, 17);
            out.push(' ');
            appendDefaultfloat(&mut out, hole.y, 17);
            out.push('\n');
            let _ = f.write_all(out.as_bytes());
            out.clear();
        }
        appendInt(&mut out, mesh.regions.len() as i64);
        out.push('\n');
        let _ = f.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.regions.len() {
            let region = &mesh.regions[i];
            appendInt(&mut out, i as i64 + i64::from(off));
            out.push(' ');
            appendDefaultfloat(&mut out, region.x, 17);
            out.push(' ');
            appendDefaultfloat(&mut out, region.y, 17);
            out.push(' ');
            appendDefaultfloat(&mut out, region.attrib, 17);
            out.push(' ');
            appendDefaultfloat(&mut out, region.max_area, 17);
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
        return TangleStatus::TANGLE_OK;
    }

    let mut state = PipelineState::default();
    if let Err(error) = runMeshPipeline(&mut mesh, &opts, &mut state) {
        // The pipeline reports the quality-refinement limit reason at the
        // failure site, in the oracle's console order (before the step's
        // advisory summary); every other reason prints here.
        if !error.reported_at_source() {
            reportError(&error);
        }
        return error.status();
    }

    let outBase = format!("{base}{}", if opts.suppress_iter { "" } else { ".1" });
    writeNodeFile(
        &format!("{outBase}.node"),
        &mesh.vertices,
        nAttribs,
        nMarkers > 0 || opts.pslg,
        &opts,
    );
    writeEleFile(&format!("{outBase}.ele"), &mesh, opts.regions, &opts);
    if opts.edges {
        writeEdgeFile(&format!("{outBase}.edge"), &mesh, &opts);
    }
    if opts.neighbors {
        writeNeighFile(&format!("{outBase}.neigh"), &mesh, &opts);
    }
    if opts.pslg && !opts.no_poly_out {
        writePolyFile(&format!("{outBase}.poly"), &mesh, &opts);
    }
    if !mesh.pbc_pairs.is_empty() || !mesh.age_defs.is_empty() {
        writePbcFile(&format!("{outBase}.pbc"), &mesh, &opts);
    }

    if opts.stamp {
        let mut segEdges = BTreeSet::new();
        for segment in &mesh.segments {
            segEdges.insert((segment.v0.min(segment.v1), segment.v0.max(segment.v1)));
        }
        let mut stampEdges = BTreeSet::new();
        for triangle in &mesh.triangles {
            for j in 0..3 {
                let a = triangle.v[j];
                let b = triangle.v[(j + 1) % 3];
                let edge = (a.min(b), a.max(b));
                if !segEdges.contains(&edge) {
                    stampEdges.insert(edge);
                }
            }
        }
        let nv = mesh.vertices.len() as i32;
        let stampFile = format!("{base}.tstamp");
        let mut sf: Box<dyn Write> = match openWithRetry(&stampFile, OpenMode::Output, false) {
            Some(file) => Box::new(file),
            None => {
                eprintln!("Cannot open output file {stampFile}");
                Box::new(io::sink())
            }
        };
        let mut out = String::new();
        appendInt(&mut out, i64::from(nv));
        out.push(' ');
        appendInt(&mut out, stampEdges.len() as i64);
        out.push('\n');
        let _ = sf.write_all(out.as_bytes());
        out.clear();
        for i in 0..mesh.vertices.len() {
            appendInt(&mut out, i as i64);
            out.push(' ');
            appendDefaultfloat(&mut out, mesh.vertices[i].x, 15);
            out.push(' ');
            appendDefaultfloat(&mut out, mesh.vertices[i].y, 15);
            out.push('\n');
            let _ = sf.write_all(out.as_bytes());
            out.clear();
        }
        for (a, b) in &stampEdges {
            appendInt(&mut out, i64::from(*a));
            out.push(' ');
            appendInt(&mut out, i64::from(*b));
            out.push('\n');
            let _ = sf.write_all(out.as_bytes());
            out.clear();
        }
        if !opts.quiet {
            eprintln!(
                "Stamp: {nv} nodes, {} non-segment edges -> {stampFile}",
                stampEdges.len()
            );
        }
    }

    if !opts.quiet {
        eprint!("Wrote {outBase}.node, {outBase}.ele");
        if opts.edges {
            eprint!(", {outBase}.edge");
        }
        if opts.neighbors {
            eprint!(", {outBase}.neigh");
        }
        if opts.pslg && !opts.no_poly_out {
            eprint!(", {outBase}.poly");
        }
        if !mesh.pbc_pairs.is_empty() {
            eprint!(", {outBase}.pbc");
        }
        if opts.stamp {
            eprint!(", {base}.tstamp");
        }
        eprintln!();
    }
    TangleStatus::TANGLE_OK
}

pub fn platformMain() -> i32 {
    let args: Vec<String> = std::env::args_os()
        .map(|arg| {
            arg.into_string()
                .unwrap_or_else(|arg| arg.to_string_lossy().into_owned())
        })
        .collect();
    tangleMain(&args) as i32
}
