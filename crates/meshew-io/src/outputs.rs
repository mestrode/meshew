// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The one home of the output-set policy (ADR 0020): which output files
//! exist under which options, the out_base naming, and the console lines
//! that report them. The eight write_* functions and the open_output
//! seam (issue #52) stay untouched behind this module; writers are
//! nonfatal by design, so neither entry point returns a Result.

use crate::console::ConsoleSink;
use crate::mesh::{Mesh, Options};
use crate::writers::{
    write_edge_file, write_ele_file, write_neigh_file, write_node_file, write_pbc_file,
    write_poly_file, write_pslg_dump_file, write_stamp_file,
};

/// The files one `write_outputs` call wrote: the always-present .node and
/// .ele outputs plus every option-gated output as `Some(filename)` when it
/// exists. The filenames are the exact paths handed to the writers.
pub struct OutputSet {
    pub node: String,
    pub ele: String,
    pub edge: Option<String>,
    pub neigh: Option<String>,
    pub poly: Option<String>,
    pub pbc: Option<String>,
    pub tstamp: Option<String>,
}

/// Writes the mesh's output files for these options and reports them on
/// the console (vendor anchor: the output tail of main(),
/// vendor/tangle/tangle.cpp). Owns the out_base naming (base plus ".1"
/// unless suppress_iter), the seven-file policy, the derived flags
/// (has_markers = n_markers > 0 || opts.pslg) and the console lines, the
/// latter gated on !quiet.
pub fn write_outputs(
    base: &str,
    mesh: &Mesh,
    opts: &Options,
    n_attribs: i32,
    n_markers: i32,
    sink: &mut dyn ConsoleSink,
) -> OutputSet {
    let out_base = format!("{base}{}", if opts.suppress_iter { "" } else { ".1" });

    let node = format!("{out_base}.node");
    write_node_file(
        &node,
        &mesh.vertices,
        n_attribs,
        n_markers > 0 || opts.pslg,
        opts,
        sink,
    );
    let ele = format!("{out_base}.ele");
    write_ele_file(&ele, mesh, opts.regions, opts, sink);

    let edge = if opts.edges {
        let name = format!("{out_base}.edge");
        write_edge_file(&name, mesh, opts, sink);
        Some(name)
    } else {
        None
    };
    let neigh = if opts.neighbors {
        let name = format!("{out_base}.neigh");
        write_neigh_file(&name, mesh, opts, sink);
        Some(name)
    } else {
        None
    };
    let poly = if opts.pslg && !opts.no_poly_out {
        let name = format!("{out_base}.poly");
        write_poly_file(&name, mesh, opts, sink);
        Some(name)
    } else {
        None
    };
    let pbc = if !mesh.pbc_pairs.is_empty() || !mesh.age_defs.is_empty() {
        let name = format!("{out_base}.pbc");
        write_pbc_file(&name, mesh, opts, sink);
        Some(name)
    } else {
        None
    };

    let tstamp = if opts.stamp {
        let name = format!("{base}.tstamp");
        let stamp_edges = write_stamp_file(&name, mesh, sink);
        if !opts.quiet {
            let nv = mesh.vertices.len() as i32;
            eprintln!("Stamp: {nv} nodes, {stamp_edges} non-segment edges -> {name}");
        }
        Some(name)
    } else {
        None
    };

    if !opts.quiet {
        // The console line reports the written set: every gate reads the
        // output this function just produced, so the report cannot
        // drift from the write policy. The .pbc entry is the one vendor
        // exception: the vendor lists .pbc only for periodic
        // boundaries, while the file is also written for AGE-only
        // meshes (pbc_pairs empty, age_defs non-empty); that asymmetry
        // stays transliterated, not derived from the written set.
        eprint!("Wrote {out_base}.node, {out_base}.ele");
        if edge.is_some() {
            eprint!(", {out_base}.edge");
        }
        if neigh.is_some() {
            eprint!(", {out_base}.neigh");
        }
        if poly.is_some() {
            eprint!(", {out_base}.poly");
        }
        if !mesh.pbc_pairs.is_empty() {
            eprint!(", {out_base}.pbc");
        }
        if tstamp.is_some() {
            eprint!(", {base}.tstamp");
        }
        eprintln!();
    }

    OutputSet {
        node,
        ele,
        edge,
        neigh,
        poly,
        pbc,
        tstamp,
    }
}

/// Writes the standalone PSLG dump of the -g switch and reports it on the
/// console; returns the {base}_pslg.poly filename (vendor anchor: the
/// dump branch of main(), vendor/tangle/tangle.cpp).
pub fn write_pslg_dump(
    base: &str,
    mesh: &Mesh,
    opts: &Options,
    sink: &mut dyn ConsoleSink,
) -> String {
    let filename = format!("{base}_pslg.poly");
    write_pslg_dump_file(&filename, mesh, opts, sink);
    if !opts.quiet {
        eprintln!(
            "Wrote PSLG to {filename} ({} verts, {} segs, {} holes, {} regions)",
            mesh.vertices.len(),
            mesh.segments.len(),
            mesh.holes.len(),
            mesh.regions.len()
        );
    }
    filename
}
