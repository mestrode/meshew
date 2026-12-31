// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh statistics (ADR 0022, extended by ADRs 0023, 0024 and 0025): the one
//! read-only cross-section over the interchange [`Mesh`] behind the
//! CLI's `-s` switch and the post-hoc `meshew-stats` binary (issue
//! #82). meshew-native code with no vendor counterpart and no oracle
//! path: the parity corpus never passes `-s` and never compares
//! stderr.
//!
//! [`from_mesh`] is the single computation path. The report is a plain
//! data type with `Option` sections, so the post-hoc path can report
//! `n/a` for what result files cannot reconstruct. Issue #86 adds the
//! degenerate-count, size-gradation and vertex-valence sections and
//! the composite quality score (ADR 0023); issue #88 aligns the
//! summary lines in a right-aligned min/max/mean grid and adds the
//! cargo-styled console variant behind [`write_report`] (ADR 0024);
//! issue #90 adds the weak spots section, located hints that say
//! where the violators, degenerates and gradation pairs sit.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use meshew::{PipelineState, tri_metric};
use meshew_io::mesh::{Mesh, Options, Point};

/// sqrt(3) as the f64 nearest value (std's SQRT_3 is still unstable).
const SQRT_3: f64 = 1.7320508075688772;

/// Min/max/mean of one metric over all live triangles (or unique edges).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub min: f64,
    pub max: f64,
    pub mean: f64,
}

/// Angle histogram bin edges in degrees: \[0,10), \[10,20), \[20,30),
/// \[30,45), \[45,60), \[60,90]; the last bin includes 90.
pub const ANGLE_BIN_EDGES: [f64; 7] = [0.0, 10.0, 20.0, 30.0, 45.0, 60.0, 90.0];

/// Counts per angle histogram bin (see [`ANGLE_BIN_EDGES`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AngleHistogram(pub [usize; 6]);

impl AngleHistogram {
    fn add(&mut self, angle_deg: f64) {
        for i in 0..5 {
            if angle_deg < ANGLE_BIN_EDGES[i + 1] {
                self.0[i] += 1;
                return;
            }
        }
        self.0[5] += 1;
    }
}

/// Constraint violations of the finished mesh against the requested
/// quality, recounted through the core's own [`tri_metric`] detector
/// (no reimplementation). `cos_min_ang = -1.0` selects `tri_metric`'s
/// exact per-triangle min-angle path instead of its cos-ratio fast
/// path. Issue #90 adds the located spots: every violator carries its
/// triangle centroid in document coordinates, so the weak spots
/// section can say where to look. `Copy` is gone with the vectors.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Violations {
    pub angle_violations: usize,
    pub area_violations: usize,
    pub worst_metric: f64,
    /// Located min-angle violators, worst first (issue #90).
    pub angle_spots: Vec<AngleViolator>,
    /// Located area violators, worst first (issue #90).
    pub area_spots: Vec<AreaViolator>,
}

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
/// render-time detail of `region_aggregates`, so private.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RegionViolators {
    region: f64,
    limit: f64,
    count: usize,
    worst_severity: f64,
}

/// The mesh-internal weak spots (issue #90, ADR 0022 amendment):
/// located degenerate triangles and gradation pairs above 2, computed
/// by [`from_mesh`] and therefore also present on the post-hoc path.
/// The constraint spots live in [`Violations`], because they need the
/// requested options and exist only on the CLI path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeakSpots {
    pub degenerate: Vec<DegenerateSpot>,
    pub gradation: Vec<GradationSpot>,
}

/// Size gradation over interior adjacent triangle pairs (issue #86,
/// ADR 0023): per interior edge with exactly two incident live,
/// non-degenerate triangles, the ratio of the larger to the smaller
/// longest edge (h) of the two adjacent triangles. Pairs with a
/// degenerate triangle are excluded (the quality score punishes
/// degenerates through q = 0); `None` when no valid pair exists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gradation {
    pub n_pairs: usize,
    pub max_ratio: f64,
    pub mean_ratio: f64,
    pub n_above_2: usize,
}

/// Vertex valence cross-section (issue #86, ADR 0023): a vertex's
/// degree is its number of incident unique edges, counted over used
/// vertices. Interior ideal is 6, boundary ideal 4; geometric corners
/// necessarily deviate, so the irregular counts are diagnostics, not
/// scored quality (the mean valence is fixed by Euler's formula).
/// Self-loops (a degenerate triangle with a repeated vertex) count
/// twice toward the degree, matching the unique-edge walk.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Valence {
    pub min: usize,
    pub max: usize,
    pub mean: f64,
    pub n_boundary: usize,
    pub irregular_interior: usize,
    pub irregular_boundary: usize,
}

/// The composite mesh quality score (issue #86, ADR 0023):
/// 100 * (0.5 * mean(q) + 0.3 * p1(q) + 0.2 * gradation), with q the
/// quality coefficient over all live triangles (degenerates as 0),
/// p1 its first percentile (the strict minimum below 100 triangles)
/// and the gradation term full up to 2x adjacent size growth, linear
/// to 0 at 4x. A heuristic summary, not a physical error bound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QualityScore {
    pub score: u8,
    pub shape_mean: f64,
    pub shape_p1: f64,
    pub gradation: f64,
}

