// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! FEMM `.fem`/`.fee`/`.feh`/`.fec` reader transliterated from `tangle.cpp`.
// Stage 0 keeps the C++ index loops, cursor structure, and parsed-but-unused fields.
//!
//! Module group (ADR 0029): `cursor` holds the line cursor and the
//! number/text parsing helpers, `sections` the keyword-section parsers
//! (ADR 0016), `age` the air-gap-element machinery, and `emission` the
//! segment/arc emission, PBC pairing and region defaults. This module
//! owns the input-resolution seam, the shared parse state and
//! `read_fem_file` as the single public entry (ADR 0017).

#![allow(clippy::if_same_then_else, clippy::manual_pattern_char_comparison)]

use crate::console::ConsoleSink;
use crate::file_io::{OpenMode, file_exists, open_with_retry};
use crate::mesh::{MINANGLE_MAX_VAL, Marker, Mesh, Options, TangleError, cpp_min};
use std::io::Read;

mod age;
mod cursor;
mod emission;
mod sections;

pub use self::age::age_ring_problem;
pub use self::cursor::{parse_nums, starts_with_ignore_ascii_case, strip_key};

use self::age::{build_age_defs, build_age_info, collect_age_arc_indices, tune_age_arcs};
use self::cursor::{LineCursor, parse_double, parse_int};
use self::emission::{
    apply_default_region_area, apply_segment_lfs, build_arc_chord_overrides,
    discretize_arcs_and_ranges, emit_fem_segments_and_ranges, pair_periodic_boundaries,
    validate_point_refs,
};
use self::sections::{
    parse_arcs, parse_bdry_props, parse_block_labels, parse_holes, parse_points, parse_segments,
    skip_prop_section,
};

/// The FEMM input extensions, in the vendor probe order (vendor/tangle/
/// tangle.cpp, tangle_mesh_fem and the resolution probes in main()).
pub const FEM_INPUT_EXTENSIONS: [&str; 4] = [".fem", ".fee", ".feh", ".fec"];

/// The FEMM extension of a full filename, if it carries one. A full FEMM
/// filename is honored as-is, never strip-and-reguessed (vendor/tangle/
/// tangle.cpp, tangle_mesh_fem). Byte comparison, so multibyte names cannot
/// panic where the C++ byte compare cannot.
pub fn fem_input_extension(name: &str) -> Option<&'static str> {
    FEM_INPUT_EXTENSIONS
        .iter()
        .find(|ext| {
            let (name_bytes, ext_bytes) = (name.as_bytes(), ext.as_bytes());
            name_bytes.len() >= ext_bytes.len()
                && &name_bytes[name_bytes.len() - ext_bytes.len()..] == ext_bytes
        })
        .copied()
}

/// Probes a bare base for an existing FEMM input file, in the vendor order
/// .fem, .fee, .feh, .fec. The probe is an attribute query, not an open: a
/// lock-held file still exists and must resolve (vendor/tangle/tangle.cpp).
/// Returns the resolved filename.
pub fn probe_fem_input(base: &str) -> Option<String> {
    FEM_INPUT_EXTENSIONS
        .iter()
        .find(|ext| file_exists(&format!("{base}{ext}")))
        .map(|ext| format!("{base}{ext}"))
}

/// Resolves a FEMM input name the way tangle_mesh_fem does: a full filename
/// with a FEMM extension is honored as-is, a bare base is probed by attribute
/// query in the order .fem, .fee, .feh, .fec. The openWithRetry policy rides
/// inside read_fem_file. This is the single input-resolution seam shared by
/// the CLI probe and the compat entry (issue #42, ADR 0002); boundaries never
/// duplicate it.
pub fn resolve_fem_input(name: &str) -> Option<String> {
    if fem_input_extension(name).is_some() {
        Some(name.to_string())
    } else {
        probe_fem_input(name)
    }
}

#[derive(Default)]
struct BdryProp {
    name: String,
    format: i32,
    inner_angle: f64,
    outer_angle: f64,
}

#[derive(Default)]
struct FemArc {
    n0: i32,
    n1: i32,
    arc_length: f64,
    max_side_length: f64,
    marker: Marker,
}

