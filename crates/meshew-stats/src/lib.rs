// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Mesh statistics (ADR 0022): the one read-only cross-section over the
//! interchange [`Mesh`] behind the CLI's `-s` switch and the post-hoc
//! `meshew-stats` binary (issue #82). meshew-native code with no
//! vendor counterpart and no oracle path: the parity corpus never passes
//! `-s` and never compares stderr.
//!
//! [`from_mesh`] is the single computation path. The report is a plain data
//! type with `Option` sections, so the post-hoc path can report `n/a` for
//! what result files cannot reconstruct.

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
/// exact per-triangle min-angle path instead of its cos-ratio fast path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Violations {
    pub angle_violations: usize,
    pub area_violations: usize,
    pub worst_metric: f64,
}

/// The mesh statistics report: counts plus optional metric sections.
/// Sections are `None` when the mesh has no live (for the shape sections:
/// no non-degenerate) triangle; `steiner` is `None` unless the caller
/// fills it — the CLI computes it exactly (unless `-j` jettison or `-C`
/// clean PSLG removed or merged input vertices), the post-hoc path
/// reconstructs it by bit-exact coordinate matching and sets
/// [`StatsReport::reconstructed`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsReport {
    pub n_vertices: usize,
    pub n_triangles: usize,
    pub n_segments: usize,
    pub n_boundary_edges: usize,
    pub n_unused_vertices: usize,
    pub n_unique_edges: usize,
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
    pub violations: Option<Violations>,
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
    // Sorted vertex pair -> (incident live triangles, edge length).
    let mut edges: BTreeMap<(i32, i32), (usize, f64)> = BTreeMap::new();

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
        for j in 0..3 {
            let a = t.v[j];
            let b = t.v[(j + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            let p = &mesh.vertices[a as usize];
            let q = &mesh.vertices[b as usize];
            let length = ((q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y)).sqrt();
            let entry = edges.entry(key).or_insert((0, length));
            entry.0 += 1;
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
        if area <= 0.0 || perimeter <= 0.0 {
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

        let l_min = la.min(lb).min(lc);
        let l_max = la.max(lb).max(lc);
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
        q_sum += q;
        q_min = q_min.min(q);
        q_max = q_max.max(q);
    }

    report.n_unused_vertices = used.iter().filter(|used| !**used).count();
    report.n_unique_edges = edges.len();
    report.n_boundary_edges = edges.values().filter(|(count, _)| *count == 1).count();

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
        for (_, length) in edges.values() {
            l_min = l_min.min(*length);
            l_max = l_max.max(*length);
            l_sum += length;
        }
        report.edge_lengths = Some(Summary {
            min: l_min,
            max: l_max,
            mean: l_sum / edges.len() as f64,
        });
    }
    report
}

/// Recounts the mesh's constraint violations through the core's own
/// [`tri_metric`] detector. `None` when the run requested neither quality
/// (`-q`) nor an area limit (`-a`); region area limits count as constraints
/// whenever a triangle carries one.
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
        }
        if m.area_viol {
            violations.area_violations += 1;
        }
        violations.worst_metric = violations.worst_metric.max(m.metric);
    }
    Some(violations)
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

fn dist2(p: &Point, q: &Point) -> f64 {
    (q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y)
}

impl fmt::Display for StatsReport {
    /// The `-s` console block. Angles print with four decimals (they are
    /// acos-derived); every other number uses Rust's default formatting,
    /// because the block has no oracle path (ADR 0022).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Statistics: {} vertices, {} triangles, {} segments, {} boundary edges, {} unused vertices",
            self.n_vertices,
            self.n_triangles,
            self.n_segments,
            self.n_boundary_edges,
            self.n_unused_vertices
        )?;
        // Gated on angles, the strictest section: areas exists for every
        // live triangle, the shape sections only for non-degenerate ones,
        // so an all-degenerate mesh skips the block instead of tripping
        // the expects below.
        if let Some(angles) = self.angles {
            let areas = self.areas.expect("areas exist when angles do");
            let aspect = self.aspect_ratio.expect("aspect exists when areas do");
            let radius = self.radius_ratio.expect("radius exists when areas do");
            let q = self.quality_coefficient.expect("q exists when areas do");
            let edges = self.edge_lengths.expect("edges exist when areas do");
            writeln!(
                f,
                "  Areas: total={} min={} max={} mean={}",
                self.total_area, areas.min, areas.max, areas.mean
            )?;
            writeln!(
                f,
                "  Angles (deg): min={:.4} max={:.4} mean={:.4}",
                angles.min, angles.max, angles.mean
            )?;
            writeln!(
                f,
                "  Angle histogram (deg): [0,10):{} [10,20):{} [20,30):{} [30,45):{} [45,60):{} [60,90]:{}",
                self.angle_histogram.0[0],
                self.angle_histogram.0[1],
                self.angle_histogram.0[2],
                self.angle_histogram.0[3],
                self.angle_histogram.0[4],
                self.angle_histogram.0[5]
            )?;
            writeln!(
                f,
                "  Aspect ratio (longest/shortest edge): min={} max={} mean={}",
                aspect.min, aspect.max, aspect.mean
            )?;
            writeln!(
                f,
                "  Radius ratio (2r/R): min={} max={} mean={}",
                radius.min, radius.max, radius.mean
            )?;
            writeln!(
                f,
                "  Quality coefficient (4*sqrt(3)*A/sum(l^2)): min={} max={} mean={}",
                q.min, q.max, q.mean
            )?;
            writeln!(
                f,
                "  Edge lengths: min={} max={} mean={}",
                edges.min, edges.max, edges.mean
            )?;
        }
        match self.steiner {
            Some(steiner) => {
                if self.reconstructed {
                    writeln!(f, "  Steiner points: {steiner} (reconstructed)")?;
                } else {
                    writeln!(f, "  Steiner points: {steiner}")?;
                }
            }
            None => writeln!(f, "  Steiner points: n/a")?,
        }
        if let Some(jettisoned) = self.jettisoned {
            if self.reconstructed {
                writeln!(f, "  Jettisoned vertices: {jettisoned} (reconstructed)")?;
            } else {
                writeln!(f, "  Jettisoned vertices: {jettisoned}")?;
            }
        }
        if let Some(violations) = self.violations {
            writeln!(
                f,
                "  Constraint violations: {} below min angle, {} above area limit, worst severity {}",
                violations.angle_violations, violations.area_violations, violations.worst_metric
            )?;
        }
        Ok(())
    }
}