/// The mesh statistics report: counts plus optional metric sections.
/// The shape sections are `None` without a non-degenerate triangle,
/// `gradation` also without a valid interior pair; `valence` and
/// `quality_score` exist for every mesh with a live triangle (an
/// all-degenerate mesh scores 0); `steiner` is `None` unless the
/// caller fills it — the CLI computes it exactly (unless `-j` jettison
/// or `-C` clean PSLG removed or merged input vertices), the post-hoc
/// path reconstructs it by bit-exact coordinate matching and sets
/// [`StatsReport::reconstructed`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsReport {
    pub n_vertices: usize,
    pub n_triangles: usize,
    pub n_segments: usize,
    pub n_boundary_edges: usize,
    pub n_unused_vertices: usize,
    pub n_unique_edges: usize,
    /// Live triangles with zero area or perimeter: the Jacobian
    /// criterion for linear triangles (constant Jacobian 2A, positive
    /// orientation enforced, so inverted elements cannot occur).
    pub n_degenerate: usize,
    pub steiner: Option<usize>,
    pub jettisoned: Option<usize>,
    /// True when steiner/jettisoned were reconstructed by bit-exact
    /// coordinate matching against the original input (post-hoc path,
    /// issue #82 Rung 3); the block labels them "(reconstructed)".
    pub reconstructed: bool,
    pub total_area: f64,
    pub areas: Option<Summary>,
    pub angles: Option<Summary>,
    pub angle_histogram: AngleHistogram,
    pub aspect_ratio: Option<Summary>,
    pub radius_ratio: Option<Summary>,
    pub quality_coefficient: Option<Summary>,
    pub edge_lengths: Option<Summary>,
    pub gradation: Option<Gradation>,
    pub valence: Option<Valence>,
    pub quality_score: Option<QualityScore>,
    pub violations: Option<Violations>,
    /// Located mesh-internal weak spots (issue #90): empty on a clean
    /// mesh, and the section prints nothing.
    pub weak_spots: WeakSpots,
}