#[derive(Default)]
struct FemSeg {
    n0: i32,
    n1: i32,
    max_side_length: f64,
    marker: Marker,
}

/// The accumulated per-file parse state shared by the section parsers:
/// the format flags derived from the file extension, the scalar header
/// values, and the collections the keyword sections fill. The output
/// vectors (pts/segs/holes/regions/age_defs) stay read_fem_file
/// parameters; this struct carries only what the sections pass between
/// each other.
struct FemState {
    has_conductors: bool,
    is_magnetics: bool,
    is_heat: bool,
    fmt_periodic: i32,
    fmt_antiperiodic: i32,
    fmt_periodic_age: i32,
    fmt_antiperiod_age: i32,
    min_angle: f64,
    do_smart_mesh: i32,
    n_bdry_props: i32,
    ext_ro: f64,
    ext_ri: f64,
    ext_region_indices: Vec<i32>,
    bdry_props: Vec<BdryProp>,
    arcs: Vec<FemArc>,
    fem_segs: Vec<FemSeg>,
}

/// The boundary-property index a negative segment/arc marker maps to, when
/// the boundary property's format is one of the two accepted formats.
/// None on a non-boundary marker, an out-of-range boundary index, or a
/// foreign format: the shared filter of the AGE and PBC collection loops.
fn bdry_prop_index(state: &FemState, marker: Marker, fmt_a: i32, fmt_b: i32) -> Option<i32> {
    if marker.as_raw() >= 0 {
        return None;
    }
    let bdry_idx = marker.boundary_index();
    if bdry_idx < 0 || bdry_idx >= state.bdry_props.len() as i32 {
        return None;
    }
    let format = state.bdry_props[bdry_idx as usize].format;
    if format != fmt_a && format != fmt_b {
        return None;
    }
    Some(bdry_idx)
}

