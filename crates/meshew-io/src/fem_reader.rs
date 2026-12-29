// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! FEMM `.fem`/`.fee`/`.feh`/`.fec` reader transliterated from `tangle.cpp`.

#![allow(non_snake_case)]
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

use crate::file_io::{OpenMode, openWithRetry};
use crate::mesh::{
    AGEDef, Hole, MINANGLE_MAX_VAL, Options, Point, Region, Segment, TangleError, cppIntCast,
    cppMax, cppMin,
};
use crate::number_format::appendDefaultfloat;
use crate::strtod_impl::strtod;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

pub fn iPrefix(s: &str, prefix: &str) -> bool {
    if s.len() < prefix.len() {
        return false;
    }
    s.bytes()
        .zip(prefix.bytes())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

pub fn stripKey(line: &str) -> String {
    match line.find('=') {
        Some(equal) => line[equal + 1..].to_string(),
        None => String::new(),
    }
}

pub fn parseNums(line: &str, out: &mut [f64], maxN: i32) -> i32 {
    let bytes = line.as_bytes();
    let mut cursor = 0_usize;
    let mut n = 0_i32;
    let limit = (maxN.max(0) as usize).min(out.len());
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

fn streamCursor(line: &str) -> usize {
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
fn parseInt(line: &str) -> Option<i32> {
    let bytes = line.as_bytes();
    let start = streamCursor(line);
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
fn parseDouble(line: &str) -> Option<f64> {
    let bytes = line.as_bytes();
    let start = streamCursor(line);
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

fn cppLround(value: f64) -> i64 {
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
    appendDefaultfloat(&mut out, value, 6);
    out
}

pub fn ageRingProblem(age: &AGEDef) -> String {
    let ni = age.innerNodes.len();
    let no = age.outerNodes.len();
    if ni < 1 || ni != no || age.n != ni as i32 {
        return format!("its inner and outer arcs carry different numbers of nodes ({ni} vs {no})");
    }
    if !(age.totalArcLength > 0.0) {
        return "it spans no angle".to_string();
    }
    let n = age.n;
    let dtta = age.totalArcLength / n as f64;
    let n0 = cppLround(360.0 / dtta);
    let n1 = cppLround(360.0 / age.totalArcLength);
    if n1 < 1 || n1.wrapping_mul(i64::from(n)) != n0 {
        return format!(
            "it spans {} degrees, which does not tile a full circle (360 / span must be a whole number of copies)",
            defaultfloat6(age.totalArcLength)
        );
    }
    String::new()
}

fn percent1eRoundTrip(value: f64) -> f64 {
    let text = format!("{value:.1e}");
    strtod(text.as_bytes()).map_or(value, |(parsed, _)| parsed)
}

fn setLfs(point: &mut Point, value: f64) {
    point.lfs = if point.lfs > 0.0 {
        cppMin(point.lfs, value)
    } else {
        value
    };
}

fn ringMut(age: &mut AGEDef, outer: bool) -> &mut Vec<i32> {
    if outer {
        &mut age.outerNodes
    } else {
        &mut age.innerNodes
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

fn angleSort(nodes: &mut [i32], pts: &[Point], cx: f64, cy: f64) {
    nodes.sort_by(|a, b| {
        let angA = (pts[*a as usize].y - cy).atan2(pts[*a as usize].x - cx);
        let angB = (pts[*b as usize].y - cy).atan2(pts[*b as usize].x - cx);
        angA.partial_cmp(&angB).unwrap_or(Ordering::Equal)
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
    innerAngle: f64,
    outerAngle: f64,
}

#[derive(Default)]
struct FemArc {
    n0: i32,
    n1: i32,
    arcLength: f64,
    maxSideLength: f64,
    marker: i32,
}

#[derive(Default)]
struct FemSeg {
    n0: i32,
    n1: i32,
    maxSideLength: f64,
    marker: i32,
}

#[derive(Default)]
struct AGEInfo {
    bdryIdx: i32,
    totalArcLength: f64,
    totalArcElements: i32,
    ri: f64,
    ro: f64,
    cx: f64,
    cy: f64,
    arcIndices: Vec<usize>,
}

fn packedMarker(bmark: i32, conductor: i32) -> i32 {
    if bmark > 0 || conductor > 0 {
        conductor.wrapping_shl(16) | if bmark > 0 { bmark.wrapping_add(1) } else { 0 }
    } else {
        0
    }
}

fn boundaryIndex(marker: i32) -> i32 {
    marker.wrapping_neg().wrapping_sub(2)
}

#[allow(unused_variables, unused_assignments)]
pub fn readFemFile(
    filename: &str,
    pts: &mut Vec<Point>,
    segs: &mut Vec<Segment>,
    holes: &mut Vec<Hole>,
    regions: &mut Vec<Region>,
    opts: &mut Options,
    ageDefs: &mut Vec<AGEDef>,
) -> Result<(), TangleError> {
    let Some(mut file) = openWithRetry(filename, OpenMode::Input, true) else {
        return Err(TangleError::Parse(format!("Cannot open {filename}")));
    };
    let mut data = Vec::new();
    if file.read_to_end(&mut data).is_err() {
        return Err(TangleError::Parse(String::new()));
    }
    let mut lines = LineCursor { data, pos: 0 };

    let mut hasConductors = false;
    let mut isMagnetics = true;
    let mut isHeat = false;
    if let Some(dot) = filename.rfind('.') {
        let ext = &filename[dot..];
        if ext == ".fee" || ext == ".feh" || ext == ".fec" {
            hasConductors = true;
            isMagnetics = false;
        }
        if ext == ".feh" {
            isHeat = true;
        }
    }
    let FMT_PERIODIC = if isMagnetics {
        4
    } else if isHeat {
        4
    } else {
        3
    };
    let FMT_ANTIPERIODIC = if isMagnetics {
        5
    } else if isHeat {
        5
    } else {
        4
    };
    let FMT_PERIODIC_AGE = if isMagnetics { 6 } else { -1 };
    let FMT_ANTIPERIOD_AGE = if isMagnetics { 7 } else { -1 };

    const LINEFRACTION: f64 = 100.0;
    const BBOXFRACTION: f64 = 100.0;

    let mut minAngle = 20.0;
    let mut doSmartMesh = 0;
    let mut nBdryProps = 0;
    let mut extRo = 0.0;
    let mut extRi = 0.0;
    let mut extRegionIndices = Vec::new();
    let mut bdryProps: Vec<BdryProp> = Vec::new();
    let mut arcs: Vec<FemArc> = Vec::new();
    let mut femSegs: Vec<FemSeg> = Vec::new();

    while let Some(mut line) = lines.getline() {
        let trimmed = line.trim_start_matches(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n'));
        if trimmed.is_empty() {
            continue;
        }

        if iPrefix(trimmed, "[format]")
            || iPrefix(trimmed, "[frequency]")
            || iPrefix(trimmed, "[precision]")
            || iPrefix(trimmed, "[depth]")
            || iPrefix(trimmed, "[lengthunits]")
            || iPrefix(trimmed, "[problemtype]")
            || iPrefix(trimmed, "[coordinates]")
            || iPrefix(trimmed, "[acsolver]")
            || iPrefix(trimmed, "[prevtype]")
            || iPrefix(trimmed, "[prevsoln]")
            || iPrefix(trimmed, "[comment]")
            || iPrefix(trimmed, "[extzo]")
        {
            continue;
        }
        if iPrefix(trimmed, "[extro]") {
            if let Some(value) = parseDouble(&stripKey(trimmed)) {
                extRo = value;
            }
            continue;
        }
        if iPrefix(trimmed, "[extri]") {
            if let Some(value) = parseDouble(&stripKey(trimmed)) {
                extRi = value;
            }
            continue;
        }
        if iPrefix(trimmed, "[minangle]") {
            if let Some(value) = parseDouble(&stripKey(trimmed)) {
                minAngle = value;
            }
            continue;
        }
        if iPrefix(trimmed, "[dosmartmesh]") {
            if let Some(value) = parseInt(&stripKey(trimmed)) {
                doSmartMesh = value;
            }
            continue;
        }

        if iPrefix(trimmed, "[bdryprops]") {
            nBdryProps = parseInt(&stripKey(trimmed)).unwrap_or(nBdryProps);
            bdryProps.resize_with(nBdryProps as usize, BdryProp::default);
            let mut seen = 0;
            while seen < nBdryProps {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                if line.contains("<BdryName>") || line.contains("<bdryname>") {
                    if let Some(equal) = line.find('=') {
                        let value = line[equal + 1..]
                            .trim_matches(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n' | '"'));
                        if !value.is_empty() {
                            bdryProps[seen as usize].name = value.to_string();
                        }
                    }
                }
                if line.contains("<BdryType>") || line.contains("<bdrytype>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parseInt(&line[equal + 1..]) {
                            bdryProps[seen as usize].format = value;
                        }
                    }
                }
                if line.contains("<innerangle>") || line.contains("<InnerAngle>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parseDouble(&line[equal + 1..]) {
                            bdryProps[seen as usize].innerAngle = value;
                        }
                    }
                }
                if line.contains("<outerangle>") || line.contains("<OuterAngle>") {
                    if let Some(equal) = line.find('=') {
                        if let Some(value) = parseDouble(&line[equal + 1..]) {
                            bdryProps[seen as usize].outerAngle = value;
                        }
                    }
                }
                if line.contains("<EndBdry>") || line.contains("<endbdry>") {
                    seen += 1;
                }
            }
            continue;
        }

        if iPrefix(trimmed, "[pointprops]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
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
        if iPrefix(trimmed, "[blockprops]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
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
        if iPrefix(trimmed, "[circuitprops]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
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
        if iPrefix(trimmed, "[conductorprops]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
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

        if iPrefix(trimmed, "[numpoints]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
            pts.resize(n as usize, Point::default());
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 6];
                let got = parseNums(&line, &mut values, 6);
                let mut bmark = 0;
                let mut group = 0;
                let mut conductor = 0;
                let mut ptLfs = -1.0;
                if got > 0 {
                    pts[i].x = values[0];
                }
                if got > 1 {
                    pts[i].y = values[1];
                }
                if got > 2 {
                    bmark = cppIntCast(values[2]);
                }
                if got > 3 {
                    group = cppIntCast(values[3]);
                }
                if hasConductors {
                    if got > 4 {
                        conductor = cppIntCast(values[4]);
                    }
                    if got > 5 {
                        ptLfs = values[5];
                    }
                } else if got > 4 {
                    ptLfs = values[4];
                }
                pts[i].id = i as i32;
                pts[i].marker = packedMarker(bmark, conductor);
                if ptLfs > 0.0 {
                    pts[i].lfs = ptLfs;
                }
            }
            continue;
        }

        if iPrefix(trimmed, "[numsegments]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
            femSegs.resize_with(n as usize, FemSeg::default);
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 7];
                let got = parseNums(&line, &mut values, 7);
                let mut bmark = 0;
                let mut hidden = 0;
                let mut group = 0;
                let mut conductor = 0;
                femSegs[i].n0 = 0;
                femSegs[i].n1 = 0;
                femSegs[i].maxSideLength = 0.0;
                if got > 0 {
                    femSegs[i].n0 = cppIntCast(values[0]);
                }
                if got > 1 {
                    femSegs[i].n1 = cppIntCast(values[1]);
                }
                if got > 2 {
                    femSegs[i].maxSideLength = values[2];
                }
                if got > 3 {
                    bmark = cppIntCast(values[3]);
                }
                if got > 4 {
                    hidden = cppIntCast(values[4]);
                }
                if got > 5 {
                    group = cppIntCast(values[5]);
                }
                if hasConductors && got > 6 {
                    conductor = cppIntCast(values[6]);
                }
                femSegs[i].marker = packedMarker(bmark, conductor).wrapping_neg();
            }
            continue;
        }

        if iPrefix(trimmed, "[numarcsegments]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
            arcs.resize_with(n as usize, FemArc::default);
            for i in 0..n as usize {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 9];
                let got = parseNums(&line, &mut values, 9);
                let mut bmark = 0;
                let mut hidden = 0;
                let mut group = 0;
                let mut conductor = 0;
                arcs[i].n0 = 0;
                arcs[i].n1 = 0;
                arcs[i].arcLength = 0.0;
                arcs[i].maxSideLength = 0.0;
                if got > 0 {
                    arcs[i].n0 = cppIntCast(values[0]);
                }
                if got > 1 {
                    arcs[i].n1 = cppIntCast(values[1]);
                }
                if got > 2 {
                    arcs[i].arcLength = values[2];
                }
                if got > 3 {
                    arcs[i].maxSideLength = values[3];
                }
                if got > 4 {
                    bmark = cppIntCast(values[4]);
                }
                if got > 5 {
                    hidden = cppIntCast(values[5]);
                }
                if got > 6 {
                    group = cppIntCast(values[6]);
                }
                if hasConductors && got > 7 {
                    conductor = cppIntCast(values[7]);
                }
                arcs[i].marker = packedMarker(bmark, conductor).wrapping_neg();
            }
            continue;
        }

        if iPrefix(trimmed, "[numholes]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
            for _ in 0..n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 2];
                let got = parseNums(&line, &mut values, 2);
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

        if iPrefix(trimmed, "[numblocklabels]") {
            let n = parseInt(&stripKey(trimmed)).unwrap_or(0);
            let mut k = 0;
            for _ in 0..n {
                let Some(next) = lines.getline() else {
                    break;
                };
                line = next;
                let mut values = [0.0; 9];
                let got = parseNums(&line, &mut values, 9);
                let mut x = 0.0;
                let mut y = 0.0;
                let mut diam = -1.0;
                let mut magDir = 0.0;
                let mut blockType = 0;
                let mut circIdx = 0;
                let mut group = 0;
                let mut turns = 1;
                let mut isExt = 0;
                if got > 0 {
                    x = values[0];
                }
                if got > 1 {
                    y = values[1];
                }
                if got > 2 {
                    blockType = cppIntCast(values[2]);
                }
                if got > 3 {
                    diam = values[3];
                }
                if got > 4 {
                    circIdx = cppIntCast(values[4]);
                }
                if got > 5 {
                    magDir = values[5];
                }
                if got > 6 {
                    group = cppIntCast(values[6]);
                }
                if got > 7 {
                    turns = cppIntCast(values[7]);
                }
                if got > 8 {
                    isExt = cppIntCast(values[8]);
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
                if isExt != 0 {
                    extRegionIndices.push(regions.len() as i32 - 1);
                }
                k += 1;
            }
            continue;
        }
    }

    for (i, segment) in femSegs.iter().enumerate() {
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

    if doSmartMesh != 0 && !femSegs.is_empty() {
        let mut totalLen = 0.0;
        for segment in &femSegs {
            let dx = pts[segment.n0 as usize].x - pts[segment.n1 as usize].x;
            let dy = pts[segment.n0 as usize].y - pts[segment.n1 as usize].y;
            totalLen += (dx * dx + dy * dy).sqrt();
        }
        let dL = (totalLen / femSegs.len() as f64) / LINEFRACTION;
        for segment in &femSegs {
            setLfs(&mut pts[segment.n0 as usize], dL);
            setLfs(&mut pts[segment.n1 as usize], dL);
        }
    }

    for segment in &femSegs {
        if segment.maxSideLength > 0.0 {
            setLfs(&mut pts[segment.n0 as usize], segment.maxSideLength);
            setLfs(&mut pts[segment.n1 as usize], segment.maxSideLength);
        }
    }

    let mut femSegRange = vec![(0_i32, 0_i32); femSegs.len()];
    for (i, segment) in femSegs.iter().enumerate() {
        let segLfs = if segment.maxSideLength > 0.0 {
            segment.maxSideLength
        } else {
            -1.0
        };
        femSegRange[i] = (segs.len() as i32, 1);
        segs.push(Segment {
            v0: segment.n0,
            v1: segment.n1,
            marker: segment.marker,
            lfs: segLfs,
            ..Segment::default()
        });
    }

    let mut ageInfoMap: BTreeMap<i32, AGEInfo> = BTreeMap::new();
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark >= 0 {
            continue;
        }
        let bdryIdx = boundaryIndex(bmark);
        if bdryIdx < 0 || bdryIdx >= bdryProps.len() as i32 {
            continue;
        }
        let format = bdryProps[bdryIdx as usize].format;
        if format != FMT_PERIODIC_AGE && format != FMT_ANTIPERIOD_AGE {
            continue;
        }
        let info = ageInfoMap.entry(bdryIdx).or_default();
        info.bdryIdx = bdryIdx;
        info.arcIndices.push(i);
        info.totalArcLength += arc.arcLength;
        info.totalArcElements = info
            .totalArcElements
            .wrapping_add(cppIntCast((arc.arcLength / arc.maxSideLength).ceil()));

        let ax = pts[arc.n0 as usize].x;
        let ay = pts[arc.n0 as usize].y;
        let bx = pts[arc.n1 as usize].x;
        let by = pts[arc.n1 as usize].y;
        let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        if d > 1e-30 {
            let tta = arc.arcLength * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cppMax(0.0, radius * radius - d * d / 4.0).sqrt();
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

    let mut ageArcIndices = BTreeSet::new();
    for info in ageInfoMap.values() {
        for &ai in &info.arcIndices {
            ageArcIndices.insert(ai);
        }
    }

    for info in ageInfoMap.values_mut() {
        if info.totalArcLength <= 0.0 || info.arcIndices.len() < 2 {
            continue;
        }
        let mut myMaxSideLength = info.totalArcLength / info.totalArcElements as f64;
        info.totalArcLength /= 2.0;
        let altMaxSideLength =
            (360.0 / std::f64::consts::PI) * (info.ro - info.ri) / (info.ro + info.ri);
        if altMaxSideLength < myMaxSideLength {
            myMaxSideLength = altMaxSideLength;
        }
        myMaxSideLength = percent1eRoundTrip(myMaxSideLength);
        for &ai in &info.arcIndices {
            arcs[ai].maxSideLength = myMaxSideLength;
        }
    }

    let mut arcChordOverride = vec![0_i32; arcs.len()];
    let mut perArcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark >= 0 {
            continue;
        }
        let bdryIdx = boundaryIndex(bmark);
        if bdryIdx < 0 || bdryIdx >= bdryProps.len() as i32 {
            continue;
        }
        let format = bdryProps[bdryIdx as usize].format;
        if format == FMT_PERIODIC || format == FMT_ANTIPERIODIC {
            perArcs.entry(bdryIdx).or_default().push(i);
        }
    }
    for indices in perArcs.values() {
        if indices.len() != 2 {
            continue;
        }
        let first = &arcs[indices[0]];
        let mut k = cppIntCast((first.arcLength / first.maxSideLength).ceil());
        if k < 1 {
            k = 1;
        }
        arcChordOverride[indices[1]] = k;
    }

    let mut femArcRange = vec![(0_i32, 0_i32); arcs.len()];
    for ai in 0..arcs.len() {
        let arc = &arcs[ai];
        let firstSeg = segs.len() as i32;
        let isAGE = ageArcIndices.contains(&ai);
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
                no_split: isAGE,
                pbc_side: -1,
                pbc_partner: -1,
            });
            femArcRange[ai] = (firstSeg, 1);
            continue;
        }

        let tta = arc.arcLength * std::f64::consts::PI / 180.0;
        let radius = d / (2.0 * (tta / 2.0).sin());
        let tx = (bx - ax) / d;
        let ty = (by - ay) / d;
        let h = cppMax(0.0, radius * radius - d * d / 4.0).sqrt();
        let cx = ax + (d / 2.0) * tx + h * (-ty);
        let cy = ay + (d / 2.0) * ty + h * tx;

        let mut k = cppIntCast((arc.arcLength / arc.maxSideLength).ceil());
        if arcChordOverride[ai] > 0 {
            k = arcChordOverride[ai];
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
                no_split: isAGE,
                pbc_side: -1,
                pbc_partner: -1,
            });
        } else {
            let dtheta = arc.arcLength * std::f64::consts::PI / (180.0 * k as f64);
            let cosD = dtheta.cos();
            let sinD = dtheta.sin();
            let mut px = ax;
            let mut py = ay;
            let mut prevIdx = arc.n0;
            for j in 0..k {
                let dx = px - cx;
                let dy = py - cy;
                px = cx + dx * cosD - dy * sinD;
                py = cy + dx * sinD + dy * cosD;
                if j < k - 1 {
                    let newIdx = pts.len() as i32;
                    pts.push(Point {
                        x: px,
                        y: py,
                        id: newIdx,
                        marker: 0,
                        attribs: Vec::new(),
                        lfs: -1.0,
                    });
                    segs.push(Segment {
                        v0: prevIdx,
                        v1: newIdx,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: isAGE,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                    prevIdx = newIdx;
                } else {
                    segs.push(Segment {
                        v0: prevIdx,
                        v1: arc.n1,
                        marker: arc.marker,
                        lfs: -1.0,
                        pbc_type: -1,
                        no_split: isAGE,
                        pbc_side: -1,
                        pbc_partner: -1,
                    });
                }
            }
        }
        if isAGE {
            pts[arc.n0 as usize].lfs = -1.0;
            pts[arc.n1 as usize].lfs = -1.0;
        }
        femArcRange[ai] = (firstSeg, segs.len() as i32 - firstSeg);
    }

    for (bdryIdx, info) in &ageInfoMap {
        if info.totalArcLength <= 0.0 || info.arcIndices.len() < 2 {
            continue;
        }
        let midR = (info.ri + info.ro) / 2.0;
        let mut age = AGEDef {
            name: bdryProps[*bdryIdx as usize].name.clone(),
            format: if bdryProps[*bdryIdx as usize].format == FMT_PERIODIC_AGE {
                0
            } else {
                1
            },
            innerAngle: bdryProps[*bdryIdx as usize].innerAngle,
            outerAngle: bdryProps[*bdryIdx as usize].outerAngle,
            ri: info.ri,
            ro: info.ro,
            totalArcLength: info.totalArcLength,
            cx: info.cx,
            cy: info.cy,
            n: 0,
            innerNodes: Vec::new(),
            outerNodes: Vec::new(),
        };

        for &ai in &info.arcIndices {
            let (firstSeg, nChords) = femArcRange[ai];
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let isOuter = radius > midR;
            let ring = ringMut(&mut age, isOuter);
            ring.push(segs[firstSeg as usize].v0);
            for j in 0..nChords {
                if j < nChords - 1 {
                    ring.push(segs[(firstSeg + j) as usize].v1);
                }
            }
        }

        age.innerNodes.clear();
        age.outerNodes.clear();
        for &ai in &info.arcIndices {
            let (firstSeg, nChords) = femArcRange[ai];
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let radius = ((ax - info.cx) * (ax - info.cx) + (ay - info.cy) * (ay - info.cy)).sqrt();
            let isOuter = radius > midR;
            let ring = ringMut(&mut age, isOuter);
            ring.push(segs[firstSeg as usize].v0);
            for j in 0..nChords - 1 {
                ring.push(segs[(firstSeg + j) as usize].v1);
            }
        }

        dedup(&mut age.innerNodes);
        dedup(&mut age.outerNodes);
        angleSort(&mut age.innerNodes, pts, info.cx, info.cy);
        angleSort(&mut age.outerNodes, pts, info.cx, info.cy);
        age.n = age.innerNodes.len() as i32;

        let mut why: Option<&str> = None;
        let mut detail = String::new();
        let tol = 1e-6 * cppMax(info.ro, 1e-300);
        let mut innerSpan = 0.0;
        let mut outerSpan = 0.0;
        for &ai in &info.arcIndices {
            let ax = pts[arcs[ai].n0 as usize].x;
            let ay = pts[arcs[ai].n0 as usize].y;
            let bx = pts[arcs[ai].n1 as usize].x;
            let by = pts[arcs[ai].n1 as usize].y;
            let d = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
            if d < 1e-30 {
                continue;
            }
            let tta = arcs[ai].arcLength * std::f64::consts::PI / 180.0;
            let radius = d / (2.0 * (tta / 2.0).sin());
            let tx = (bx - ax) / d;
            let ty = (by - ay) / d;
            let h = cppMax(0.0, radius * radius - d * d / 4.0).sqrt();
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
            if radius > midR {
                outerSpan += arcs[ai].arcLength;
            } else {
                innerSpan += arcs[ai].arcLength;
            }
        }
        if why.is_none() && (innerSpan - outerSpan).abs() > 1e-6 * cppMax(innerSpan, outerSpan) {
            why = Some("has inner and outer arcs covering different angles");
            detail = format!(
                " ({} vs {} degrees)",
                defaultfloat6(innerSpan),
                defaultfloat6(outerSpan)
            );
        }
        let mut ring = String::new();
        if why.is_none() {
            ring = ageRingProblem(&age);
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
        ageDefs.push(age);
    }

    let mut pbcFemSegs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let mut pbcFemArcs: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, segment) in femSegs.iter().enumerate() {
        let bmark = segment.marker;
        if bmark >= 0 {
            continue;
        }
        let bdryIdx = boundaryIndex(bmark);
        if bdryIdx < 0 || bdryIdx >= bdryProps.len() as i32 {
            continue;
        }
        let format = bdryProps[bdryIdx as usize].format;
        if format == FMT_PERIODIC || format == FMT_ANTIPERIODIC {
            pbcFemSegs.entry(bdryIdx).or_default().push(i);
        }
    }
    for (i, arc) in arcs.iter().enumerate() {
        let bmark = arc.marker;
        if bmark >= 0 {
            continue;
        }
        let bdryIdx = boundaryIndex(bmark);
        if bdryIdx < 0 || bdryIdx >= bdryProps.len() as i32 {
            continue;
        }
        let format = bdryProps[bdryIdx as usize].format;
        if format == FMT_PERIODIC || format == FMT_ANTIPERIODIC {
            pbcFemArcs.entry(bdryIdx).or_default().push(i);
        }
    }

    for (bdryIdx, indices) in &pbcFemSegs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} segments; it must be on exactly two, one per side.",
                bdryProps[*bdryIdx as usize].name,
                indices.len()
            )));
        }
        let type_ = if bdryProps[*bdryIdx as usize].format == FMT_PERIODIC {
            0
        } else {
            1
        };
        let (s0, n0) = femSegRange[indices[0]];
        let (s1, n1) = femSegRange[indices[1]];
        if n0 != 1 || n1 != 1 {
            continue;
        }
        segs[s0 as usize].pbc_type = type_;
        segs[s0 as usize].pbc_side = 0;
        segs[s1 as usize].pbc_type = type_;
        segs[s1 as usize].pbc_side = 1;
    }

    for (bdryIdx, indices) in &pbcFemArcs {
        if indices.len() != 2 {
            return Err(TangleError::Parse(format!(
                "Error: periodic boundary '{}' is assigned to {} arcs; it must be on exactly two, one per side.",
                bdryProps[*bdryIdx as usize].name,
                indices.len()
            )));
        }
        let type_ = if bdryProps[*bdryIdx as usize].format == FMT_PERIODIC {
            0
        } else {
            1
        };
        let (s0, n0) = femArcRange[indices[0]];
        let (s1, n1) = femArcRange[indices[1]];
        if n0 != n1 {
            return Err(TangleError::Parse(format!(
                "Error: the two arcs of periodic boundary '{}' are divided into different numbers of segments ({n0} vs {n1}), so they cannot be paired.",
                bdryProps[*bdryIdx as usize].name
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
        let mut minX = pts[0].x;
        let mut maxX = minX;
        let mut minY = pts[0].y;
        let mut maxY = minY;
        for point in pts.iter() {
            minX = cppMin(minX, point.x);
            maxX = cppMax(maxX, point.x);
            minY = cppMin(minY, point.y);
            maxY = cppMax(maxY, point.y);
        }
        let diagLen = ((maxX - minX) * (maxX - minX) + (maxY - minY) * (maxY - minY)).sqrt();
        let defaultArea = if doSmartMesh != 0 {
            (diagLen / BBOXFRACTION).powf(2.0)
        } else {
            diagLen * diagLen
        };
        for region in regions.iter_mut() {
            if region.max_area <= 0.0 || region.max_area > defaultArea {
                region.max_area = defaultArea;
            }
        }
    }

    opts.pslg = true;
    opts.clean_pslg = true;
    opts.reorder = true;
    opts.quality = true;
    opts.min_angle = cppMin(minAngle, MINANGLE_MAX_VAL);
    opts.edges = true;
    opts.regions = true;
    opts.area_limit = true;
    opts.zero_indexed = true;
    opts.first_index = 0;
    opts.suppress_iter = true;
    opts.jettison = true;
    opts.no_poly_out = true;
    opts.no_lfs_output = true;

    let _ = (extRo, extRi, extRegionIndices, nBdryProps);
    Ok(())
}