/// Computes the report over every live triangle of the mesh. Dead triangle
/// slots (`v[0] < 0`) are excluded entirely; degenerate triangles (zero
/// area or perimeter) count as triangles but contribute no shape metrics.
pub fn from_mesh(mesh: &Mesh) -> StatsReport {
    let mut report = StatsReport {
        n_vertices: mesh.vertices.len(),
        n_segments: mesh.segments.len(),
        ..StatsReport::default()
    };

    let mut used = vec![false; mesh.vertices.len()];
    // Sorted vertex pair -> edge accumulator: incident live triangles,
    // edge length, and the first two incident live triangles (issue
    // #86: the gradation pairs need the adjacent triangles).
    let mut edges: BTreeMap<(i32, i32), EdgeAcc> = BTreeMap::new();
    // Per live triangle in walk order: longest edge (h), degenerate
    // flag, and quality coefficient, indexed by the ordinals stored
    // in the edge accumulator.
    let mut samples: Vec<TriSample> = Vec::new();

    let mut area_sum = 0.0;
    let mut angle_sum = 0.0;
    let mut aspect_sum = 0.0;
    let mut radius_sum = 0.0;
    let mut q_sum = 0.0;
    let mut angle_count = 0_usize;
    let mut metric_count = 0_usize;
    let mut area_min = f64::INFINITY;
    let mut area_max = f64::NEG_INFINITY;
    let mut angle_min = f64::INFINITY;
    let mut angle_max = f64::NEG_INFINITY;
    let mut aspect_min = f64::INFINITY;
    let mut aspect_max = f64::NEG_INFINITY;
    let mut radius_min = f64::INFINITY;
    let mut radius_max = f64::NEG_INFINITY;
    let mut q_min = f64::INFINITY;
    let mut q_max = f64::NEG_INFINITY;

    for t in &mesh.triangles {
        if t.v[0] < 0 {
            continue;
        }
        report.n_triangles += 1;
        for v in t.v {
            used[v as usize] = true;
        }
        let live_index = samples.len();
        for j in 0..3 {
            let a = t.v[j];
            let b = t.v[(j + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            let p = &mesh.vertices[a as usize];
            let q = &mesh.vertices[b as usize];
            let length = ((q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y)).sqrt();
            let entry = edges.entry(key).or_default();
            if entry.count == 0 {
                entry.length = length;
            }
            entry.count += 1;
            if entry.count <= 2 {
                entry.tris[entry.count - 1] = live_index;
            }
        }

        let a = &mesh.vertices[t.v[0] as usize];
        let b = &mesh.vertices[t.v[1] as usize];
        let c = &mesh.vertices[t.v[2] as usize];
        let la2 = dist2(b, c);
        let lb2 = dist2(a, c);
        let lc2 = dist2(a, b);
        let la = la2.sqrt();
        let lb = lb2.sqrt();
        let lc = lc2.sqrt();
        let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        let area = 0.5 * cross.abs();
        report.total_area += area;
        area_sum += area;
        area_min = area_min.min(area);
        area_max = area_max.max(area);

        let perimeter = la + lb + lc;
        let l_min = la.min(lb).min(lc);
        let l_max = la.max(lb).max(lc);
        let degenerate = area <= 0.0 || perimeter <= 0.0;
        samples.push(TriSample {
            h: l_max,
            degenerate,
            q: 0.0,
        });
        if degenerate {
            report.n_degenerate += 1;
            report.weak_spots.degenerate.push(DegenerateSpot {
                loc: Location {
                    x: (a.x + b.x + c.x) / 3.0,
                    y: (a.y + b.y + c.y) / 3.0,
                },
            });
            continue; // degenerate: no meaningful angles or shape metrics
        }
        metric_count += 1;

        for (adj2_a, adj2_b, opp2) in [(lb2, lc2, la2), (la2, lc2, lb2), (la2, lb2, lc2)] {
            let cos =
                ((adj2_a + adj2_b - opp2) / (2.0 * (adj2_a * adj2_b).sqrt())).clamp(-1.0, 1.0);
            let angle = cos.acos() * 180.0 / std::f64::consts::PI;
            angle_sum += angle;
            angle_count += 1;
            angle_min = angle_min.min(angle);
            angle_max = angle_max.max(angle);
            report.angle_histogram.add(angle);
        }

        let aspect = l_max / l_min;
        aspect_sum += aspect;
        aspect_min = aspect_min.min(aspect);
        aspect_max = aspect_max.max(aspect);

        let r = area / (perimeter / 2.0);
        let circum = la * lb * lc / (4.0 * area);
        let radius = 2.0 * r / circum;
        radius_sum += radius;
        radius_min = radius_min.min(radius);
        radius_max = radius_max.max(radius);

        let q = 4.0 * SQRT_3 * area / (la2 + lb2 + lc2);
        samples[live_index].q = q;
        q_sum += q;
        q_min = q_min.min(q);
        q_max = q_max.max(q);
    }

    report.n_unused_vertices = used.iter().filter(|used| !**used).count();
    report.n_unique_edges = edges.len();
    report.n_boundary_edges = edges.values().filter(|e| e.count == 1).count();

    if report.n_triangles > 0 {
        report.areas = Some(Summary {
            min: area_min,
            max: area_max,
            mean: area_sum / report.n_triangles as f64,
        });
    }
    if metric_count > 0 {
        report.angles = Some(Summary {
            min: angle_min,
            max: angle_max,
            mean: angle_sum / angle_count as f64,
        });
        report.aspect_ratio = Some(Summary {
            min: aspect_min,
            max: aspect_max,
            mean: aspect_sum / metric_count as f64,
        });
        report.radius_ratio = Some(Summary {
            min: radius_min,
            max: radius_max,
            mean: radius_sum / metric_count as f64,
        });
        report.quality_coefficient = Some(Summary {
            min: q_min,
            max: q_max,
            mean: q_sum / metric_count as f64,
        });
    }
    if !edges.is_empty() {
        let mut l_min = f64::INFINITY;
        let mut l_max = f64::NEG_INFINITY;
        let mut l_sum = 0.0;
        for e in edges.values() {
            l_min = l_min.min(e.length);
            l_max = l_max.max(e.length);
            l_sum += e.length;
        }
        report.edge_lengths = Some(Summary {
            min: l_min,
            max: l_max,
            mean: l_sum / edges.len() as f64,
        });
    }

    let (gradation, gradation_term, gradation_spots) = gradation_section(mesh, &edges, &samples);
    report.gradation = gradation;
    report.weak_spots.gradation = gradation_spots;
    report.valence = valence_section(mesh, &used, &edges);
    report.quality_score = quality_score_section(&samples, gradation_term);
    report
}

/// Size gradation over interior adjacent triangle pairs (issue #86,
/// ADR 0023): one pair per interior edge with exactly two incident
/// live, non-degenerate triangles. Returns the report section (`None`
/// without a valid pair), the score's gradation term (the mean
/// clamped credit that is vacuously 1.0 when no valid pair exists),
/// and the located pairs above 2 for the weak spots section (issue
/// #90), worst first.
fn gradation_section(
    mesh: &Mesh,
    edges: &BTreeMap<(i32, i32), EdgeAcc>,
    samples: &[TriSample],
) -> (Option<Gradation>, f64, Vec<GradationSpot>) {
    let mut n_pairs = 0_usize;
    let mut ratio_sum = 0.0;
    let mut max_ratio = 0.0_f64;
    let mut above_2 = 0_usize;
    let mut term_sum = 0.0;
    let mut spots: Vec<GradationSpot> = Vec::new();
    for (&(va, vb), e) in edges {
        if e.count != 2 {
            continue;
        }
        let (a, b) = (samples[e.tris[0]], samples[e.tris[1]]);
        if a.degenerate || b.degenerate {
            continue;
        }
        let ratio = if a.h >= b.h { a.h / b.h } else { b.h / a.h };
        n_pairs += 1;
        ratio_sum += ratio;
        max_ratio = max_ratio.max(ratio);
        if ratio > 2.0 {
            above_2 += 1;
            let p = &mesh.vertices[va as usize];
            let q = &mesh.vertices[vb as usize];
            spots.push(GradationSpot {
                loc: Location {
                    x: (p.x + q.x) / 2.0,
                    y: (p.y + q.y) / 2.0,
                },
                ratio,
            });
        }
        term_sum += ((4.0 - ratio) / 2.0).clamp(0.0, 1.0);
    }
    if n_pairs == 0 {
        return (None, 1.0, spots);
    }
    // Worst first for the weak spots section (issue #90); the stable
    // sort keeps the BTreeMap's edge order as the deterministic
    // tie-break.
    spots.sort_by(|a, b| b.ratio.total_cmp(&a.ratio));
    (
        Some(Gradation {
            n_pairs,
            max_ratio,
            mean_ratio: ratio_sum / n_pairs as f64,
            n_above_2: above_2,
        }),
        term_sum / n_pairs as f64,
        spots,
    )
}

/// Vertex valence section (issue #86, ADR 0023): degree over unique
/// edges, boundary = endpoint of an edge with one incident triangle;
/// `None` without a used vertex.
fn valence_section(
    mesh: &Mesh,
    used: &[bool],
    edges: &BTreeMap<(i32, i32), EdgeAcc>,
) -> Option<Valence> {
    let mut degree = vec![0_usize; mesh.vertices.len()];
    let mut boundary = vec![false; mesh.vertices.len()];
    for (&(a, b), e) in edges {
        degree[a as usize] += 1;
        degree[b as usize] += 1;
        if e.count == 1 {
            boundary[a as usize] = true;
            boundary[b as usize] = true;
        }
    }
    let mut section = Valence::default();
    let mut min = usize::MAX;
    let mut max = 0_usize;
    let mut sum = 0_usize;
    let mut count = 0_usize;
    for i in 0..mesh.vertices.len() {
        if !used[i] {
            continue;
        }
        min = min.min(degree[i]);
        max = max.max(degree[i]);
        sum += degree[i];
        count += 1;
        if boundary[i] {
            section.n_boundary += 1;
            if degree[i] != 4 {
                section.irregular_boundary += 1;
            }
        } else if degree[i] != 6 {
            section.irregular_interior += 1;
        }
    }
    if count == 0 {
        return None;
    }
    section.min = min;
    section.max = max;
    section.mean = sum as f64 / count as f64;
    Some(section)
}

/// Composite quality score (issue #86, ADR 0023): q over all live
/// triangles (degenerates as 0), the first percentile instead of the
/// strict minimum, and the gradation term; an all-degenerate mesh
/// scores 0 without vacuous gradation credit. `None` without a live
/// triangle.
fn quality_score_section(samples: &[TriSample], gradation_term: f64) -> Option<QualityScore> {
    if samples.is_empty() {
        return None;
    }
    if samples.iter().all(|s| s.degenerate) {
        return Some(QualityScore::default()); // score 0 by definition
    }
    let n = samples.len();
    let shape_mean = samples.iter().map(|s| s.q).sum::<f64>() / n as f64;
    let mut ascending: Vec<f64> = samples.iter().map(|s| s.q).collect();
    ascending.sort_by(|a, b| a.total_cmp(b));
    let shape_p1 = ascending[percentile_index(n)];
    let raw = 0.5 * shape_mean + 0.3 * shape_p1 + 0.2 * gradation_term;
    Some(QualityScore {
        score: (100.0 * raw).round().clamp(0.0, 100.0) as u8,
        shape_mean,
        shape_p1,
        gradation: gradation_term,
    })
}

/// Recounts the mesh's constraint violations through the core's own
/// [`tri_metric`] detector. `None` when the run requested neither quality
/// (`-q`) nor an area limit (`-a`); region area limits count as constraints
/// whenever a triangle carries one. Issue #90 fills the located spot
/// lists, worst first, with the triangle walk order as the
/// deterministic tie-break.
pub fn violations_from_options(mesh: &Mesh, opts: &Options) -> Option<Violations> {
    if !opts.quality && !opts.area_limit {
        return None;
    }
    let min_ang = if opts.quality { opts.min_angle } else { 0.0 };
    let global_max_a = if opts.area_limit && opts.max_area > 0.0 {
        opts.max_area
    } else {
        0.0
    };
    let state = PipelineState::default();
    let mut violations = Violations::default();
    for ti in 0..mesh.triangles.len() as i32 {
        let m = tri_metric(mesh, ti, min_ang, global_max_a, true, -1.0, &state);
        if m.ang_viol {
            violations.angle_violations += 1;
            let loc = centroid(mesh, ti);
            // The detector's own angle (the core min_angle behind
            // tri_metric's exact path), so the displayed number can
            // never disagree with the violation decision.
            let t = &mesh.triangles[ti as usize];
            let angle = meshew::min_angle(
                &mesh.vertices[t.v[0] as usize],
                &mesh.vertices[t.v[1] as usize],
                &mesh.vertices[t.v[2] as usize],
                &state,
            );
            violations.angle_spots.push(AngleViolator {
                loc,
                angle_deg: angle,
                target_deg: min_ang,
                severity: (min_ang - angle) / min_ang + 1.0,
            });
        }
        if m.area_viol {
            violations.area_violations += 1;
            let loc = centroid(mesh, ti);
            violations.area_spots.push(AreaViolator {
                loc,
                area: m.area,
                limit: m.effective_max_area,
                region: mesh.triangles[ti as usize].region_attrib,
                severity: m.area / m.effective_max_area,
            });
        }
        violations.worst_metric = violations.worst_metric.max(m.metric);
    }
    // Worst first (issue #90); the stable sort keeps the triangle walk
    // order as the deterministic tie-break.
    violations
        .angle_spots
        .sort_by(|a, b| b.severity.total_cmp(&a.severity));
    violations
        .area_spots
        .sort_by(|a, b| b.severity.total_cmp(&a.severity));
    Some(violations)
}

/// The centroid of one live triangle in document coordinates (issue
/// #90): the pipeline adds the bounding-box shift back at the end,
/// so output coordinates are the input document's.
fn centroid(mesh: &Mesh, ti: i32) -> Location {
    let t = &mesh.triangles[ti as usize];
    let a = &mesh.vertices[t.v[0] as usize];
    let b = &mesh.vertices[t.v[1] as usize];
    let c = &mesh.vertices[t.v[2] as usize];
    Location {
        x: (a.x + b.x + c.x) / 3.0,
        y: (a.y + b.y + c.y) / 3.0,
    }
}

/// Reconstructs the Steiner and jettisoned counts of a post-hoc mesh by
/// bit-exact coordinate matching against the original input mesh (issue
/// #82, Rung 3). Steiner: output vertices whose (x, y) bit pattern is not
/// among the input vertices; jettisoned: input vertices whose bit pattern
/// is not among the output vertices. Bit-exact on purpose: the pipeline
/// copies surviving input vertices unchanged (the bounding-box shift is
/// added back at the end), so any tolerance would hide real differences.
/// Caveat (ADR 0022): a -C clean PSLG run merged near-duplicates and moved
/// coordinates, so after -C both counts are estimates; the report labels
/// them "(reconstructed)".
pub fn reconstruct_counts(post_hoc: &Mesh, input: &Mesh) -> (usize, usize) {
    let bits = |p: &Point| (p.x.to_bits(), p.y.to_bits());
    let input_bits: HashSet<(u64, u64)> = input.vertices.iter().map(bits).collect();
    let output_bits: HashSet<(u64, u64)> = post_hoc.vertices.iter().map(bits).collect();
    let steiner = post_hoc
        .vertices
        .iter()
        .filter(|p| !input_bits.contains(&bits(p)))
        .count();
    let jettisoned = input
        .vertices
        .iter()
        .filter(|p| !output_bits.contains(&bits(p)))
        .count();
    (steiner, jettisoned)
}

/// Index of the first percentile in an ascending sample of length n:
/// floor(0.01*n), the strict minimum below 100 samples and never n
/// itself (issue #86, ADR 0023).
fn percentile_index(n: usize) -> usize {
    (0.01 * n as f64).floor() as usize
}

/// Per-edge accumulator of the unique-edge walk in [`from_mesh`]:
/// incident live-triangle count, edge length, and the first two
/// incident live triangles as ordinals into the per-triangle sample
/// vector (issue #86). The triangle ordinals are read only when
/// `count == 2`, so the `Default` zeros are never observed.
#[derive(Clone, Copy, Default)]
struct EdgeAcc {
    count: usize,
    length: f64,
    tris: [usize; 2],
}

/// Per-live-triangle sample of the single [`from_mesh`] walk (issue
/// #86, ADR 0023): longest edge (h), the degenerate flag, and the
/// quality coefficient q (degenerates as 0; the score includes them,
/// the q Summary section does not). Ordinals into the sample vector
/// live in [`EdgeAcc::tris`].
#[derive(Clone, Copy, Debug)]
struct TriSample {
    h: f64,
    degenerate: bool,
    q: f64,
}

fn dist2(p: &Point, q: &Point) -> f64 {
    (q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y)
}

/// One row of the min/max/mean grid (issue #88, ADR 0024): the section
/// label and the pre-formatted value tokens; `total` exists only for
/// the areas row.
struct GridRow {
    label: &'static str,
    total: Option<String>,
    min: String,
    max: String,
    mean: String,
}

impl GridRow {
    /// Tokens for one default-formatted summary line.
    fn plain(label: &'static str, summary: &Summary, total: Option<f64>) -> Self {
        Self::tokens(label, summary, total, |v| format!("{v}"))
    }

    /// Tokens for the angle line: four decimals, the acos-derived
    /// precedent of ADR 0022.
    fn angle(label: &'static str, summary: &Summary) -> Self {
        Self::tokens(label, summary, None, |v| format!("{v:.4}"))
    }

    fn tokens(
        label: &'static str,
        summary: &Summary,
        total: Option<f64>,
        value: impl Fn(f64) -> String,
    ) -> Self {
        GridRow {
            label,
            total: total.map(|total| format!("total={total}")),
            min: format!("min={}", value(summary.min)),
            max: format!("max={}", value(summary.max)),
            mean: format!("mean={}", value(summary.mean)),
        }
    }
}

/// The console block's styling palette (issue #88, ADR 0024):
/// cargo-like — bold header and section labels, red degenerate and
/// violation counts, the quality score colored by band.
struct BlockStyles {
    header: anstyle::Style,
    label: anstyle::Style,
    warn: anstyle::Style,
    good: anstyle::Style,
    mid: anstyle::Style,
}

impl BlockStyles {
    fn new() -> Self {
        Self {
            header: anstyle::Style::new().bold(),
            label: anstyle::Style::new().bold(),
            warn: anstyle::AnsiColor::Red.on_default(),
            good: anstyle::AnsiColor::Green.on_default(),
            mid: anstyle::AnsiColor::Yellow.on_default(),
        }
    }
}

/// Writes `text` wrapped in `style`'s escape codes; plain when the
/// block renders unstyled (the `Display` pin surface, ADR 0024).
fn styled_span(w: &mut dyn fmt::Write, text: &str, style: Option<anstyle::Style>) -> fmt::Result {
    match style {
        Some(style) => write!(w, "{}{text}{}", style.render(), style.render_reset()),
        None => write!(w, "{text}"),
    }
}

/// The label style of the palette, absent in the plain variant.
fn label_style(styles: Option<&BlockStyles>) -> Option<anstyle::Style> {
    styles.map(|s| s.label)
}

/// The warn style when `warn` holds, absent otherwise and always in
/// the plain variant.
fn warn_style(styles: Option<&BlockStyles>, warn: bool) -> Option<anstyle::Style> {
    warn.then(|| styles.map(|s| s.warn)).flatten()
}

/// Renders the block (issue #88, ADR 0024): one layout for both
/// variants — `styles = None` is the plain `Display` block, `Some`
/// the styled console block behind [`write_report`].
fn render(
    report: &StatsReport,
    w: &mut dyn fmt::Write,
    styles: Option<&BlockStyles>,
) -> fmt::Result {
    styled_span(w, "Statistics:", styles.map(|s| s.header))?;
    writeln!(
        w,
        " {} vertices, {} triangles, {} segments, {} boundary edges, {} unused vertices",
        report.n_vertices,
        report.n_triangles,
        report.n_segments,
        report.n_boundary_edges,
        report.n_unused_vertices
    )?;
    write!(w, "  ")?;
    styled_span(w, "Degenerate triangles:", label_style(styles))?;
    write!(w, " ")?;
    styled_span(
        w,
        &report.n_degenerate.to_string(),
        warn_style(styles, report.n_degenerate > 0),
    )?;
    writeln!(w)?;
    render_grid(report, w, styles)?;
    if report.angles.is_some() {
        write!(w, "  ")?;
        styled_span(w, "Angle histogram (deg):", label_style(styles))?;
        writeln!(
            w,
            " [0,10):{} [10,20):{} [20,30):{} [30,45):{} [45,60):{} [60,90]:{}",
            report.angle_histogram.0[0],
            report.angle_histogram.0[1],
            report.angle_histogram.0[2],
            report.angle_histogram.0[3],
            report.angle_histogram.0[4],
            report.angle_histogram.0[5]
        )?;
    }
    if let Some(gradation) = &report.gradation {
        write!(w, "  ")?;
        styled_span(w, "Size gradation (adjacent h ratio):", label_style(styles))?;
        writeln!(
            w,
            " max={} mean={}, pairs above 2: {} of {}",
            gradation.max_ratio, gradation.mean_ratio, gradation.n_above_2, gradation.n_pairs
        )?;
    }
    if let Some(valence) = &report.valence {
        write!(w, "  ")?;
        styled_span(w, "Vertex valence:", label_style(styles))?;
        writeln!(
            w,
            " min={} max={} mean={}, irregular interior (!=6): {}, irregular boundary (!=4): {}",
            valence.min,
            valence.max,
            valence.mean,
            valence.irregular_interior,
            valence.irregular_boundary
        )?;
    }
    write!(w, "  ")?;
    styled_span(w, "Steiner points:", label_style(styles))?;
    match report.steiner {
        Some(steiner) => {
            if report.reconstructed {
                writeln!(w, " {steiner} (reconstructed)")?;
            } else {
                writeln!(w, " {steiner}")?;
            }
        }
        None => writeln!(w, " n/a")?,
    }
    if let Some(jettisoned) = report.jettisoned {
        write!(w, "  ")?;
        styled_span(w, "Jettisoned vertices:", label_style(styles))?;
        if report.reconstructed {
            writeln!(w, " {jettisoned} (reconstructed)")?;
        } else {
            writeln!(w, " {jettisoned}")?;
        }
    }
    if let Some(violations) = &report.violations {
        write!(w, "  ")?;
        styled_span(w, "Constraint violations:", label_style(styles))?;
        write!(w, " ")?;
        styled_span(
            w,
            &violations.angle_violations.to_string(),
            warn_style(styles, violations.angle_violations > 0),
        )?;
        write!(w, " below min angle, ")?;
        styled_span(
            w,
            &violations.area_violations.to_string(),
            warn_style(styles, violations.area_violations > 0),
        )?;
        writeln!(
            w,
            " above area limit, worst severity {}",
            violations.worst_metric
        )?;
    }
    render_weak_spots(report, w, styles)?;
    if let Some(score) = &report.quality_score {
        write!(w, "  ")?;
        styled_span(w, "Quality score:", label_style(styles))?;
        write!(w, " ")?;
        let band = if score.score >= 80 {
            styles.map(|s| s.good)
        } else if score.score >= 50 {
            styles.map(|s| s.mid)
        } else {
            styles.map(|s| s.warn)
        };
        styled_span(w, &format!("{}/100", score.score), band)?;
        writeln!(
            w,
            " (shape mean {:.4}, shape p1 {:.4}, gradation {:.4})",
            score.shape_mean, score.shape_p1, score.gradation
        )?;
    }
    Ok(())
}

/// Renders the min/max/mean grid (issue #88, ADR 0024): every row gates
/// on its own section, so an all-degenerate mesh shows its zero areas
/// row instead of skipping the grid. The value tokens are
/// right-aligned per column, so the numbers stand under each other.
fn render_grid(
    report: &StatsReport,
    w: &mut dyn fmt::Write,
    styles: Option<&BlockStyles>,
) -> fmt::Result {
    let mut rows: Vec<GridRow> = Vec::new();
    if let Some(areas) = report.areas {
        rows.push(GridRow::plain("Areas:", &areas, Some(report.total_area)));
    }
    if let Some(angles) = report.angles {
        rows.push(GridRow::angle("Angles (deg):", &angles));
    }
    if let Some(aspect) = report.aspect_ratio {
        rows.push(GridRow::plain("Aspect ratio:", &aspect, None));
    }
    if let Some(radius) = report.radius_ratio {
        rows.push(GridRow::plain("Radius ratio:", &radius, None));
    }
    if let Some(q) = report.quality_coefficient {
        rows.push(GridRow::plain("Quality coefficient:", &q, None));
    }
    if let Some(edges) = report.edge_lengths {
        rows.push(GridRow::plain("Edge lengths:", &edges, None));
    }
    if rows.is_empty() {
        return Ok(());
    }
    let label_w = rows.iter().map(|r| r.label.len()).max().expect("rows");
    // The areas row always exists when any row does, so the total
    // column is never empty and every other row pads it blank.
    let total_w = rows
        .iter()
        .filter_map(|r| r.total.as_ref().map(String::len))
        .max()
        .expect("the areas row carries a total");
    let min_w = rows.iter().map(|r| r.min.len()).max().expect("rows");
    let max_w = rows.iter().map(|r| r.max.len()).max().expect("rows");
    let mean_w = rows.iter().map(|r| r.mean.len()).max().expect("rows");
    for row in &rows {
        write!(w, "  ")?;
        styled_span(w, &format!("{:<label_w$}", row.label), label_style(styles))?;
        match &row.total {
            Some(total) => write!(w, "  {:>total_w$}", total)?,
            None => write!(w, "  {}", " ".repeat(total_w))?,
        }
        writeln!(
            w,
            "  {:>min_w$}  {:>max_w$}  {:>mean_w$}",
            row.min, row.max, row.mean
        )?;
    }
    Ok(())
}

/// Maximum printed entries per weak spots list and per region
/// aggregate (issue #90): the remainder is summarized in one
/// `... and N more` line.
const WEAK_SPOT_TOP: usize = 10;

/// Per-region aggregate of the area violators (issue #90), a pure
/// function of the located spots: grouped over the bit pattern of the
/// region attribute (f64 is not Ord; adding 0.0 first folds -0.0 onto
/// 0.0 so both spellings group together, and NaN keeps one stable
/// key), sorted by count desc, then region number.
fn region_aggregates(area_spots: &[AreaViolator]) -> Vec<RegionViolators> {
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

/// Renders the weak spots section (issue #90, ADR 0022 amendment):
/// located hints for the constraint violators, the degenerate
/// triangles and the gradation pairs above 2, so the user can find
/// and fix them instead of counting blind. Every criterion gates on
/// its own data, so a clean mesh prints nothing. The constraint
/// criteria exist only with options (the CLI path); the mesh-internal
/// ones also print on the post-hoc path.
/// One weak spots criterion header: the bold label, the
/// warn-styled count (always a defect here, the blocks gate on
/// non-empty), and the fixed phrase that follows it.
fn render_spot_header(
    w: &mut dyn fmt::Write,
    styles: Option<&BlockStyles>,
    label: &str,
    count: usize,
    phrase: &str,
) -> fmt::Result {
    write!(w, "  ")?;
    styled_span(w, label, label_style(styles))?;
    write!(w, " ")?;
    styled_span(w, &count.to_string(), warn_style(styles, true))?;
    writeln!(w, "{phrase}")
}

/// Writes pre-formatted detail lines capped at [`WEAK_SPOT_TOP`],
/// then the `... and N more` summary; `more_suffix` extends the
/// summary (" regions" for the region lines).
fn render_capped(
    w: &mut dyn fmt::Write,
    lines: &[String],
    indent: &str,
    more_suffix: &str,
) -> fmt::Result {
    for line in lines.iter().take(WEAK_SPOT_TOP) {
        writeln!(w, "{indent}{line}")?;
    }
    if lines.len() > WEAK_SPOT_TOP {
        writeln!(
            w,
            "{indent}... and {} more{more_suffix}",
            lines.len() - WEAK_SPOT_TOP
        )?;
    }
    Ok(())
}

fn render_weak_spots(
    report: &StatsReport,
    w: &mut dyn fmt::Write,
    styles: Option<&BlockStyles>,
) -> fmt::Result {
    if let Some(violations) = &report.violations {
        if !violations.area_spots.is_empty() {
            let regions = region_aggregates(&violations.area_spots);
            render_spot_header(
                w,
                styles,
                "Weak spots (area limit):",
                violations.area_spots.len(),
                &format!(" triangles in {} regions", regions.len()),
            )?;
            let region_lines: Vec<String> = regions
                .iter()
                .map(|region| {
                    format!(
                        "region {} (max area {}): {} violators, worst {:.2}x",
                        region.region, region.limit, region.count, region.worst_severity
                    )
                })
                .collect();
            render_capped(w, &region_lines, "    ", " regions")?;
            writeln!(w, "    top offenders:")?;
            let offender_lines: Vec<String> = violations
                .area_spots
                .iter()
                .map(|spot| {
                    format!(
                        "({}, {}) area {} vs {} limit, {:.2}x, region {}",
                        spot.loc.x, spot.loc.y, spot.area, spot.limit, spot.severity, spot.region
                    )
                })
                .collect();
            render_capped(w, &offender_lines, "      ", "")?;
        }
        if !violations.angle_spots.is_empty() {
            render_spot_header(
                w,
                styles,
                "Weak spots (min angle):",
                violations.angle_spots.len(),
                " triangles",
            )?;
            let lines: Vec<String> = violations
                .angle_spots
                .iter()
                .map(|spot| {
                    format!(
                        "({}, {}) angle {:.4} vs {} target",
                        spot.loc.x, spot.loc.y, spot.angle_deg, spot.target_deg
                    )
                })
                .collect();
            render_capped(w, &lines, "    ", "")?;
        }
    }
    if !report.weak_spots.degenerate.is_empty() {
        render_spot_header(
            w,
            styles,
            "Weak spots (degenerate):",
            report.weak_spots.degenerate.len(),
            " triangles",
        )?;
        let lines: Vec<String> = report
            .weak_spots
            .degenerate
            .iter()
            .map(|spot| format!("({}, {})", spot.loc.x, spot.loc.y))
            .collect();
        render_capped(w, &lines, "    ", "")?;
    }
    if !report.weak_spots.gradation.is_empty() {
        render_spot_header(
            w,
            styles,
            "Weak spots (size gradation):",
            report.weak_spots.gradation.len(),
            " pairs above 2",
        )?;
        let lines: Vec<String> = report
            .weak_spots
            .gradation
            .iter()
            .map(|spot| format!("({}, {}) h ratio {}", spot.loc.x, spot.loc.y, spot.ratio))
            .collect();
        render_capped(w, &lines, "    ", "")?;
    }
    Ok(())
}

impl fmt::Display for StatsReport {
    /// The `-s` console block, plain variant (ADR 0024): the six
    /// summary lines share one right-aligned min/max/mean grid so the
    /// values stand under each other, every row gated on its own
    /// section. Angles print with four decimals (they are
    /// acos-derived) and the score sub-terms follow that precedent;
    /// every other number uses Rust's default formatting, because the
    /// block has no oracle path (ADR 0022). The styled console variant
    /// is [`write_report`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        render(self, f, None)
    }
}

/// Writes the styled statistics block (issue #88, ADR 0024): the same
/// aligned layout as the plain `Display` block with the cargo-like
/// palette. The caller owns the stripping: pass an `anstream`
/// auto-stream (the CLI wraps stderr, the post-hoc binary stdout), so
/// piped, redirected and NO_COLOR output stays byte-identical to the
/// plain block.
pub fn write_report(report: &StatsReport, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let styles = BlockStyles::new();
    let mut text = String::new();
    render(report, &mut text, Some(&styles)).expect("String fmt writes cannot fail");
    out.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::percentile_index;

    #[test]
    fn percentile_index_is_the_strict_minimum_below_100_samples() {
        assert_eq!(percentile_index(1), 0);
        assert_eq!(percentile_index(50), 0);
        assert_eq!(percentile_index(99), 0);
    }

    #[test]
    fn percentile_index_advances_every_hundred_samples() {
        assert_eq!(percentile_index(100), 1);
        assert_eq!(percentile_index(199), 1);
        assert_eq!(percentile_index(200), 2);
        assert_eq!(percentile_index(1000), 10);
    }
}
