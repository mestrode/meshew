// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! FEMM `.fem`/`.fee`/`.feh`/`.fec` reader transliterated from `tangle.cpp`.
// Stage 0 keeps the C++ index loops, cursor structure, and parsed-but-unused fields.
#![allow(
    clippy::collapsible_if,
    clippy::explicit_counter_loop,
    clippy::if_same_then_else,
    clippy::manual_ignore_case_cmp,
    clippy::manual_pattern_char_comparison,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::needless_range_loop
)]

use crate::file_io::{OpenMode, file_exists, open_with_retry};
use crate::mesh::{
    AGEDef, Hole, MINANGLE_MAX_VAL, Marker, Options, Point, Region, Segment, TangleError,
    cpp_int_cast, cpp_max, cpp_min,
};
use crate::number_format::append_defaultfloat;
use crate::strtod_impl::strtod;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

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

pub fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    if s.len() < prefix.len() {
        return false;
    }
    s.bytes()
        .zip(prefix.bytes())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

pub fn strip_key(line: &str) -> String {
    match line.find('=') {
        Some(equal) => line[equal + 1..].to_string(),
        None => String::new(),
    }
}

pub fn parse_nums(line: &str, out: &mut [f64], max_n: i32) -> i32 {
    let bytes = line.as_bytes();
    let mut cursor = 0_usize;
    let mut n = 0_i32;
    let limit = (max_n.max(0) as usize).min(out.len());
    while (n as usize) < limit {
        while bytes
            .get(cursor)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
        {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            break;
        }
        let Some((value, consumed)) = strtod(&bytes[cursor..]) else {
            break;
        };
        out[n as usize] = value;
        n += 1;
        cursor += consumed;
    }
    n
}

fn stream_cursor(line: &str) -> usize {
    let bytes = line.as_bytes();
    let mut cursor = 0;
    while bytes
        .get(cursor)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
    {
        cursor += 1;
    }
    cursor
}

// istringstream uses num_get rather than strtod for header fields. In the C
// locale it accepts decimal integers only, clamps overflow, and stores zero on
// a conversion failure. An empty stream fails before num_get and leaves the
// destination unchanged, represented by None here.
fn parse_int(line: &str) -> Option<i32> {
    let bytes = line.as_bytes();
    let start = stream_cursor(line);
    let mut cursor = start;
    if cursor >= bytes.len() {
        return None;
    }
    if matches!(bytes[cursor], b'-' | b'+') {
        cursor += 1;
    }
    let first_digit = cursor;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == first_digit {
        return Some(0);
    }
    let Some((value, _)) = strtod(&bytes[start..cursor]) else {
        return Some(0);
    };
    if value <= -2_147_483_648.0 {
        Some(i32::MIN)
    } else if value >= 2_147_483_648.0 {
        Some(i32::MAX)
    } else {
        Some(value as i32)
    }
}

// libstdc++'s C-locale num_get double path shares strtod's decimal rounding,
// but rejects inf/nan, stops a hexadecimal-looking input after its leading
// zeroes, and clamps decimal overflow to DBL_MAX while setting failbit.
fn parse_double(line: &str) -> Option<f64> {
    let bytes = line.as_bytes();
    let start = stream_cursor(line);
    if start >= bytes.len() {
        return None;
    }
    let mut cursor = start;
    if matches!(bytes[cursor], b'-' | b'+') {
        cursor += 1;
    }
    if cursor >= bytes.len() || bytes[cursor].is_ascii_alphabetic() {
        return Some(0.0);
    }
    let mut zeroes = cursor;
    while bytes.get(zeroes) == Some(&b'0') {
        zeroes += 1;
    }
    if zeroes > cursor && matches!(bytes.get(zeroes), Some(b'x' | b'X')) {
        return strtod(&bytes[start..zeroes])
            .map(|(value, _)| value)
            .or(Some(0.0));
    }
    match strtod(&bytes[start..]) {
        Some((value, _)) if value == f64::INFINITY => Some(f64::MAX),
        Some((value, _)) if value == f64::NEG_INFINITY => Some(-f64::MAX),
        Some((value, _)) => Some(value),
        None => Some(0.0),
    }
}

