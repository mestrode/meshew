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
    def __init__(
        self,
        root,
        *,
        input_name="input.node",
        companions=(),
        precreate_dirs=(),
        oracle_script="exit 0",
        candidate_script="exit 0",
        second_case=False,
        output_relation=False,
    ):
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
        cases = [case]
        if second_case:
            second_source = fixtures_dir / "second.node"
            second_source.write_text("0 2 0\n")
            fixtures.append(
                {
                    "id": "f2",
                    "path": "fixtures/second.node",
                    "group": "synthetic",
                    "active": True,
                    "sha256": sha256_file(second_source),
                    "provenance": {"source": "runner regression"},
                }
            )
            second = dict(case)
            second["id"] = "case2"
            second["fixture"] = "f2"
            cases.append(second)
        manifest = {
            "toolchain": toolchain_versions(),
            "fixtures": fixtures,
            "cases": cases,
            "required_switches": [],
            "coverage_limitation": {"statement": "runner regression only"},
        }
        if output_relation:
            assert second_case
            manifest["output_relations"] = [
                {"id": "same-output", "cases": ["case1", "case2"]}
            ]
        self.manifest = self.repo / "tests" / "parity" / "manifest.json"
        self.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
        self.oracle = self.root / "oracle.sh"
        self.candidate = self.root / "candidate.sh"
        write_executable(self.oracle, "#!/bin/sh\n" + oracle_script + "\n")
        write_executable(self.candidate, "#!/bin/sh\n" + candidate_script + "\n")

    def run(self, work_dir=None, filters=()):
        work = pathlib.Path(work_dir or self.root / "work")
        command = [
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
        ]
        for value in filters:
            command.extend(["--filter", value])
        return subprocess.run(
            command,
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

    def test_output_relation_rejects_different_outputs(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                second_case=True,
                output_relation=True,
                oracle_script="cp $1 result.txt",
                candidate_script="cp $1 result.txt",
            )
            result = harness.run()
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("OUTPUT RELATION", result.stdout)

    def test_output_relation_accepts_identical_outputs(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(
                root,
                second_case=True,
                output_relation=True,
                oracle_script="echo same > result.txt",
                candidate_script="echo same > result.txt",
            )
            manifest = json.loads(harness.manifest.read_text())
            for case in manifest["cases"]:
                case["repeat"] = 2
            harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("PASS RELATION same-output", result.stdout)
            summary = json.loads((pathlib.Path(root) / "work" / "summary.json").read_text())
            self.assertEqual(summary["relation_count"], 1)
            self.assertEqual(summary["skipped_relations"], [])
            self.assertEqual(
                summary["relations"],
                [{"id": "same-output", "repetitions": 2, "failures": 0}],
            )

    def test_filtered_output_relation_is_reported_as_skipped(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root, second_case=True, output_relation=True)
            result = harness.run(filters=["case1"])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("SKIP RELATION same-output", result.stdout)
            summary = json.loads((pathlib.Path(root) / "work" / "summary.json").read_text())
            self.assertEqual(summary["relation_count"], 0)
            self.assertEqual(summary["skipped_relations"], ["same-output"])

    def test_output_relation_validation_errors(self):
        def duplicate_id(manifest):
            manifest["output_relations"].append(dict(manifest["output_relations"][0]))

        def same_case(manifest):
            manifest["output_relations"][0]["cases"] = ["case1", "case1"]

        def unknown_case(manifest):
            manifest["output_relations"][0]["cases"] = ["case1", "missing"]

        def unequal_repeats(manifest):
            manifest["cases"][1]["repeat"] = 2

        mutations = [
            ("duplicate id", duplicate_id, "duplicate output relation id"),
            ("same case", same_case, "must name two distinct cases"),
            ("unknown case", unknown_case, "unknown case missing"),
            ("unequal repeats", unequal_repeats, "must have equal repeat counts"),
        ]
        for name, mutate, expected in mutations:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as root:
                harness = RunnerHarness(root, second_case=True, output_relation=True)
                manifest = json.loads(harness.manifest.read_text())
                mutate(manifest)
                harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
                result = harness.run()
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertIn(expected, result.stderr)

    def test_default_repeat_runs_each_case_twice(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root)
            manifest = json.loads(harness.manifest.read_text())
            manifest["default_repeat"] = 2
            harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("case1 rep1:", result.stdout)
            self.assertIn("case1 rep2:", result.stdout)
            self.assertIn("ALL ACTIVE CASES MATCH", result.stdout)

    def test_case_repeat_overrides_default_repeat(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root)
            manifest = json.loads(harness.manifest.read_text())
            manifest["default_repeat"] = 2
            manifest["cases"][0]["repeat"] = 1
            harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("case1 rep1:", result.stdout)
            self.assertNotIn("case1 rep2:", result.stdout)

    def test_default_repeat_validation_rejects_invalid_values(self):
        for value in [0, -1, "2", 1.5, True]:
            with self.subTest(value=value), tempfile.TemporaryDirectory() as root:
                harness = RunnerHarness(root)
                manifest = json.loads(harness.manifest.read_text())
                manifest["default_repeat"] = value
                harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
                result = harness.run()
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertIn("invalid default_repeat", result.stderr)

    def test_relation_repeat_equality_uses_default_repeat(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root, second_case=True, output_relation=True)
            manifest = json.loads(harness.manifest.read_text())
            manifest["default_repeat"] = 2
            manifest["cases"][1]["repeat"] = 1
            harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
            result = harness.run()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("must have equal repeat counts", result.stderr)

    def test_metadata_records_default_repeat(self):
        with tempfile.TemporaryDirectory() as root:
            harness = RunnerHarness(root)
            manifest = json.loads(harness.manifest.read_text())
            manifest["default_repeat"] = 2
            harness.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
            result = harness.run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            metadata = json.loads((pathlib.Path(root) / "work" / "run-metadata.json").read_text())
            self.assertEqual(metadata["default_repeat"], 2)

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
