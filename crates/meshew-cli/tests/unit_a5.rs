// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use meshew_cli::parse_options;
use meshew_io::mesh::Options;

#[test]
fn defaults_and_unknown_switches_match_the_cli_parser() {
    assert_eq!(parse_options(""), Options::default());
    assert_eq!(parse_options("Z?"), Options::default());
}

#[test]
fn every_documented_and_undocumented_switch_is_transliterated() {
    let opts = parse_options("pPgjq28.5eAa0.5zQIOYnxRC0.001");
    assert!(opts.pslg);
    assert!(opts.no_poly_out);
    assert!(opts.dump_poly);
    assert!(opts.jettison);
    assert!(opts.quality);
    assert_eq!(opts.min_angle, 28.5);
    assert!(opts.edges);
    assert!(opts.regions);
    assert!(opts.area_limit);
    assert!(opts.zero_indexed);
    assert_eq!(opts.first_index, 0);
    assert!(opts.quiet);
    assert!(opts.suppress_iter);
    assert!(opts.no_holes);
    assert!(opts.no_steiner);
    assert!(opts.neighbors);
    assert!(opts.stamp);
    assert!(opts.reorder);
    assert!(opts.clean_pslg);
    assert_eq!(opts.clean_tol, 0.001);
}

#[test]
fn optional_values_use_stod_prefix_and_clamping_rules() {
    let opts = parse_options("q1.2.3a0.5C0.025");
    assert_eq!(opts.min_angle, 1.2);
    assert_eq!(opts.max_area, 0.5);
    assert_eq!(opts.clean_tol, 0.025);
    assert_eq!(parse_options("q99").min_angle, 33.8);
    assert_eq!(parse_options("q").min_angle, 20.0);
    assert_eq!(parse_options("a").max_area, -1.0);
    assert_eq!(parse_options("C").clean_tol, -1.0);
}

#[test]
fn bare_area_limit_does_not_imply_region_assignment() {
    let bare = parse_options("a");
    assert!(bare.area_limit);
    assert!(!bare.regions);
    let with_regions = parse_options("aA");
    assert!(with_regions.area_limit);
    assert!(with_regions.regions);
}
