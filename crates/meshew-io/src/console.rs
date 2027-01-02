// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Console line events (issue #124, ADR 0031): the semantic lines the
//! meshing core and the interchange readers emit, without formatting or
//! destination. The core emits `LineEvent` values over the
//! `ConsoleSink` trait; the adapters own the sinks (the cli owns
//! stderr, the capi owns its host-visible sink). `render_line` maps
//! an event to the exact byte text the vendor console produced, so the
//! behavior stays byte-identical while no print happens in the core.
//! The quiet gate stays at the emitting site, unchanged.

use crate::mesh::Marker;
use crate::number_format::defaultfloat6;

/// One semantic console line, with raw-value payloads only. Every
/// variant is one logical line the vendor printed; multi-statement
/// vendor blocks (the estimator line) are one variant here.
#[derive(Clone, Debug, PartialEq)]
pub enum LineEvent<'a> {
    /// options.rs: requested minimum angle above the termination limit.
    MinAngleClamped { requested: f64, limit: f64 },
    /// pipeline.rs: triangle count after the initial Delaunay build.
    InitialDelaunay { triangles: usize },
    /// pipeline.rs: final vertex/triangle counts.
    OutputCounts { vertices: usize, triangles: usize },
    /// clean.rs: AGE ring node counts diverged after near-duplicate merging.
    AgeNodeCountMismatch {
        name: &'a str,
        inner: usize,
        outer: usize,
    },
    /// clean.rs: PSLG cleanup statistics.
    PslgCleanup {
        merged: usize,
        split: usize,
        removed: usize,
    },
    /// constraints.rs: collinear-vertex presplit result.
    CollinearSplit { before: usize, after: usize },
    /// constraints.rs: one unenforced segment, with document coordinates.
    UnenforcedSegment {
        v0: i32,
        x0: f64,
        y0: f64,
        v1: i32,
        x1: f64,
        y1: f64,
        len: f64,
    },
    /// constraints.rs: unenforced segment summary.
    UnenforcedCount { missed: i32, total: usize },
    /// constraints.rs: unenforced segments split for the retry.
    UnenforcedSplit { count: usize, full_rebuild: bool },
    /// delaunay.rs: points that could not be inserted.
    PointsNotInserted { count: i32 },
    /// pbc.rs: boundary segments without a declared side.
    PbcUntaggedSegments { marker: Marker, count: i32 },
    /// pbc.rs: boundary missing one side.
    PbcMissingSide { marker: Marker },
    /// pbc.rs: the two sides have different node counts.
    PbcSideNodeMismatch {
        marker: Marker,
        side_a: usize,
        side_b: usize,
    },
    /// pbc.rs: a chain edge has no segment.
    PbcChainEdgeNoSegment,
    /// pbc.rs: paired segments run the same direction.
    PbcSameDirection,
    /// reorder.rs: reverse Cuthill-McKee bandwidth and profile.
    RcmBandwidth { bandwidth: i32, profile: i64 },
    /// refine/lfs.rs: CDT statistics line.
    CdtEstimate {
        tris: i32,
        bad: i32,
        area: f64,
        seeds: i32,
    },
    /// refine/lfs.rs: estimator line; thin_gaps is None when the vendor
    /// printed no thin-gap term.
    EstTriangles {
        total: i32,
        thin_gaps: Option<i64>,
        steiner_limit: i32,
    },
    /// refine/quality.rs: quality refinement summary.
    QualityRefinement {
        inserted: i32,
        splits: i32,
        skipped: i32,
        failed: i32,
    },
    /// refine/quality.rs: quality refinement stopped at its steiner
    /// limit. The one error text that travels as a console event
    /// (issue #128): the vendor prints it at the failure site, so the
    /// capi capture picks it up and the cli prints it there.
    QualityLimitReached { max_steiner: i32, left: i64 },
    /// poly_reader.rs: arc angle outside \[1,180\] clamped.
    ArcAngleClamped { idx: i32, angle: f64 },
    /// file_io.rs: a locked file opened successfully on retry.
    OpenRetrySucceeded { filename: &'a str },
    /// writers.rs: an output file could not be opened.
    CannotOpenOutput { filename: &'a str },
}

/// The destination of console line events. Implementations live in the
/// adapters; the core and the interchange crate only emit.
pub trait ConsoleSink {
    fn emit(&mut self, event: LineEvent<'_>);
}

/// A sink that drops every event. For tests and harnesses that never
/// pinned console text.
pub struct NullSink;

impl ConsoleSink for NullSink {
    fn emit(&mut self, _event: LineEvent<'_>) {}
}

/// The exact vendor console text of one event, without the trailing
/// newline. Float payloads go through defaultfloat6 wherever the vendor
/// used std::cerr's default formatting (issue #74); integer payloads use
/// plain Display, as the vendor did.
pub fn render_line(event: &LineEvent<'_>) -> String {
    match event {
        LineEvent::MinAngleClamped { requested, limit } => {
            let limit = defaultfloat6(*limit);
            format!(
                "Warning: requested minimum angle {} exceeds the {limit} deg termination limit; clamping to {limit}.",
                defaultfloat6(*requested)
            )
        }
        LineEvent::InitialDelaunay { triangles } => {
            format!("Initial Delaunay: {triangles} triangles")
        }
        LineEvent::OutputCounts { vertices, triangles } => {
            format!("Output: {vertices} vertices, {triangles} triangles")
        }
        LineEvent::AgeNodeCountMismatch { name, inner, outer } => {
            format!(
                "Warning: AGE '{name}' inner/outer node counts differ after merging near-duplicate nodes ({inner} vs {outer})"
            )
        }
        LineEvent::PslgCleanup { merged, split, removed } => {
            format!(
                "  PSLG cleanup: merged {merged} nodes, split {split} segments, removed {removed} duplicates"
            )
        }
        LineEvent::CollinearSplit { before, after } => {
            format!("  Split {before} segments into {after} sub-segments (collinear vertices)")
        }
        LineEvent::UnenforcedSegment { v0, x0, y0, v1, x1, y1, len } => {
            format!(
                "  UNENFORCED: v{v0} ({},{})->v{v1} ({},{}) len={}",
                defaultfloat6(*x0),
                defaultfloat6(*y0),
                defaultfloat6(*x1),
                defaultfloat6(*y1),
                defaultfloat6(*len)
            )
        }
        LineEvent::UnenforcedCount { missed, total } => {
            format!("Warning: {missed} of {total} segments could not be enforced.")
        }
        LineEvent::UnenforcedSplit { count, full_rebuild } => {
            let action = if *full_rebuild { "rebuilding..." } else { "re-enforcing..." };
            format!("  Split {count} unenforced segments, {action}")
        }
        LineEvent::PointsNotInserted { count } => {
            let plural = if *count == 1 { "" } else { "s" };
            format!(
                "Warning: {count} point{plural} could not be inserted (duplicate or unlocatable); left unconnected."
            )
        }
        LineEvent::PbcUntaggedSegments { marker, count } => {
            format!(
                "Warning: PBC boundary (marker {marker}) has {count} segment(s) without a declared side; pairing skipped."
            )
        }
        LineEvent::PbcMissingSide { marker } => {
            format!("Warning: PBC boundary (marker {marker}) is missing one side; pairing skipped.")
        }
        LineEvent::PbcSideNodeMismatch { marker, side_a, side_b } => {
            format!(
                "Warning: PBC boundary (marker {marker}) sides have {side_a} vs {side_b} nodes; pairing skipped."
            )
        }
        LineEvent::PbcChainEdgeNoSegment => {
            "Warning: PBC chain edge has no segment; partner not recorded".to_string()
        }
        LineEvent::PbcSameDirection => {
            "Warning: paired PBC segments run the same direction; the two sides will not stay synchronized".to_string()
        }
        LineEvent::RcmBandwidth { bandwidth, profile } => {
            format!("  Reverse Cuthill-McKee: bandwidth={bandwidth} profile={profile}")
        }
        LineEvent::CdtEstimate { tris, bad, area, seeds } => {
            format!(
                "  CDT: {tris} tris ({bad} bad), area={}, seeds: {seeds}",
                defaultfloat6(*area)
            )
        }
        LineEvent::EstTriangles { total, thin_gaps, steiner_limit } => {
            let gaps = match thin_gaps {
                Some(gaps) => format!(" + {gaps} for thin gaps"),
                None => String::new(),
            };
            format!("  Est triangles: {total}{gaps}, Steiner limit: {steiner_limit}")
        }
        LineEvent::QualityRefinement { inserted, splits, skipped, failed } => {
            format!(
                "Quality refinement: {inserted} Steiner points, {splits} segment splits, {skipped} skipped, {failed} failed insertions"
            )
        }
        LineEvent::QualityLimitReached { max_steiner, left } => {
            format!(
                "Error: quality refinement stopped at its limit of {max_steiner} added points with {left} triangle(s) still below the minimum\nangle or above the area limit. The mesh would not meet the quality\nrequested, so no output is written. Check the geometry for very small\nfeatures (points or lines almost touching) that are not intended."
            )
        }
        LineEvent::ArcAngleClamped { idx, angle } => {
            format!(
                "Warning: arc {idx} angle {} deg clamped to [1,180]",
                defaultfloat6(*angle)
            )
        }
        LineEvent::OpenRetrySucceeded { filename } => {
            format!("note: '{filename}' was locked; open succeeded on retry")
        }
        LineEvent::CannotOpenOutput { filename } => {
            format!("Cannot open output file {filename}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_angle_clamped_text_matches_the_vendor_line() {
        let event = LineEvent::MinAngleClamped {
            requested: 61.0,
            limit: 33.8,
        };
        assert_eq!(
            render_line(&event),
            "Warning: requested minimum angle 61 exceeds the 33.8 deg termination limit; clamping to 33.8."
        );
    }

    #[test]
    fn pipeline_lines_match() {
        assert_eq!(
            render_line(&LineEvent::InitialDelaunay { triangles: 12 }),
            "Initial Delaunay: 12 triangles"
        );
        assert_eq!(
            render_line(&LineEvent::OutputCounts {
                vertices: 7,
                triangles: 9
            }),
            "Output: 7 vertices, 9 triangles"
        );
    }

    #[test]
    fn clean_lines_match() {
        assert_eq!(
            render_line(&LineEvent::AgeNodeCountMismatch {
                name: "gap",
                inner: 3,
                outer: 4
            }),
            "Warning: AGE 'gap' inner/outer node counts differ after merging near-duplicate nodes (3 vs 4)"
        );
        assert_eq!(
            render_line(&LineEvent::PslgCleanup {
                merged: 1,
                split: 2,
                removed: 1
            }),
            "  PSLG cleanup: merged 1 nodes, split 2 segments, removed 1 duplicates"
        );
    }

    #[test]
    fn constraint_lines_match() {
        assert_eq!(
            render_line(&LineEvent::CollinearSplit {
                before: 6,
                after: 8
            }),
            "  Split 6 segments into 8 sub-segments (collinear vertices)"
        );
        assert_eq!(
            render_line(&LineEvent::UnenforcedSegment {
                v0: 1,
                x0: -4.99868,
                y0: -4.99988,
                v1: 2,
                x1: 0.5,
                y1: 0.25,
                len: 0.147878,
            }),
            "  UNENFORCED: v1 (-4.99868,-4.99988)->v2 (0.5,0.25) len=0.147878"
        );
        assert_eq!(
            render_line(&LineEvent::UnenforcedCount {
                missed: 2,
                total: 6
            }),
            "Warning: 2 of 6 segments could not be enforced."
        );
        assert_eq!(
            render_line(&LineEvent::UnenforcedSplit {
                count: 3,
                full_rebuild: true
            }),
            "  Split 3 unenforced segments, rebuilding..."
        );
        assert_eq!(
            render_line(&LineEvent::UnenforcedSplit {
                count: 3,
                full_rebuild: false
            }),
            "  Split 3 unenforced segments, re-enforcing..."
        );
    }

    #[test]
    fn insertion_warning_pluralizes_like_the_vendor() {
        assert_eq!(
            render_line(&LineEvent::PointsNotInserted { count: 1 }),
            "Warning: 1 point could not be inserted (duplicate or unlocatable); left unconnected."
        );
        assert_eq!(
            render_line(&LineEvent::PointsNotInserted { count: 2 }),
            "Warning: 2 points could not be inserted (duplicate or unlocatable); left unconnected."
        );
    }

    #[test]
    fn pbc_lines_match() {
        assert_eq!(
            render_line(&LineEvent::PbcUntaggedSegments {
                marker: Marker::from_raw(5),
                count: 2
            }),
            "Warning: PBC boundary (marker 5) has 2 segment(s) without a declared side; pairing skipped."
        );
        assert_eq!(
            render_line(&LineEvent::PbcMissingSide {
                marker: Marker::from_raw(5)
            }),
            "Warning: PBC boundary (marker 5) is missing one side; pairing skipped."
        );
        assert_eq!(
            render_line(&LineEvent::PbcSideNodeMismatch {
                marker: Marker::from_raw(5),
                side_a: 3,
                side_b: 4
            }),
            "Warning: PBC boundary (marker 5) sides have 3 vs 4 nodes; pairing skipped."
        );
        assert_eq!(
            render_line(&LineEvent::PbcChainEdgeNoSegment),
            "Warning: PBC chain edge has no segment; partner not recorded"
        );
        assert_eq!(
            render_line(&LineEvent::PbcSameDirection),
            "Warning: paired PBC segments run the same direction; the two sides will not stay synchronized"
        );
    }

    #[test]
    fn reorder_and_refine_lines_match() {
        assert_eq!(
            render_line(&LineEvent::RcmBandwidth {
                bandwidth: 5,
                profile: 42
            }),
            "  Reverse Cuthill-McKee: bandwidth=5 profile=42"
        );
        assert_eq!(
            render_line(&LineEvent::CdtEstimate {
                tris: 12,
                bad: 3,
                area: 13.3115,
                seeds: 4
            }),
            "  CDT: 12 tris (3 bad), area=13.3115, seeds: 4"
        );
        assert_eq!(
            render_line(&LineEvent::EstTriangles {
                total: 100,
                thin_gaps: None,
                steiner_limit: 10000
            }),
            "  Est triangles: 100, Steiner limit: 10000"
        );
        assert_eq!(
            render_line(&LineEvent::EstTriangles {
                total: 100,
                thin_gaps: Some(6),
                steiner_limit: 10000
            }),
            "  Est triangles: 100 + 6 for thin gaps, Steiner limit: 10000"
        );
        assert_eq!(
            render_line(&LineEvent::QualityRefinement {
                inserted: 10,
                splits: 2,
                skipped: 1,
                failed: 0
            }),
            "Quality refinement: 10 Steiner points, 2 segment splits, 1 skipped, 0 failed insertions"
        );
    }

    #[test]
    fn quality_limit_reached_text_matches_the_vendor_block() {
        assert_eq!(
            render_line(&LineEvent::QualityLimitReached {
                max_steiner: 10000,
                left: 3
            }),
            "Error: quality refinement stopped at its limit of 10000 added points with 3 triangle(s) still below the minimum\nangle or above the area limit. The mesh would not meet the quality\nrequested, so no output is written. Check the geometry for very small\nfeatures (points or lines almost touching) that are not intended."
        );
    }

    #[test]
    fn io_lines_match() {
        assert_eq!(
            render_line(&LineEvent::ArcAngleClamped {
                idx: 3,
                angle: 270.0
            }),
            "Warning: arc 3 angle 270 deg clamped to [1,180]"
        );
        assert_eq!(
            render_line(&LineEvent::OpenRetrySucceeded {
                filename: "out.node"
            }),
            "note: 'out.node' was locked; open succeeded on retry"
        );
        assert_eq!(
            render_line(&LineEvent::CannotOpenOutput {
                filename: "out.node"
            }),
            "Cannot open output file out.node"
        );
    }
}
