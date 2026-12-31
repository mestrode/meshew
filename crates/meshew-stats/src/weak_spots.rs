// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The weak spots vocabulary (ADR 0025, issue #90): the located-spot
//! types every weak spots criterion carries, the per-region aggregate
//! of the area violators, and the triangle centroid helper. Data model
//! and aggregation only; the rendering lives in the render module, the
//! constraint-spot collection in
//! [`crate::violations_from_options`].

use std::collections::BTreeMap;

use meshew_io::mesh::Mesh;

/// A document-coordinate location of one weak spot (issue #90): the
/// (x, y) bundle every spot type carries, so the section's hints are
/// findable in the GUI. The pipeline adds the bounding-box shift back
/// at the end, so these are the input document's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Location {
    pub x: f64,
    pub y: f64,
}

/// One located area violator (issue #90, ADR 0022 amendment): the
/// triangle centroid, the violated effective limit, the carrying
/// region attribute, and the severity (area / limit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AreaViolator {
    pub loc: Location,
    pub area: f64,
    pub limit: f64,
    pub region: f64,
    pub severity: f64,
}

/// One located min-angle violator (issue #90, ADR 0022 amendment):
/// the triangle centroid, the actual smallest angle in degrees (the
/// core `min_angle` behind `tri_metric`'s exact path, so display and
/// detection can never disagree), the requested target, and the
/// severity ((target - angle) / target + 1, `tri_metric`'s exact-path
/// key).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleViolator {
    pub loc: Location,
    pub angle_deg: f64,
    pub target_deg: f64,
    pub severity: f64,
}

/// One degenerate triangle location (issue #90): the vertex mean, the
/// only stable location of a triangle with no meaningful area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DegenerateSpot {
    pub loc: Location,
}

/// One gradation pair above 2 (issue #90): the midpoint of the shared
/// edge, where the size jump happens, and the adjacent h ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradationSpot {
    pub loc: Location,
    pub ratio: f64,
}

/// Per-region aggregate of the area violators (issue #90): how many
/// violators one region attribute carries and how bad its worst one
/// is, with the limit that worst violator was checked against. A
/// render-time detail of `region_aggregates`, so crate-visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RegionViolators {
    pub(crate) region: f64,
    pub(crate) limit: f64,
    pub(crate) count: usize,
    pub(crate) worst_severity: f64,
}

/// The mesh-internal weak spots (issue #90, ADR 0022 amendment):
/// located degenerate triangles and gradation pairs above 2, computed
/// by [`crate::from_mesh`] and therefore also present on the post-hoc path.
/// The constraint spots live in [`crate::Violations`], because they need the
/// requested options and exist only on the CLI path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeakSpots {
    pub degenerate: Vec<DegenerateSpot>,
    pub gradation: Vec<GradationSpot>,
}

/// Per-region aggregate of the area violators (issue #90), a pure
/// function of the located spots: grouped over the bit pattern of the
/// region attribute (f64 is not Ord; adding 0.0 first folds -0.0 onto
/// 0.0 so both spellings group together, and NaN keeps one stable
/// key), sorted by count desc, then region number.
pub(crate) fn region_aggregates(area_spots: &[AreaViolator]) -> Vec<RegionViolators> {
    let mut by_region: BTreeMap<u64, RegionViolators> = BTreeMap::new();
    for spot in area_spots {
        let entry = by_region
            .entry((spot.region + 0.0).to_bits())
            .or_insert(RegionViolators {
                region: spot.region,
                limit: spot.limit,
                count: 0,
                worst_severity: f64::NEG_INFINITY,
            });
        entry.count += 1;
        if spot.severity > entry.worst_severity {
            entry.worst_severity = spot.severity;
            entry.limit = spot.limit;
        }
    }
    let mut regions: Vec<RegionViolators> = by_region.into_values().collect();
    regions.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then((a.region + 0.0).to_bits().cmp(&(b.region + 0.0).to_bits()))
    });
    regions
}

/// The centroid of one live triangle in document coordinates (issue
/// #90): the pipeline adds the bounding-box shift back at the end,
/// so output coordinates are the input document's.
pub(crate) fn centroid(mesh: &Mesh, ti: i32) -> Location {
    let t = &mesh.triangles[ti as usize];
    let a = &mesh.vertices[t.v[0] as usize];
    let b = &mesh.vertices[t.v[1] as usize];
    let c = &mesh.vertices[t.v[2] as usize];
    Location {
        x: (a.x + b.x + c.x) / 3.0,
        y: (a.y + b.y + c.y) / 3.0,
    }
}