fn cpp_lround(value: f64) -> i64 {
    let rounded = value.round();
    if !rounded.is_finite()
        || rounded < -9_223_372_036_854_775_808.0
        || rounded >= 9_223_372_036_854_775_808.0
    {
        i64::MIN
    } else {
        rounded as i64
    }
}

fn defaultfloat6(value: f64) -> String {
    let mut out = String::new();
    append_defaultfloat(&mut out, value, 6);
    out
}

pub fn age_ring_problem(age: &AGEDef) -> String {
    let ni = age.inner_nodes.len();
    let no = age.outer_nodes.len();
    if ni < 1 || ni != no || age.n != ni as i32 {
        return format!("its inner and outer arcs carry different numbers of nodes ({ni} vs {no})");
    }
    if !(age.total_arc_length > 0.0) {
        return "it spans no angle".to_string();
    }
    let n = age.n;
    let dtta = age.total_arc_length / n as f64;
    let n0 = cpp_lround(360.0 / dtta);
    let n1 = cpp_lround(360.0 / age.total_arc_length);
    if n1 < 1 || n1.wrapping_mul(i64::from(n)) != n0 {
        return format!(
            "it spans {} degrees, which does not tile a full circle (360 / span must be a whole number of copies)",
            defaultfloat6(age.total_arc_length)
        );
    }
    String::new()
}

fn percent1e_round_trip(value: f64) -> f64 {
    let text = format!("{value:.1e}");
    strtod(text.as_bytes()).map_or(value, |(parsed, _)| parsed)
}

fn set_lfs(point: &mut Point, value: f64) {
    point.lfs = if point.lfs > 0.0 {
        cpp_min(point.lfs, value)
    } else {
        value
    };
}

fn ring_mut(age: &mut AGEDef, outer: bool) -> &mut Vec<i32> {
    if outer {
        &mut age.outer_nodes
    } else {
        &mut age.inner_nodes
    }
}

fn dedup(nodes: &mut Vec<i32>) {
    if nodes.len() < 2 {
        return;
    }
    let mut out = Vec::with_capacity(nodes.len());
    out.push(nodes[0]);
    for i in 1..nodes.len() {
        if nodes[i] != nodes[i - 1] {
            out.push(nodes[i]);
        }
    }
    *nodes = out;
}

fn angle_sort(nodes: &mut [i32], pts: &[Point], cx: f64, cy: f64) {
    nodes.sort_by(|a, b| {
        let ang_a = (pts[*a as usize].y - cy).atan2(pts[*a as usize].x - cx);
        let ang_b = (pts[*b as usize].y - cy).atan2(pts[*b as usize].x - cx);
        ang_a.partial_cmp(&ang_b).unwrap_or(Ordering::Equal)
    });
}

struct LineCursor {
    data: Vec<u8>,
    pos: usize,
}

