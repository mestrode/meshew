# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Standard-library regressions for the shared parity runner."""

import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

RUNNER_SOURCE = pathlib.Path(__file__).resolve().parent / "run_parity.py"


def sha256_file(path):
    digest = hashlib.sha256()
    digest.update(path.read_bytes())
    return digest.hexdigest()


def toolchain_versions():
    gcc = subprocess.check_output(["g++", "-dumpfullversion"], text=True).strip()
    rustc = subprocess.check_output(["rustc", "--version"], text=True).strip().split()[1]
    python = ".".join(str(part) for part in sys.version_info[:3])
    return {"python": python, "gcc": gcc, "rustc": rustc}


def write_executable(path, text):
    path.write_text(text)
    path.chmod(0o755)


class RunnerHarness:
    def __init__(self, root, *, input_name="input.node", companions=(), precreate_dirs=(), oracle_script="exit 0", candidate_script="exit 0"):
        self.root = pathlib.Path(root)
        self.repo = self.root / "repo"
        parity_dir = self.repo / "tests" / "parity"
        parity_dir.mkdir(parents=True)
        shutil.copyfile(RUNNER_SOURCE, parity_dir / "run_parity.py")
        self.runner = parity_dir / "run_parity.py"
        fixtures_dir = self.repo / "fixtures"
        fixtures_dir.mkdir()
        input_source = fixtures_dir / "input.node"
        input_source.write_text("0 1 0\n")
        fixtures = [
            {
                "id": "f1",
                "path": "fixtures/input.node",
                "group": "synthetic",
                "active": True,
                "sha256": sha256_file(input_source),
                "provenance": {"source": "runner regression"},
            }
        ]
        case = {
            "id": "case1",
            "fixture": "f1",
            "args": ["{input}"],
            "expected": {"exit": 0},
            "timeout": 10,
        }
        if input_name != "input.node":
            case["input_name"] = input_name
        if precreate_dirs:
            case["precreate_dirs"] = list(precreate_dirs)
        if companions:
            case["companions"] = []
            for index, companion_name in enumerate(companions, 2):
                companion_source = fixtures_dir / f"companion{index}.node"
                companion_source.write_text("0 1 0\n")
                fixtures.append(
                    {
                        "id": f"f{index}",
                        "path": f"fixtures/companion{index}.node",
                        "group": "synthetic",
                        "active": True,
                        "sha256": sha256_file(companion_source),
                        "provenance": {"source": "runner regression"},
                    }
                )
                case["companions"].append({"name": companion_name, "fixture": f"f{index}"})
        manifest = {
            "toolchain": toolchain_versions(),
            "fixtures": fixtures,
            "cases": [case],
            "required_switches": [],
            "coverage_limitation": {"statement": "runner regression only"},
        }
        self.manifest = self.repo / "tests" / "parity" / "manifest.json"
        self.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
        self.oracle = self.root / "oracle.sh"
        self.candidate = self.root / "candidate.sh"
        write_executable(self.oracle, "#!/bin/sh\n" + oracle_script + "\n")
        write_executable(self.candidate, "#!/bin/sh\n" + candidate_script + "\n")

    def run(self, work_dir=None):
        work = pathlib.Path(work_dir or self.root / "work")
        return subprocess.run(
            [
                sys.executable,
                str(self.runner),
                "--work-dir",
                str(work),
                "--manifest",
                str(self.manifest),
                "--oracle-binary",
                str(self.oracle),
                "--candidate-binary",
                str(self.candidate),
            ],
            capture_output=True,
            text=True,
            timeout=60,
            env=os.environ.copy(),
        )


class RunnerRegressionTests(unittest.TestCase):
    def test_identical_overwritten_input_passes(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                oracle_script='echo modified >> "$1"',
                candidate_script='echo modified >> "$1"',
            )
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)

    def test_candidate_side_input_corruption_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root, candidate_script='echo corruption >> "$1"')
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("input.node", result.stdout)

    def test_nested_declared_input_corruption_under_precreate_dirs_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                input_name="nested/input.node",
                precreate_dirs=["nested"],
                candidate_script='echo corruption >> "$1"',
            )
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("nested/input.node", result.stdout)

    def test_nested_companion_corruption_under_precreate_dirs_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                companions=["nested/companion.node"],
                precreate_dirs=["nested"],
                candidate_script='echo corruption >> nested/companion.node',
            )
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("nested/companion.node", result.stdout)

    def test_candidate_deletes_root_input_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root, candidate_script='rm "$1"')
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("input.node", result.stdout)

    def test_oracle_deletes_root_input_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root, oracle_script='rm "$1"')
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("input.node", result.stdout)

    def test_candidate_deletes_nested_input_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                input_name="nested/input.node",
                precreate_dirs=["nested"],
                candidate_script='rm "$1"',
            )
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("nested/input.node", result.stdout)

    def test_candidate_deletes_nested_companion_fails(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                companions=["nested/companion.node"],
                precreate_dirs=["nested"],
                candidate_script='rm nested/companion.node',
            )
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("nested/companion.node", result.stdout)

    def test_identical_deletion_passes(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                oracle_script='rm "$1"',
                candidate_script='rm "$1"',
            )
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)

    def test_both_sides_missing_nested_companion_passes(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                companions=["nested/companion.node"],
                precreate_dirs=["nested"],
                oracle_script='rm nested/companion.node',
                candidate_script='rm nested/companion.node',
            )
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)

    def test_nested_declared_input_unchanged_passes(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                input_name="nested/input.node",
                precreate_dirs=["nested"],
            )
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)

    def test_unsafe_work_directories_are_refused(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root)
            for unsafe in [harness.repo, harness.repo.parent, harness.repo / "child"]:
                result = harness.run(work_dir=unsafe)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("refusing unsafe work directory", result.stderr)

    def test_external_sibling_work_directory_is_allowed(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root)
            result = harness.run(work_dir=pathlib.Path(root) / "work")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)


if __name__ == "__main__":
    unittest.main()
