// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! The console block rendering (ADR 0024, issue #88): one layout for
//! the plain `Display` block and the styled variant behind
//! [`write_report`], plus the weak spots section rendering (ADR 0025,
//! issue #90). Text emission only; every number is computed elsewhere.

use std::fmt;

use crate::StatsReport;
use crate::Summary;
use crate::weak_spots::region_aggregates;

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

/// The mid style when `mid` holds, absent otherwise and always in
/// the plain variant.
fn mid_style(styles: Option<&BlockStyles>, mid: bool) -> Option<anstyle::Style> {
    mid.then(|| styles.map(|s| s.mid)).flatten()
}

/// The histogram bin labels, parallel to the gaps between the
/// [`crate::ANGLE_BIN_EDGES`]; the last bin is the catch-all and
/// closes the bracket (issue #95, ADR 0027).
const ANGLE_BIN_LABELS: [&str; 9] = [
    "[0,10)",
    "[10,20)",
    "[20,30)",
    "[30,45)",
    "[45,60)",
    "[60,90)",
    "[90,120)",
    "[120,150)",
    "[150,180]",
];

/// The palette style of one histogram bin count (issue #95, ADR
/// 0027): red in the disaster bins \[0,10) and \[150,180], yellow in
/// the warning bins \[10,20) and \[120,150), each only with a
/// nonzero count; the good bins never style.
fn bin_style(styles: Option<&BlockStyles>, bin: usize, count: usize) -> Option<anstyle::Style> {
    match bin {
        0 | 8 => warn_style(styles, count > 0),
        1 | 7 => mid_style(styles, count > 0),
        _ => None,
    }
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
        for (bin, label) in ANGLE_BIN_LABELS.iter().enumerate() {
            write!(w, " {label}:")?;
            let count = report.angle_histogram.0[bin];
            styled_span(w, &count.to_string(), bin_style(styles, bin, count))?;
        }
        writeln!(w)?;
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
