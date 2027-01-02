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
fn no_arguments_prints_the_advisory_usage_with_the_meshew_s_extension() {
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
            "  -s    Print mesh statistics (counts, areas, angles, quality) after meshing.\n",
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

#[cfg(unix)]
mod live_oracle {
    use std::fs;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitStatus};
    use std::sync::OnceLock;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn oracle_binary() -> &'static Path {
        static ORACLE: OnceLock<PathBuf> = OnceLock::new();
        ORACLE.get_or_init(|| {
            let root = repo_root();
            let binary = root.join("target/cli-live-oracle");
            let mut compiler = Command::new("g++");
            compiler.args(["-O3", "-std=c++17"]);
            #[cfg(target_os = "linux")]
            compiler.arg("-static");
            let output = compiler
                .current_dir(&root)
                .args([
                    "-I",
                    "vendor/tangle",
                    "vendor/tangle/tangle.cpp",
                    "vendor/tangle/float256.cpp",
                    "-lm",
                    "-o",
                ])
                .arg(&binary)
                .output()
                .expect("spawn live C++ CLI oracle build");
            assert!(
                output.status.success(),
                "live C++ CLI oracle build failed\nstdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            binary
        })
    }

    fn directory_entries(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(dir).expect("read run directory") {
            let entry = entry.expect("directory entry");
            let path = entry.path();
            if path.is_file() {
                let name = path
                    .strip_prefix(dir)
                    .expect("relative run directory path")
                    .to_string_lossy()
                    .into_owned();
                entries.push((name, fs::read(&path).expect("read output file")));
            }
        }
        entries.sort();
        entries
    }

    struct RunOutcome {
        status: ExitStatus,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        entries: Vec<(String, Vec<u8>)>,
    }

    fn run_in(dir: &Path, binary: &Path, args: &[&str]) -> RunOutcome {
        fs::create_dir_all(dir).expect("create run directory");
        let output = Command::new(binary)
            .args(args)
            .current_dir(dir)
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .output()
            .expect("run CLI binary");
        RunOutcome {
            status: output.status,
            stdout: output.stdout,
            stderr: output.stderr,
            entries: directory_entries(dir),
        }
    }

    #[test]
    fn malformed_optional_suffixes_match_the_live_cpp_oracle() {
        let base = std::env::temp_dir().join(format!("meshew-cli-live-{}", std::process::id()));
        let mut case_index = 0_usize;
        let mut switches = Vec::new();
        for flag in ["-q", "-a", "-C"] {
            for value in [".0.1", "0..1", "0.0.1", "00.00.9"] {
                switches.push(format!("{flag}{value}"));
            }
        }
        switches.push("-q0.0.0".to_string());
        switches.push("-q1.2.3".to_string());
        for switch in &switches {
            case_index += 1;
            let case_dir = base.join(format!("case-{case_index}"));
            let oracle_dir = case_dir.join("oracle");
            let candidate_dir = case_dir.join("candidate");
            let oracle = run_in(
                &oracle_dir,
                oracle_binary(),
                &[switch.as_str(), "definitely-missing"],
            );
            let candidate = run_in(
                &candidate_dir,
                Path::new(env!("CARGO_BIN_EXE_meshew")),
                &[switch.as_str(), "definitely-missing"],
            );
            assert_eq!(
                oracle.status.code(),
                candidate.status.code(),
                "{switch}: exit code differs"
            );
            assert_eq!(
                oracle.status.signal(),
                candidate.status.signal(),
                "{switch}: signal differs"
            );
            assert_eq!(oracle.stdout, candidate.stdout, "{switch}: stdout differs");
            assert_eq!(oracle.stderr, candidate.stderr, "{switch}: stderr differs");
            assert_eq!(
                oracle.entries, candidate.entries,
                "{switch}: outputs differ"
            );
            fs::remove_dir_all(&case_dir).expect("clean case directory");
        }
    }

    /// Console pin core (issue #79): run one fixture through the live
    /// C++ oracle and the candidate and require the same exit code,
    /// byte-identical stdout and stderr, and the same output file name
    /// set. The corpus parity never compares stderr (the logs live
    /// outside the snapshot root), so these process-level pins are the
    /// only tripwires for the console lines (ADR 0020); the advisory
    /// floats went through the ostream defaultfloat family in issue #74,
    /// closing the last known divergence. One deliberate exclusion: the
    /// output file BYTES stay unpinned because a live-built oracle is
    /// compiler-environment-sensitive (the quality runner's gcc differs
    /// from the pinned corpus toolchain and shifted a .node coordinate
    /// by two bytes); byte identity is gated by the parity job with the
    /// pinned toolchain.
    fn assert_console_matches_oracle(tag: &str, fixture: &Path, args: &[&str]) {
        let file_name = fixture
            .file_name()
            .expect("fixture file name")
            .to_str()
            .expect("UTF-8 fixture name");
        let base =
            std::env::temp_dir().join(format!("meshew-cli-console-{tag}-{}", std::process::id()));
        let oracle_dir = base.join("oracle");
        let candidate_dir = base.join("candidate");
        for dir in [&oracle_dir, &candidate_dir] {
            fs::create_dir_all(dir).expect("create run directory");
            fs::copy(fixture, dir.join(file_name)).expect("copy fixture");
        }
        let oracle = run_in(&oracle_dir, oracle_binary(), args);
        let candidate = run_in(
            &candidate_dir,
            Path::new(env!("CARGO_BIN_EXE_meshew")),
            args,
        );
        assert_eq!(
            oracle.status.code(),
            candidate.status.code(),
            "exit code differs"
        );
        assert_eq!(oracle.stdout, candidate.stdout, "stdout differs");
        assert_eq!(oracle.stderr, candidate.stderr, "stderr differs");
        fn entry_names(entries: &[(String, Vec<u8>)]) -> Vec<&str> {
            entries.iter().map(|(name, _)| name.as_str()).collect()
        }
        assert_eq!(
            entry_names(&oracle.entries),
            entry_names(&candidate.entries),
            "output file set differs"
        );
        fs::remove_dir_all(&base).expect("clean run directory");
    }

    /// Console pin: a successful, non-quiet run must reproduce the
    /// oracle's stderr byte-for-byte, and the same output file name set.
    #[test]
    fn successful_run_stderr_matches_the_live_cpp_oracle() {
        let fixture = repo_root().join("vendor/tangle/myExample.poly");
        assert_console_matches_oracle("success", &fixture, &["-pq30e", "myExample.poly"]);
    }

    /// Console pin, scoped to the min-angle warning site (options.rs):
    /// a requested angle above the MINANGLE_MAX_VAL = 33.8 termination
    /// limit must warn through the ostream-default float family and the
    /// run must otherwise match the oracle byte-for-byte (issue #79).
    /// Independent of the pin above: a divergence in one console-float
    /// site must not mask the others.
    #[test]
    fn min_angle_warning_run_stderr_matches_the_live_cpp_oracle() {
        let fixture = repo_root().join("vendor/tangle/myExample.poly");
        assert_console_matches_oracle("min-angle", &fixture, &["-pq40e", "myExample.poly"]);
    }

    /// Console pin, scoped to the UNENFORCED listing site (constraints.rs:
    /// four coordinates plus the segment length, all through the
    /// ostream-default float family) and the refusal tail in pipeline.rs
    /// (issue #79). The fixture's two segments converge from a 1e-9
    /// near-duplicate pair onto a vertex just outside the bottom edge,
    /// so both cross that edge about 4e-14 apart; the PSLG cleanup's
    /// second crossing snap lands on the first intersection vertex, the
    /// start endpoint of the edge piece it splits, leaving a zero-length
    /// sub-segment behind (the degenerate-segment removal has already
    /// run). The piece is unenforceable and unsplittable, the retry loop
    /// exhausts itself, and the run refuses with exit code 4 and no
    /// output files.
    #[test]
    fn unenforced_refusal_stderr_matches_the_live_cpp_oracle() {
        let fixture = repo_root().join("crates/meshew-cli/tests/fixtures/unenforced-snap.poly");
        assert_console_matches_oracle("unenforced", &fixture, &["-p", "unenforced-snap.poly"]);
    }

    /// Console pin, scoped to the arc-angle warning site (poly_reader.rs,
    /// issue #79): both clamp bounds of the arc discretization warning,
    /// 270 deg clamped to 180 and 0.5 deg clamped to 1. The fixture is
    /// the readers' arc-clamp corpus fixture; meshing it refuses with
    /// "encloses no area" (exit 4), which this pin covers as well.
    #[test]
    fn arc_angle_warning_run_stderr_matches_the_live_cpp_oracle() {
        let fixture = repo_root().join("crates/meshew/tests/fixtures/readers/arc-clamp.poly");
        assert_console_matches_oracle("arc-angle", &fixture, &["-p", "arc-clamp.poly"]);
    }
}

