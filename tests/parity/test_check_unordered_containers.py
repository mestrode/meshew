# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Standard-library regressions for the unordered-container determinism gate."""

import importlib.util
import pathlib
import subprocess
import sys
import tempfile
import unittest

GATE = pathlib.Path(__file__).resolve().parent / "check_unordered_containers.py"
REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location("check_unordered_containers", GATE)
_gate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_gate)
PRODUCTION_DIRS = _gate.PRODUCTION_DIRS


def run_gate(root):
    return subprocess.run(
        [sys.executable, str(GATE), "--root", str(root)],
        capture_output=True,
        text=True,
        timeout=60,
    )


def write_production(root, body):
    for relative in PRODUCTION_DIRS:
        (pathlib.Path(root) / relative).mkdir(parents=True, exist_ok=True)
    source = pathlib.Path(root) / "crates" / "meshew" / "src"
    (source / "lib.rs").write_text(body)
    return source


LOOKUP_ONLY = """
use std::collections::{HashMap, HashSet};

fn f(edges: &HashSet<(i32, i32)>) -> bool {
    let mut m: HashMap<i32, i32> = HashMap::new();
    m.insert(1, 2);
    let mut s: HashSet<i32> = HashSet::new();
    s.insert(3);
    s.contains(&3) && m.contains_key(&1) && edges.contains(&(1, 2))
}
"""


class GateRegressionTests(unittest.TestCase):
    def assert_finding(self, root, fragment):
        result = run_gate(root)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(fragment, result.stdout)

    def test_lookup_only_containers_pass(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, LOOKUP_ONLY)
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("clean", result.stdout)

    def test_iterated_hash_map_fails(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, LOOKUP_ONLY + "\nfn g(m: &HashMap<i32, i32>) { for (k, v) in m {} }\n")
            self.assert_finding(root, "iterating use of unordered container 'm'")

    def test_iter_method_fails(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, LOOKUP_ONLY + "\nfn g(m: &HashMap<i32, i32>) { for k in m.keys() {} }\n")
            self.assert_finding(root, "iterating use of unordered container 'm'")

    def test_values_and_drain_fail(self):
        for expression in ["m.values()", "m.drain()", "m.into_iter()", "m.iter()", "m.iter_mut()"]:
            with self.subTest(expression=expression), tempfile.TemporaryDirectory() as root:
                write_production(root, LOOKUP_ONLY + f"\nfn g(m: &mut HashMap<i32, i32>) {{ for x in {expression} {{}} }}\n")
                self.assert_finding(root, "iterating use of unordered container 'm'")

    def test_extend_from_hash_map_fails(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, LOOKUP_ONLY + "\nfn g(m: &HashMap<i32, i32>, out: &mut Vec<i32>) { out.extend(m.values()); }\n")
            self.assert_finding(root, "iterating use of unordered container 'm'")

    def test_param_and_field_receivers_are_checked(self):
        body = (
            LOOKUP_ONLY
            + "\nstruct S { seen: HashSet<i32> }\n"
            + "fn g(s: &S) { for v in s.seen.iter() {} }\n"
        )
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            self.assert_finding(root, "iterating use of unordered container 'seen'")

    def test_swapped_field_for_in_iteration_fails(self):
        body = LOOKUP_ONLY + "\nfn h(m: &Mesh) { for (k, v) in &m.pbc_twin {} }\n"
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            self.assert_finding(root, "iterating use of swapped unordered field 'pbc_twin'")

    def test_swapped_field_iter_fails_from_other_file(self):
        with tempfile.TemporaryDirectory() as root:
            source = write_production(root, LOOKUP_ONLY)
            (source / "other.rs").write_text(
                "fn h(m: &Mesh) { m.pbc_node_type.iter(); }\n"
            )
            self.assert_finding(root, "iterating use of swapped unordered field 'pbc_node_type'")

    def test_swapped_field_lookup_only_passes(self):
        body = LOOKUP_ONLY + "\nfn h(m: &Mesh) { m.pbc_twin.get(&1); m.pbc_node_type.insert(1, 2); }\n"
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("clean", result.stdout)

    def test_btree_iteration_passes(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, "\nuse std::collections::BTreeMap;\nfn g(m: &BTreeMap<i32, i32>) { for (k, v) in m {} }\n")
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_wall_clock_and_randomness_sources_fail(self):
        for fragment, label in [
            ("std::time::SystemTime::now()", "SystemTime"),
            ("std::time::Instant::now()", "Instant"),
            ("let h = std::collections::hash_map::RandomState::new();", "RandomState"),
        ]:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as root:
                write_production(root, "\nfn g() { let _ = " + fragment + " }\n")
                self.assert_finding(root, label)

    def test_duration_and_sleep_pass(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(
                root,
                "\nuse std::thread::sleep;\nuse std::time::Duration;\n"
                + "fn g() { sleep(Duration::from_millis(1)); }\n",
            )
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_commented_iteration_passes(self):
        with tempfile.TemporaryDirectory() as root:
            write_production(root, LOOKUP_ONLY + "\n// for (k, v) in m {}\n")
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_slash_slash_inside_string_literal_passes(self):
        body = LOOKUP_ONLY + '\nfn g() { let url = "https://example.com//path"; }\n'
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_iteration_after_string_with_slash_slash_fails(self):
        body = (
            LOOKUP_ONLY
            + '\nfn g(m: &HashMap<i32, i32>) { let s = "a//b"; for (k, v) in m {} }\n'
        )
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            self.assert_finding(root, "iterating use of unordered container 'm'")

    def test_raw_string_with_slash_slash_passes(self):
        body = LOOKUP_ONLY + '\nfn g() { let s = r#"a//b"#; }\n'
        with tempfile.TemporaryDirectory() as root:
            write_production(root, body)
            result = run_gate(root)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_missing_production_directory_fails(self):
        with tempfile.TemporaryDirectory() as root:
            result = run_gate(root)
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertIn("missing production source directory", result.stdout)

    def test_real_production_sources_pass(self):
        result = run_gate(REPO_ROOT)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
