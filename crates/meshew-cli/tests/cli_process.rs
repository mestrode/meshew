// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meshew"))
        .args(arguments)
        .output()
        .expect("run meshew binary")
}

#[test]
fn no_arguments_prints_the_unmodified_advisory_usage() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).expect("UTF-8 usage"),
        concat!(
            "Usage: tangle [switches] inputfile\n",
            "\n",
            "Switches:\n",
            "  -p    Read a Planar Straight-Line Graph (.poly file) and triangulate it.\n",
            "  -P    Suppress output of .poly file.\n",
            "  -j    Jettison vertices not present in any triangle from .node output.\n",
            "  -q    Quality mesh generation (min angle, default 20 deg, e.g. -q28.5).\n",
            "  -e    Output .edge file.\n",
            "  -A    Assign regional attributes from .poly regions.\n",
            "  -a    Area constraints (optional global max, e.g. -a0.5).\n",
            "  -z    Number items starting from zero.\n",
            "  -Q    Quiet mode.\n",
            "  -I    Suppress iteration numbers on output file names.\n",
            "  -Y    No Steiner points on boundary segments.\n",
            "  -n    Output .neigh file.\n",
            "  -R    Reorder nodes (reverse Cuthill-McKee).\n",
            "  -g    Convert a FEMM file (.fem/.fee/.feh/.fec) to a standalone\n",
            "        <base>_pslg.poly and exit (no meshing).\n",
            "  -C    Clean PSLG: merge near-duplicate nodes, split intersecting\n",
            "        segments, remove duplicates. Optional tolerance (e.g. -C0.001);\n",
            "        default is bounding-box diagonal * 1e-6.\n",
            "\n",
            "Input: .node or .poly files. Output: .1.node .1.ele [.1.edge] [.1.neigh] [.1.poly]\n"
        )
    );
}

#[test]
fn bare_optional_values_and_numeric_prefixes_match_the_oracle() {
    for flag in ["-q", "-a", "-C"] {
        assert_eq!(run(&[flag, "definitely-missing"]).status.code(), Some(2));
    }
    assert_eq!(
        run(&["-q1.2.3", "-Z", "definitely-missing"]).status.code(),
        Some(2)
    );
}

#[cfg(unix)]
#[test]
fn malformed_and_out_of_range_optional_values_abort() {
    use std::os::unix::process::ExitStatusExt;

    let subnormal = format!("-a0.{}1", "0".repeat(322));
    let huge = format!("-q{}", "9".repeat(400));
    for flag in ["-q.", "-a.", "-C.", &subnormal, &huge] {
        let output = run(&[flag, "definitely-missing"]);
        assert_eq!(output.status.signal(), Some(6), "flag {flag}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("stod"));
    }
}

#[test]
fn missing_bare_base_defaults_to_poly_with_p_otherwise_node() {
    let base =
        std::env::temp_dir().join(format!("meshew-default-extension-{}", std::process::id()));
    let base = base.to_string_lossy().into_owned();
    let poly = run(&["-p", &base]);
    assert_eq!(poly.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&poly.stderr).contains(".poly"));
    let node = run(&[&base]);
    assert_eq!(node.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&node.stderr).contains(".node"));
}