fn stats_fixture_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("meshew-cli-stats-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create stats fixture dir");
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../meshew/tests/fixtures/a4/square.poly");
    std::fs::copy(fixture, dir.join("square.poly")).expect("copy square.poly fixture");
    dir
}

#[test]
fn s_switch_prints_statistics_after_the_wrote_line() {
    let dir = stats_fixture_dir("wrote");
    let output = Command::new(env!("CARGO_BIN_EXE_meshew"))
        .args(["-ps", "square.poly"])
        .current_dir(&dir)
        .output()
        .expect("run meshew binary");
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    let wrote = stderr.find("Wrote ").expect("Wrote line");
    let stats = stderr.find("Statistics: ").expect("statistics block");
    assert!(wrote < stats);
    assert!(stderr.contains("Steiner points: 0"));
}

#[test]
fn s_switch_overrides_quiet_mode() {
    let dir = stats_fixture_dir("quiet");
    let output = Command::new(env!("CARGO_BIN_EXE_meshew"))
        .args(["-psQ", "square.poly"])
        .current_dir(&dir)
        .output()
        .expect("run meshew binary");
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 stderr");
    assert!(!stderr.contains("Input: "));
    assert!(!stderr.contains("Wrote "));
    assert!(stderr.contains(
        "Statistics: 4 vertices, 2 triangles, 4 segments, 4 boundary edges, 0 unused vertices"
    ));
    assert!(stderr.contains("Steiner points: 0"));
}