/// Reads one FEMM input file (`.fem`/`.fee`/`.feh`/`.fec`) into the
/// interchange [`Mesh`] and forces the FEMM option matrix on `opts`
/// (ADR 0017): the caller hands over the same `Mesh` that the pipeline and
/// the writers consume, mirroring `read_poly_file`'s fill-in-place shape.
pub fn read_fem_file(
    filename: &str,
    mesh: &mut Mesh,
    opts: &mut Options,
    sink: &mut dyn ConsoleSink,
) -> Result<(), TangleError> {
    let Mesh {
        vertices: pts,
        segments: segs,
        holes,
        regions,
        age_defs,
        ..
    } = mesh;
    let Some(mut file) = open_with_retry(filename, OpenMode::Input, true, sink) else {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    };
    let mut data = Vec::new();
    if file.read_to_end(&mut data).is_err() {
        return Err(TangleError::Parse(String::new()));
    }
    let mut lines = LineCursor { data, pos: 0 };

    let mut has_conductors = false;
    let mut is_magnetics = true;
    let mut is_heat = false;
    if let Some(dot) = filename.rfind('.') {
        let ext = &filename[dot..];
        if ext == ".fee" || ext == ".feh" || ext == ".fec" {
            has_conductors = true;
            is_magnetics = false;
        }
        if ext == ".feh" {
            is_heat = true;
        }
    }
    let fmt_periodic = if is_magnetics {
        4
    } else if is_heat {
        4
    } else {
        3
    };
    let fmt_antiperiodic = if is_magnetics {
        5
    } else if is_heat {
        5
    } else {
        4
    };
    let fmt_periodic_age = if is_magnetics { 6 } else { -1 };
    let fmt_antiperiod_age = if is_magnetics { 7 } else { -1 };

    let mut state = FemState {
        has_conductors,
        is_magnetics,
        is_heat,
        fmt_periodic,
        fmt_antiperiodic,
        fmt_periodic_age,
        fmt_antiperiod_age,
        min_angle: 20.0,
        do_smart_mesh: 0,
        n_bdry_props: 0,
        ext_ro: 0.0,
        ext_ri: 0.0,
        ext_region_indices: Vec::new(),
        bdry_props: Vec::new(),
        arcs: Vec::new(),
        fem_segs: Vec::new(),
    };

    while let Some(line) = lines.getline() {
        let trimmed = line.trim_start_matches(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n'));
        if trimmed.is_empty() {
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[format]")
            || starts_with_ignore_ascii_case(trimmed, "[frequency]")
            || starts_with_ignore_ascii_case(trimmed, "[precision]")
            || starts_with_ignore_ascii_case(trimmed, "[depth]")
            || starts_with_ignore_ascii_case(trimmed, "[lengthunits]")
            || starts_with_ignore_ascii_case(trimmed, "[problemtype]")
            || starts_with_ignore_ascii_case(trimmed, "[coordinates]")
            || starts_with_ignore_ascii_case(trimmed, "[acsolver]")
            || starts_with_ignore_ascii_case(trimmed, "[prevtype]")
            || starts_with_ignore_ascii_case(trimmed, "[prevsoln]")
            || starts_with_ignore_ascii_case(trimmed, "[comment]")
            || starts_with_ignore_ascii_case(trimmed, "[extzo]")
        {
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[extro]") {
            if let Some(value) = parse_double(&strip_key(trimmed)) {
                state.ext_ro = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[extri]") {
            if let Some(value) = parse_double(&strip_key(trimmed)) {
                state.ext_ri = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[minangle]") {
            if let Some(value) = parse_double(&strip_key(trimmed)) {
                state.min_angle = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[dosmartmesh]") {
            if let Some(value) = parse_int(&strip_key(trimmed)) {
                state.do_smart_mesh = value;
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[bdryprops]") {
            parse_bdry_props(&mut lines, &mut state, trimmed);
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[pointprops]") {
            skip_prop_section(
                &mut lines,
                parse_int(&strip_key(trimmed)).unwrap_or(0),
                ("<EndPoint>", "<endpoint>"),
            );
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[blockprops]") {
            skip_prop_section(
                &mut lines,
                parse_int(&strip_key(trimmed)).unwrap_or(0),
                ("<EndBlock>", "<endblock>"),
            );
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[circuitprops]") {
            skip_prop_section(
                &mut lines,
                parse_int(&strip_key(trimmed)).unwrap_or(0),
                ("<EndCircuit>", "<endcircuit>"),
            );
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[conductorprops]") {
            skip_prop_section(
                &mut lines,
                parse_int(&strip_key(trimmed)).unwrap_or(0),
                ("<EndConductor>", "<endconductor>"),
            );
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numpoints]") {
            parse_points(&mut lines, &state, pts, trimmed);
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numsegments]") {
            parse_segments(&mut lines, &mut state, trimmed);
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numarcsegments]") {
            parse_arcs(&mut lines, &mut state, trimmed);
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numholes]") {
            parse_holes(&mut lines, holes, trimmed);
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numblocklabels]") {
            parse_block_labels(&mut lines, &mut state, regions, trimmed);
            continue;
        }
    }

    validate_point_refs(&state, pts)?;
    apply_segment_lfs(&state, pts);
    let fem_seg_range = emit_fem_segments_and_ranges(&state, segs);
    let mut age_info_map = build_age_info(&state, pts);
    let age_arc_indices = collect_age_arc_indices(&age_info_map);
    tune_age_arcs(&mut state, &mut age_info_map);
    let arc_chord_override = build_arc_chord_overrides(&state);
    let fem_arc_range =
        discretize_arcs_and_ranges(&state, pts, segs, &age_arc_indices, &arc_chord_override);
    build_age_defs(&state, &age_info_map, &fem_arc_range, pts, segs, age_defs)?;
    pair_periodic_boundaries(&state, &fem_seg_range, &fem_arc_range, segs)?;
    apply_default_region_area(&state, regions, pts);

    opts.pslg = true;
    opts.clean_pslg = true;
    opts.reorder = true;
    opts.quality = true;
    opts.min_angle = cpp_min(state.min_angle, MINANGLE_MAX_VAL);
    opts.edges = true;
    opts.regions = true;
    opts.area_limit = true;
    opts.zero_indexed = true;
    opts.suppress_iter = true;
    opts.jettison = true;
    opts.no_poly_out = true;
    opts.no_lfs_output = true;

    let _ = (
        &state.is_magnetics,
        &state.is_heat,
        &state.ext_ro,
        &state.ext_ri,
        &state.ext_region_indices,
        state.n_bdry_props,
    );
    Ok(())
}