impl LineCursor {
    fn getline(&mut self) -> Option<String> {
        if self.pos >= self.data.len() {
            return None;
        }
        let start = self.pos;
        while self.data.get(self.pos).is_some_and(|byte| *byte != b'\n') {
            self.pos += 1;
        }
        let end = self.pos;
        if self.pos < self.data.len() {
            self.pos += 1;
        }
        Some(String::from_utf8_lossy(&self.data[start..end]).into_owned())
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

#[derive(Default)]
struct AGEInfo {
    bdry_idx: i32,
    total_arc_length: f64,
    total_arc_elements: i32,
    ri: f64,
    ro: f64,
    cx: f64,
    cy: f64,
    arc_indices: Vec<usize>,
}

#[allow(unused_variables, unused_assignments)]
pub fn read_fem_file(
    filename: &str,
    pts: &mut Vec<Point>,
    segs: &mut Vec<Segment>,
    holes: &mut Vec<Hole>,
    regions: &mut Vec<Region>,
    opts: &mut Options,
    age_defs: &mut Vec<AGEDef>,
) -> Result<(), TangleError> {
    let Some(mut file) = open_with_retry(filename, OpenMode::Input, true) else {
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

    const LINEFRACTION: f64 = 100.0;
    const BBOXFRACTION: f64 = 100.0;

    let mut min_angle = 20.0;
    let mut do_smart_mesh = 0;
    let mut n_bdry_props = 0;
    let mut ext_ro = 0.0;
    let mut ext_ri = 0.0;
    let mut ext_region_indices = Vec::new();
    let mut bdry_props: Vec<BdryProp> = Vec::new();
    let mut arcs: Vec<FemArc> = Vec::new();
    let mut fem_segs: Vec<FemSeg> = Vec::new();

    while let Some(mut line) = lines.getline() {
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
                ext_ro = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[extri]") {
            if let Some(value) = parse_double(&strip_key(trimmed)) {
                ext_ri = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[minangle]") {
            if let Some(value) = parse_double(&strip_key(trimmed)) {
                min_angle = value;
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[dosmartmesh]") {
            if let Some(value) = parse_int(&strip_key(trimmed)) {
                do_smart_mesh = value;
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[bdryprops]") {
            n_bdry_props = parse_int(&strip_key(trimmed)).unwrap_or(n_bdry_props);
            bdry_props.resize_with(n_bdry_props as usize, BdryProp::default);
            let mut seen = 0;
            while seen < n_bdry_props {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<BdryName>") || line.contains("<bdryname>") {
                    if let Some(equal) = line.find('=') {
                        let value = line[equal + 1..]
                            .trim_matches(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n' | '"'));
                        if !value.is_empty() {
                            bdry_props[seen as usize].name = value.to_string();
                        }
                    }
                }
                if line.contains("<BdryType>") || line.contains("<bdrytype>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parse_int(&line[equal + 1..]) {
                            bdry_props[seen as usize].format = value;
                        }
                    }
                }
                if line.contains("<innerangle>") || line.contains("<InnerAngle>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parse_double(&line[equal + 1..]) {
                            bdry_props[seen as usize].inner_angle = value;
                        }
                    }
                }
                if line.contains("<outerangle>") || line.contains("<OuterAngle>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parse_double(&line[equal + 1..]) {
                            bdry_props[seen as usize].outer_angle = value;
                        }
                    }
                }
                if line.contains("<EndBdry>") || line.contains("<endbdry>") {
                    seen += 1;
                }
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[pointprops]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            let mut seen = 0;
            while seen < n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<EndPoint>") || line.contains("<endpoint>") {
                    seen += 1;
                }
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[blockprops]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            let mut seen = 0;
            while seen < n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<EndBlock>") || line.contains("<endblock>") {
                    seen += 1;
                }
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[circuitprops]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            let mut seen = 0;
            while seen < n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<EndCircuit>") || line.contains("<endcircuit>") {
                    seen += 1;
                }
            }
            continue;
        }
        if starts_with_ignore_ascii_case(trimmed, "[conductorprops]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            let mut seen = 0;
            while seen < n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<EndConductor>") || line.contains("<endconductor>") {
                    seen += 1;
                }
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numpoints]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            pts.resize(n as usize, Point::default());
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 6];
                let got = parse_nums(&line, &mut values, 6);
                let mut bmark = 0;
                let mut group = 0;
                let mut conductor = 0;
                let mut pt_lfs = -1.0;
                if got > 0 {
                    pts[i].x = values[0];
                }
                if got > 1 {
                    pts[i].y = values[1];
                }
                if got > 2 {
                    bmark = cpp_int_cast(values[2]);
                }
                if got > 3 {
                    group = cpp_int_cast(values[3]);
                }
                if has_conductors {
                    if got > 4 {
                        conductor = cpp_int_cast(values[4]);
                    }
                    if got > 5 {
                        pt_lfs = values[5];
                    }
                } else if got > 4 {
                    pt_lfs = values[4];
                }
                pts[i].id = i as i32;
                pts[i].marker = Marker::from_parts(bmark, conductor);
                if pt_lfs > 0.0 {
                    pts[i].lfs = pt_lfs;
                }
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numsegments]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            fem_segs.resize_with(n as usize, FemSeg::default);
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 7];
                let got = parse_nums(&line, &mut values, 7);
                let mut bmark = 0;
                let mut hidden = 0;
                let mut group = 0;
                let mut conductor = 0;
                fem_segs[i].n0 = 0;
                fem_segs[i].n1 = 0;
                fem_segs[i].max_side_length = 0.0;
                if got > 0 {
                    fem_segs[i].n0 = cpp_int_cast(values[0]);
                }
                if got > 1 {
                    fem_segs[i].n1 = cpp_int_cast(values[1]);
                }
                if got > 2 {
                    fem_segs[i].max_side_length = values[2];
                }
                if got > 3 {
                    bmark = cpp_int_cast(values[3]);
                }
                if got > 4 {
                    hidden = cpp_int_cast(values[4]);
                }
                if got > 5 {
                    group = cpp_int_cast(values[5]);
                }
                if has_conductors && got > 6 {
                    conductor = cpp_int_cast(values[6]);
                }
                fem_segs[i].marker = Marker::from_parts_negated(bmark, conductor);
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numarcsegments]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            arcs.resize_with(n as usize, FemArc::default);
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 9];
                let got = parse_nums(&line, &mut values, 9);
                let mut bmark = 0;
                let mut hidden = 0;
                let mut group = 0;
                let mut conductor = 0;
                arcs[i].n0 = 0;
                arcs[i].n1 = 0;
                arcs[i].arc_length = 0.0;
                arcs[i].max_side_length = 0.0;
                if got > 0 {
                    arcs[i].n0 = cpp_int_cast(values[0]);
                }
                if got > 1 {
                    arcs[i].n1 = cpp_int_cast(values[1]);
                }
                if got > 2 {
                    arcs[i].arc_length = values[2];
                }
                if got > 3 {
                    arcs[i].max_side_length = values[3];
                }
                if got > 4 {
                    bmark = cpp_int_cast(values[4]);
                }
                if got > 5 {
                    hidden = cpp_int_cast(values[5]);
                }
                if got > 6 {
                    group = cpp_int_cast(values[6]);
                }
                if has_conductors && got > 7 {
                    conductor = cpp_int_cast(values[7]);
                }
                arcs[i].marker = Marker::from_parts_negated(bmark, conductor);
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numholes]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            for _ in 0..n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 2];
                let got = parse_nums(&line, &mut values, 2);
                let mut hole = Hole::default();
                if got > 0 {
                    hole.x = values[0];
                }
                if got > 1 {
                    hole.y = values[1];
                }
                holes.push(hole);
            }
            continue;
        }

        if starts_with_ignore_ascii_case(trimmed, "[numblocklabels]") {
            let n = parse_int(&strip_key(trimmed)).unwrap_or(0);
            let mut k = 0;
            for _ in 0..n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 9];
                let got = parse_nums(&line, &mut values, 9);
                let mut x = 0.0;
                let mut y = 0.0;
                let mut diam = -1.0;
                let mut mag_dir = 0.0;
                let mut block_type = 0;
                let mut circ_idx = 0;
                let mut group = 0;
                let mut turns = 1;
                let mut is_ext = 0;
                if got > 0 {
                    x = values[0];
                }
                if got > 1 {
                    y = values[1];
                }
                if got > 2 {
                    block_type = cpp_int_cast(values[2]);
                }
                if got > 3 {
                    diam = values[3];
                }
                if got > 4 {
                    circ_idx = cpp_int_cast(values[4]);
                }
                if got > 5 {
                    mag_dir = values[5];
                }
                if got > 6 {
                    group = cpp_int_cast(values[6]);
                }
                if got > 7 {
                    turns = cpp_int_cast(values[7]);
                }
                if got > 8 {
                    is_ext = cpp_int_cast(values[8]);
                }
                let mut region = Region {
                    x,
                    y,
                    attrib: (k + 1) as f64,
                    max_area: -1.0,
                };
                if diam > 0.0 {
                    region.max_area = std::f64::consts::PI * diam * diam / 4.0;
                }
                regions.push(region);
                if is_ext != 0 {
                    ext_region_indices.push(regions.len() as i32 - 1);
                }
                k += 1;
            }
            continue;
        }
    }

    for (i, segment) in fem_segs.iter().enumerate() {
        for v in [segment.n0, segment.n1] {
            if v < 0 || v >= pts.len() as i32 {
                return Err(TangleError::Parse(format!(
                    "Error: segment {i} references point {v} but [NumPoints] = {}",
                    pts.len()
                )));
            }
        }
    }
    for (i, arc) in arcs.iter().enumerate() {
        for v in [arc.n0, arc.n1] {
            if v < 0 || v >= pts.len() as i32 {
                return Err(TangleError::Parse(format!(
                    "Error: arc segment {i} references point {v} but [NumPoints] = {}",
                    pts.len()
                )));
            }
        }
    }

    if do_smart_mesh != 0 && !fem_segs.is_empty() {
        let mut total_len = 0.0;
        for segment in &fem_segs {
            let dx = pts[segment.n0 as usize].x - pts[segment.n1 as usize].x;
            let dy = pts[segment.n0 as usize].y - pts[segment.n1 as usize].y;
            total_len += (dx * dx + dy * dy).sqrt();
        }
        let d_l = (total_len / fem_segs.len() as f64) / LINEFRACTION;
        for segment in &fem_segs {
            set_lfs(&mut pts[segment.n0 as usize], d_l);
            set_lfs(&mut pts[segment.n1 as usize], d_l);
        }
    }

    for segment in &fem_segs {
        if segment.max_side_length > 0.0 {
            set_lfs(&mut pts[segment.n0 as usize], segment.max_side_length);
            set_lfs(&mut pts[segment.n1 as usize], segment.max_side_length);
        }
    }

    let mut fem_seg_range = vec![(0_i32, 0_i32); fem_segs.len()];
    for (i, segment) in fem_segs.iter().enumerate() {
        let seg_lfs = if segment.max_side_length > 0.0 {
            segment.max_side_length
        } else {
            -1.0
        };
        fem_seg_range[i] = (segs.len() as i32, 1);
        segs.push(Segment {
            v0: segment.n0,
            v1: segment.n1,
            marker: segment.marker,
            lfs: seg_lfs,
            ..Segment::default()
        });
    }

    let mut age_info_map: BTreeMap<i32, AGEInfo> = BTreeMap::new();
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= bdry_props.len() as i32 {
            continue;
        }
        let format = bdry_props[bdry_idx as usize].format;
        if format != fmt_periodic_age && format != fmt_antiperiod_age {
            continue;
        }
        let info = age_info_map.entry(bdry_idx).or_default();
        info.bdry_idx = bdry_idx;
        info.arc_indices.push(i);
        info.total_arc_length += arc.arc_length;
        info.total_arc_elements = info
            .total_arc_elements
            .wrapping_add(cpp_int_cast((arc.arc_length / arc.max_side_length).ceil()));

        let ax = pts[arc.n0 as usize].x;
        let ay = pts[arc.n0 as usize].y;
        let bx = pts[arc.n1 as usize].x;
        let by = pts[arc.n1 as usize].y;
        let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        if d > 1e-30 {
            let tta = arc.arc_length * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
            info.cx = ax + (d / 2.0) * tx + h * (-ty);
            info.cy = ay + (d / 2.0) * ty + h * tx;
            if info.ro == 0.0 {
                info.ri = radius;
                info.ro = radius;
            }
            if radius > info.ro {
                info.ro = radius;
            }
            if radius < info.ri {
                info.ri = radius;
            }
        }
    }

    let mut age_arc_indices = BTreeSet::new();
    for info in age_info_map.values() {
        for &ai in &info.arc_indices {
            age_arc_indices.insert(ai);
        }
    }

    for info in age_info_map.values_mut() {
        if info.total_arc_length <= 0.0 || info.arc_indices.len() < 2 {
            continue;
        }
        let mut my_max_side_length = info.total_arc_length / info.total_arc_elements as f64;
        info.total_arc_length /= 2.0;
        let alt_max_side_length =
            (360.0 / std::f64::consts::PI) * (info.ro - info.ri) / (info.ro + info.ri);
        if alt_max_side_length < my_max_side_length {
            my_max_side_length = alt_max_side_length;
        }
        my_max_side_length = percent1e_round_trip(my_max_side_length);
        for &ai in &info.arc_indices {
            arcs[ai].max_side_length = my_max_side_length;
        }
    }

    let mut arc_chord_override = vec![0_i32; arcs.len()];
    let mut per_arcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= bdry_props.len() as i32 {
            continue;
        }
        let format = bdry_props[bdry_idx as usize].format;
        if format == fmt_periodic || format == fmt_antiperiodic {
            per_arcs.entry(bdry_idx).or_default().push(i);
        }
    }
    for indices in per_arcs.values() {
        if indices.len() != 2 {
            continue;
        }
        let first = &arcs[indices[0]];
        let mut k = cpp_int_cast((first.arc_length / first.max_side_length).ceil());
        if k < 1 {
            k = 1;
        }
        arc_chord_override[indices[1]] = k;
    }

    let mut fem_arc_range = vec![(0_i32, 0_i32); arcs.len()];
    for ai in 0..arcs.len() {
        let arc = &arcs[ai];
        let first_seg = segs.len() as i32;
        let is_age = age_arc_indices.contains(&ai);
        let ax = pts[arc.n0 as usize].x;
        let ay = pts[arc.n0 as usize].y;
        let bx = pts[arc.n1 as usize].x;
        let by = pts[arc.n1 as usize].y;
        let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        if d < 1e-30 {
            segs.push(Segment {
                v0: arc.n0,
                v1: arc.n1,
                marker: arc.marker,
                lfs: -1.0,
                pbc_type: -1,
                no_split: is_age,
                pbc_side: -1,
                pbc_partner: -1,
            });
            fem_arc_range[ai] = (first_seg, 1);
            continue;
        }

        let tta = arc.arc_length * std::f64::consts::PI / 180.0;
        let radius = d / (2.0 * (tta / 2.0).sin());
        let tx = (bx - ax) / d;
        let ty = (by - ay) / d;
        let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
        let cx = ax + (d / 2.0) * tx + h * (-ty);
        let cy = ay + (d / 2.0) * ty + h * tx;

        let mut k = cpp_int_cast((arc.arc_length / arc.max_side_length).ceil());
        if arc_chord_override[ai] > 0 {
            k = arc_chord_override[ai];
        }
        if k < 1 {
            k = 1;
        }
        if k == 1 {
            segs.push(Segment {
                v0: arc.n0,
                v1: arc.n1,
                marker: arc.marker,
                lfs: -1.0,
                pbc_type: -1,
                no_split: is_age,
                pbc_side: -1,
                pbc_partner: -1,
            });
        } else {
            let dtheta = arc.arc_length * std::f64::consts::PI / (180.0 * k as f64);
            let cos_d = dtheta.cos();
            let sin_d = dtheta.sin();
            let mut px = ax;
            let mut py = ay;
            let mut prev_idx = arc.n0;
            for j in 0..k {
                let dx = px - cx;
                let dy = py - cy;
                px = cx + dx * cos_d - dy * sin_d;
                py = cy + dx * sin_d + dy * cos_d;
                if j < k - 1 {
                    let new_idx = pts.len() as i32;
                    pts.push(Point {
                        x: px,
                        y: py,
                        id: new_idx,
                        marker: Marker::ZERO,
                        attribs: Vec::new(),
                        lfs: -1.0,
                    });
                    segs.push(Segment {
                        v0: prev_idx,
                        v1: new_idx,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: is_age,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                    prev_idx = new_idx;
                } else {
                    segs.push(Segment {
                        v0: prev_idx,
                        v1: arc.n1,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: is_age,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                }
            }
        }
        if is_age {
            pts[arc.n0 as usize].lfs = -1.0;
            pts[arc.n1 as usize].lfs = -1.0;
        }
        fem_arc_range[ai] = (first_seg, segs.len() as i32 - first_seg);
    }

    for (bdry_idx, info) in &age_info_map {
        if info.total_arc_length <= 0.0 || info.arc_indices.len() < 2 {
            continue;
        }
        let mid_r = (info.ri + info.ro) / 2.0;
        let mut age = AGEDef {
            name: bdry_props[*bdry_idx as usize].name.clone(),
            format: if bdry_props[*bdry_idx as usize].format == fmt_periodic_age {
                0
            } else {
                1
            },
            inner_angle: bdry_props[*bdry_idx as usize].inner_angle,
            outer_angle: bdry_props[*bdry_idx as usize].outer_angle,
            ri: info.ri,
            ro: info.ro,
            total_arc_length: info.total_arc_length,
            cx: info.cx,
            cy: info.cy,
            n: 0,
            inner_nodes: Vec::new(),
            outer_nodes: Vec::new(),
        };

        for &ai in &info.arc_indices {
            let (first_seg, n_chords) = fem_arc_range[ai];
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let is_outer = radius > mid_r;
            let ring = ring_mut(&mut age, is_outer);
            ring.push(segs[first_seg as usize].v0);
            for j in 0..n_chords {
                if j < n_chords - 1 {
                    ring.push(segs[(first_seg + j) as usize].v1);
                }
            }
        }

        age.inner_nodes.clear();
        age.outer_nodes.clear();
        for &ai in &info.arc_indices {
            let (first_seg, n_chords) = fem_arc_range[ai];
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let is_outer = radius > mid_r;
            let ring = ring_mut(&mut age, is_outer);
            ring.push(segs[first_seg as usize].v0);
            for j in 0..n_chords - 1 {
                ring.push(segs[(first_seg + j) as usize].v1);
            }
        }

        dedup(&mut age.inner_nodes);
        dedup(&mut age.outer_nodes);
        angle_sort(&mut age.inner_nodes, pts, info.cx, info.cy);
        angle_sort(&mut age.outer_nodes, pts, info.cx, info.cy);
        age.n = age.inner_nodes.len() as i32;

        let mut why: Option<&str> = None;
        let mut detail = String::new();
        let tol = 1e-6 * cpp_max(info.ro, 1e-300);
        let mut inner_span = 0.0;
        let mut outer_span = 0.0;
        for &ai in &info.arc_indices {
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let bx = pts[arcs[ai].n1 as usize].x;
            let by = pts[arcs[ai].n1 as usize].y;
            let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
            if d < 1e-30 {
                continue;
            }
            let tta = arcs[ai].arc_length * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cpp_max(0.0, radius * radius - d * d / 4.0).sqrt();
            let acx = ax + (d / 2.0) * tx + h * (-ty);
            let acy = ay + (d / 2.0) * ty + h * tx;
            if (acx - info.cx).hypot(acy - info.cy) > tol {
                why = Some("is assigned to arcs that are not concentric");
                detail = format!(
                    " (centres ({}, {}) and ({}, {}))",
                    defaultfloat6(acx),
                    defaultfloat6(acy),
                    defaultfloat6(info.cx),
                    defaultfloat6(info.cy)
                );
                break;
            }
            if (radius - info.ri).abs() > tol && (radius - info.ro).abs() > tol {
                why = Some("is assigned to arcs at more than two radii");
                detail = format!(
                    " ({}, {}, {})",
                    defaultfloat6(info.ri),
                    defaultfloat6(radius),
                    defaultfloat6(info.ro)
                );
                break;
            }
            if radius > mid_r {
                outer_span += arcs[ai].arc_length;
            } else {
                inner_span += arcs[ai].arc_length;
            }
        }
        if why.is_none() && (inner_span - outer_span).abs() > 1e-6 * cpp_max(inner_span, outer_span)
        {
            why = Some("has inner and outer arcs covering different angles");
            detail = format!(
                " ({} vs {} degrees)",
                defaultfloat6(inner_span),
                defaultfloat6(outer_span)
            );
        }
        let mut ring = String::new();
        if why.is_none() {
            ring = age_ring_problem(&age);
            if !ring.is_empty() {
                why = Some("cannot form a sliding band:");
            }
        }
        if let Some(reason) = why {
            return Err(TangleError::Parse(format!(
                "Error: air-gap boundary '{}' {}{}{}.\n{detail}",
                age.name,
                reason,
                if ring.is_empty() { "" } else { " " },
                ring
            )));
        }
        age_defs.push(age);
    }

    let mut pbc_fem_segs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let mut pbc_fem_arcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, segment) in fem_segs.iter().enumerate() {
        let bmark = segment.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= bdry_props.len() as i32 {
            continue;
        }
        let format = bdry_props[bdry_idx as usize].format;
        if format == fmt_periodic || format == fmt_antiperiodic {
            pbc_fem_segs.entry(bdry_idx).or_default().push(i);
        }
    }
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark.as_raw() >= 0 {
            continue;
        }
        let bdry_idx = bmark.boundary_index();
        if bdry_idx < 0 || bdry_idx >= bdry_props.len() as i32 {
            continue;
        }
        let format = bdry_props[bdry_idx as usize].format;
        if format == fmt_periodic || format == fmt_antiperiodic {
            pbc_fem_arcs.entry(bdry_idx).or_default().push(i);
        }
    }

    for (bdry_idx, indices) in &pbc_fem_segs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} segments; it must be on exactly two, one per side.",
                bdry_props[*bdry_idx as usize].name,
                indices.len()
            )));
        }
        let type_ = if bdry_props[*bdry_idx as usize].format == fmt_periodic {
            0
        } else {
            1
        };
        let (s0, n0) = fem_seg_range[indices[0]];
        let (s1, n1) = fem_seg_range[indices[1]];
        if n0 != 1 || n1 != 1 {
            continue;
        }
        segs[s0 as usize].pbc_type = type_;
        segs[s0 as usize].pbc_side = 0;
        segs[s1 as usize].pbc_type = type_;
        segs[s1 as usize].pbc_side = 1;
    }

    for (bdry_idx, indices) in &pbc_fem_arcs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} arcs; it must be on exactly two, one per side.",
                bdry_props[*bdry_idx as usize].name,
                indices.len()
            )));
        }
        let type_ = if bdry_props[*bdry_idx as usize].format == fmt_periodic {
            0
        } else {
            1
        };
        let (s0, n0) = fem_arc_range[indices[0]];
        let (s1, n1) = fem_arc_range[indices[1]];
        if n0 != n1 {
            return Err(TangleError::Parse(format!(
                "Error: the two arcs of periodic boundary '{}' are divided into different numbers of segments ({n0} vs {n1}), so they cannot be paired.",
                bdry_props[*bdry_idx as usize].name
            )));
        }
        for j in 0..n0 {
            segs[(s0 + j) as usize].pbc_type = type_;
            segs[(s0 + j) as usize].pbc_side = 0;
            segs[(s1 + j) as usize].pbc_type = type_;
            segs[(s1 + j) as usize].pbc_side = 1;
        }
    }

    if !pts.is_empty() {
        let mut min_x = pts[0].x;
        let mut max_x = min_x;
        let mut min_y = pts[0].y;
        let mut max_y = min_y;
        for point in pts.iter() {
            min_x = cpp_min(min_x, point.x);
            max_x = cpp_max(max_x, point.x);
            min_y = cpp_min(min_y, point.y);
            max_y = cpp_max(max_y, point.y);
        }
        let diag_len =
            ((max_x - min_x) * (max_x - min_x) + (max_y - min_y) * (max_y - min_y)).sqrt();
        let default_area = if do_smart_mesh != 0 {
            (diag_len / BBOXFRACTION).powf(2.0)
        } else {
            diag_len * diag_len
        };
        for region in regions.iter_mut() {
            if region.max_area <= 0.0 || region.max_area > default_area {
                region.max_area = default_area;
            }
        }
    }

    opts.pslg = true;
    opts.clean_pslg = true;
    opts.reorder = true;
    opts.quality = true;
    opts.min_angle = cpp_min(min_angle, MINANGLE_MAX_VAL);
    opts.edges = true;
    opts.regions = true;
    opts.area_limit = true;
    opts.zero_indexed = true;
    opts.first_index = 0;
    opts.suppress_iter = true;
    opts.jettison = true;
    opts.no_poly_out = true;
    opts.no_lfs_output = true;

    let _ = (ext_ro, ext_ri, ext_region_indices, n_bdry_props);
    Ok(())
}
