# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Shared local/CI byte-parity runner for the active meshew CLI corpus."""

import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

VALID_GROUPS = {"upstream", "femm-qt", "generated", "synthetic", "negative"}
CHUNK = 1024 * 1024


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(CHUNK), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run_logged(command, cwd, log_path, env=None, timeout=None):
    with log_path.open("wb") as log:
        log.write((" ".join(str(part) for part in command) + "\n").encode())
        log.flush()
        try:
            result = subprocess.run(
                [str(part) for part in command],
                cwd=cwd,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=timeout,
                check=False,
            )
            return result.returncode
        except subprocess.TimeoutExpired:
            log.write(f"\ntimeout after {timeout} seconds\n".encode())
            return None


def safe_relative(value):
    path = pathlib.Path(value)
    if path.is_absolute() or ".." in path.parts or not path.parts:
        raise ValueError(f"unsafe relative path: {value!r}")
    return path


def disable_core_dumps():
    import resource

    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def status_from_returncode(returncode):
    if returncode < 0:
        return {"signal": -returncode}
    return {"exit": returncode}


def invoke(binary, args, cwd, log_stem, timeout):
    env = os.environ.copy()
    env["LC_ALL"] = "C"
    env["LANG"] = "C"
    stdout_path = cwd.parent / f"{log_stem}.stdout.log"
    stderr_path = cwd.parent / f"{log_stem}.stderr.log"
    start = time.monotonic()
    try:
        with stdout_path.open("wb") as stdout, stderr_path.open("wb") as stderr:
            result = subprocess.run(
                [str(binary), *args],
                cwd=cwd,
                env=env,
                stdout=stdout,
                stderr=stderr,
                timeout=timeout,
                check=False,
                preexec_fn=disable_core_dumps,
            )
        status = status_from_returncode(result.returncode)
    except subprocess.TimeoutExpired:
        status = {"timeout": timeout}
    elapsed = time.monotonic() - start
    return status, elapsed


def snapshot(root, excluded_files, excluded_dirs):
    result = {}
    excluded_files = {pathlib.PurePath(path) for path in excluded_files}
    excluded_dirs = {pathlib.PurePath(path) for path in excluded_dirs}
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        pure = pathlib.PurePath(relative)
        if pure in excluded_files:
            continue
        if any(pure == directory or directory in pure.parents for directory in excluded_dirs):
            continue
        key = relative.as_posix()
        if path.is_symlink():
            result[key] = {"kind": "symlink", "target": os.readlink(path)}
        elif path.is_dir():
            result[key] = {"kind": "directory"}
        elif path.is_file():
            result[key] = {
                "kind": "file",
                "size": path.stat().st_size,
                "sha256": sha256_file(path),
                "path": path,
            }
        else:
            result[key] = {"kind": "other"}
    return result


def snapshot_declared(root, names):
    result = {}
    for name in names:
        path = root / name
        if path.is_symlink():
            result[name] = {"kind": "symlink", "target": os.readlink(path)}
        elif path.is_dir():
            result[name] = {"kind": "directory"}
        elif path.is_file():
            result[name] = {
                "kind": "file",
                "size": path.stat().st_size,
                "sha256": sha256_file(path),
                "path": path,
            }
    return result


def changed_declared(before, after):
    changed = set()
    for name in before.keys() | after.keys():
        if before.get(name) != after.get(name):
            changed.add(name)
    return changed


def first_difference(left, right):
    offset = 0
    with left.open("rb") as a, right.open("rb") as b:
        while True:
            ca = a.read(CHUNK)
            cb = b.read(CHUNK)
            if ca == cb:
                if not ca:
                    return None
                offset += len(ca)
                continue
            for index, (ba, bb) in enumerate(zip(ca, cb)):
                if ba != bb:
                    return offset + index
            return offset + min(len(ca), len(cb))


def line_column(path, offset):
    line = 1
    last_newline = -1
    consumed = 0
    with path.open("rb") as handle:
        while consumed < offset:
            chunk = handle.read(min(CHUNK, offset - consumed))
            if not chunk:
                break
            count = chunk.count(b"\n")
            if count:
                line += count
                last_newline = consumed + chunk.rfind(b"\n")
            consumed += len(chunk)
    return line, offset - last_newline


def hex_context(path, offset):
    start = max(0, offset - 24)
    with path.open("rb") as handle:
        handle.seek(start)
        data = handle.read(72)
    return f"offset {start}: " + " ".join(f"{byte:02x}" for byte in data)


def file_comparison(name, expected, actual):
    left = expected.get("path")
    right = actual.get("path")
    if expected.get("kind") != actual.get("kind"):
        return f"filename {name}: kind {expected.get('kind')} versus {actual.get('kind')}"
    if expected.get("kind") != "file":
        if expected != actual:
            return f"filename {name}: metadata {expected} versus {actual}"
        return None
    if expected.get("size") == actual.get("size") and expected.get("sha256") == actual.get("sha256"):
        difference = first_difference(left, right)
        if difference is None:
            return None
    else:
        difference = first_difference(left, right)
    if difference is None:
        difference = min(expected["size"], actual["size"])
    line, column = line_column(left, difference)
    return (
        f"filename {name}: oracle size {expected['size']} sha256 {expected['sha256']}; "
        f"candidate size {actual['size']} sha256 {actual['sha256']}; "
        f"first differing byte offset {difference}, line {line}, column {column}; "
        f"oracle hex {hex_context(left, difference)}; candidate hex {hex_context(right, difference)}"
    )


def compare_trees(expected, actual):
    failures = []
    for name in sorted(expected.keys() - actual.keys()):
        failures.append(f"filename {name}: missing from candidate; oracle entry {expected[name]}")
    for name in sorted(actual.keys() - expected.keys()):
        failures.append(f"filename {name}: unexpected candidate entry {actual[name]}")
    for name in sorted(expected.keys() & actual.keys()):
        difference = file_comparison(name, expected[name], actual[name])
        if difference:
            failures.append(difference)
    return failures


def fixture_source(repo, work_dir, fixture):
    if "generator_command" in fixture:
        return work_dir / "generated" / safe_relative(fixture["path"])
    return repo / safe_relative(fixture["path"])


def validate_manifest(manifest):
    errors = []
    fixtures = manifest.get("fixtures", [])
    cases = manifest.get("cases", [])
    ids = [item.get("id") for item in fixtures]
    if len(ids) != len(set(ids)):
        errors.append("duplicate fixture id")
    case_ids = [item.get("id") for item in cases]
    if len(case_ids) != len(set(case_ids)):
        errors.append("duplicate case id")
    known = set(ids)
    used = set()
    covered = set()
    for fixture in fixtures:
        if fixture.get("group") not in VALID_GROUPS:
            errors.append(f"{fixture.get('id')}: invalid group {fixture.get('group')!r}")
        if not fixture.get("active", False):
            continue
        if not fixture.get("provenance") or not re.fullmatch(r"[0-9a-f]{64}", fixture.get("sha256", "")):
            errors.append(f"{fixture.get('id')}: missing provenance or SHA-256")
        if "generator_command" in fixture:
            expected = fixture.get("expected_generated_output_sha256", "")
            if expected != fixture.get("sha256"):
                errors.append(f"{fixture.get('id')}: generated-output hash fields disagree")
        license_file = fixture["provenance"].get("license_file") if fixture.get("provenance") else None
        if license_file and not fixture["provenance"].get("license_sha256"):
            errors.append(f"{fixture.get('id')}: license hash missing")
    default_repeat = manifest.get("default_repeat", 1)
    if not isinstance(default_repeat, int) or isinstance(default_repeat, bool) or default_repeat < 1:
        errors.append(f"invalid default_repeat: {default_repeat!r}")
        default_repeat = 1
    for case in cases:
        fixture = case.get("fixture")
        if fixture is not None:
            if fixture not in known:
                errors.append(f"{case.get('id')}: unknown fixture {fixture}")
            used.add(fixture)
        for companion in case.get("companions", []):
            if companion.get("fixture") not in known:
                errors.append(f"{case.get('id')}: unknown companion {companion.get('fixture')}")
            used.add(companion.get("fixture"))
        covered.update(case.get("covering_switches", []))
        if case.get("repeat", default_repeat) < 1 or case.get("timeout", 60) <= 0:
            errors.append(f"{case.get('id')}: invalid repeat or timeout")
    unused = known - used
    if unused:
        errors.append(f"active fixtures without a case: {sorted(unused)}")
    missing_switches = set(manifest.get("required_switches", [])) - covered
    if missing_switches:
        errors.append(f"required switches without coverage: {sorted(missing_switches)}")
    relations = manifest.get("output_relations", [])
    relation_ids = [item.get("id") for item in relations]
    if len(relation_ids) != len(set(relation_ids)):
        errors.append("duplicate output relation id")
    case_by_id = {item.get("id"): item for item in cases}
    for relation in relations:
        relation_id = relation.get("id")
        if not relation_id:
            errors.append("output relation missing id")
        linked = relation.get("cases", [])
        if len(linked) != 2 or len(set(linked)) != 2:
            errors.append(f"{relation_id}: output relation must name two distinct cases")
            continue
        for case_id in linked:
            if case_id not in case_by_id:
                errors.append(f"{relation_id}: unknown case {case_id}")
        if all(case_id in case_by_id for case_id in linked):
            repeats = {case_by_id[case_id].get("repeat", default_repeat) for case_id in linked}
            if len(repeats) != 1:
                errors.append(f"{relation_id}: related cases must have equal repeat counts")
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-dir", required=True, type=pathlib.Path)
    parser.add_argument("--manifest", type=pathlib.Path)
    parser.add_argument("--filter", action="append", default=[], help="case-id substring; repeatable, local debugging only")
    parser.add_argument("--oracle-binary", type=pathlib.Path)
    parser.add_argument("--candidate-binary", type=pathlib.Path)
    args = parser.parse_args()

    repo = pathlib.Path(__file__).resolve().parents[2]
    manifest_path = args.manifest or repo / "tests/parity/manifest.json"
    manifest_path = manifest_path.resolve()
    work_dir = args.work_dir.resolve()
    repo_resolved = repo.resolve()
    if (
        work_dir == pathlib.Path(work_dir.anchor)
        or work_dir == repo_resolved
        or repo_resolved in work_dir.parents
        or work_dir in repo_resolved.parents
    ):
        raise SystemExit("refusing unsafe work directory")
    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True)
    print(f"Retained work directory: {work_dir}", flush=True)

    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes)
    runner_path = pathlib.Path(__file__).resolve()
    metadata = {
        "manifest": str(manifest_path),
        "manifest_sha256": hashlib.sha256(manifest_bytes).hexdigest(),
        "runner": str(runner_path),
        "runner_sha256": sha256_file(runner_path),
        "python_version": sys.version,
        "platform": sys.platform,
        "container_digest": os.environ.get("PARITY_CONTAINER_DIGEST", "not supplied"),
        "container_image": os.environ.get("PARITY_CONTAINER_IMAGE", "not supplied"),
        "work_dir": str(work_dir),
        "default_repeat": manifest.get("default_repeat", 1),
    }
    errors = validate_manifest(manifest)
    required_python = tuple(int(part) for part in manifest["toolchain"]["python"].split("."))
    if sys.version_info[:3] != required_python:
        errors.append(f"Python {sys.version_info[:3]} does not match required {required_python}")
    if errors:
        for error in errors:
            print(f"PREFLIGHT ERROR: {error}", file=sys.stderr)
        return 2

    generated_dir = work_dir / "generated"
    generated_dir.mkdir()
    generator_logs = work_dir / "generator-logs"
    generator_logs.mkdir()
    executed = set()
    for fixture in manifest["fixtures"]:
        if not fixture.get("active", False) or "generator_command" not in fixture:
            continue
        command = [
            part.format(generated_dir=generated_dir, repo=repo)
            for part in fixture["generator_command"]
        ]
        key = tuple(command)
        if key in executed:
            continue
        executed.add(key)
        log_path = generator_logs / f"{len(executed):02d}.log"
        print(f"Generating: {' '.join(command)}", flush=True)
        returncode = run_logged(command, repo, log_path, timeout=180)
        if returncode != 0:
            errors.append(f"generator failed ({returncode}): {' '.join(command)}; log {log_path}")

    fixture_paths = {}
    for fixture in manifest["fixtures"]:
        if not fixture.get("active", False):
            continue
        path = fixture_source(repo, work_dir, fixture)
        fixture_paths[fixture["id"]] = path
        if not path.is_file():
            errors.append(f"{fixture['id']}: required fixture missing: {path}")
            continue
        actual_hash = sha256_file(path)
        if actual_hash != fixture["sha256"]:
            errors.append(f"{fixture['id']}: SHA-256 mismatch: expected {fixture['sha256']}, actual {actual_hash}")
        provenance = fixture["provenance"]
        if provenance.get("license_file"):
            license_path = repo / safe_relative(provenance["license_file"])
            if not license_path.is_file() or sha256_file(license_path) != provenance["license_sha256"]:
                errors.append(f"{fixture['id']}: license file missing or hash mismatch")
    if errors:
        for error in errors:
            print(f"PREFLIGHT ERROR: {error}", file=sys.stderr)
        return 2

    selected = [
        case for case in manifest["cases"]
        if not args.filter or any(value in case["id"] for value in args.filter)
    ]
    if not selected:
        print("PREFLIGHT ERROR: filter selected no cases", file=sys.stderr)
        return 2
    print(f"Selected {len(selected)} of {len(manifest['cases'])} cases", flush=True)

    toolchain = manifest["toolchain"]
    versions = {
        "gcc": subprocess.check_output(["g++", "-dumpfullversion"], text=True).strip(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "rustc_verbose": subprocess.check_output(["rustc", "--version", "--verbose"], text=True),
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
        "python": sys.version,
    }
    metadata["versions"] = versions
    if versions["gcc"] != toolchain["gcc"]:
        print(f"PREFLIGHT ERROR: GCC {versions['gcc']} does not match {toolchain['gcc']}", file=sys.stderr)
        return 2
    if not versions["rustc"].startswith(f"rustc {toolchain['rustc']} "):
        print(f"PREFLIGHT ERROR: rustc {versions['rustc']!r} does not match {toolchain['rustc']}", file=sys.stderr)
        return 2

    if args.oracle_binary:
        oracle = args.oracle_binary.resolve()
        metadata["oracle_build"] = "prebuilt binary supplied"
    else:
        oracle_build = work_dir / "oracle-build"
        oracle_build.mkdir()
        for name in ["tangle.cpp", "float256.cpp", "float256.h"]:
            shutil.copyfile(repo / "vendor/tangle" / name, oracle_build / name)
        command = manifest["oracle"]["build_command"]
        returncode = run_logged(command, oracle_build, work_dir / "oracle-build.log")
        if returncode != 0:
            print(f"Oracle build failed; see {work_dir / 'oracle-build.log'}", file=sys.stderr)
            return 2
        oracle = oracle_build / "tangle"
        metadata["oracle_build"] = {"command": command, "cwd": str(oracle_build)}
    if not oracle.is_file():
        print(f"Oracle binary missing: {oracle}", file=sys.stderr)
        return 2
    metadata["oracle_binary"] = str(oracle)
    metadata["oracle_sha256"] = sha256_file(oracle)

    if args.candidate_binary:
        candidate = args.candidate_binary.resolve()
        metadata["candidate_build"] = "prebuilt binary supplied"
    else:
        env = os.environ.copy()
        env["RUSTFLAGS"] = " ".join(manifest["candidate"]["rustflags"])
        env["CARGO_TARGET_DIR"] = str(repo / "target")
        env["LC_ALL"] = "C"
        command = manifest["candidate"]["build_command"]
        returncode = run_logged(command, repo, work_dir / "candidate-build.log", env=env, timeout=600)
        if returncode != 0:
            print(f"Candidate build failed; see {work_dir / 'candidate-build.log'}", file=sys.stderr)
            return 2
        candidate = repo / "target/release/meshew"
        metadata["candidate_build"] = {
            "command": command,
            "rustflags": manifest["candidate"]["rustflags"],
            "cargo_target_dir": str(repo / "target"),
        }
    if not candidate.is_file():
        print(f"Candidate binary missing: {candidate}", file=sys.stderr)
        return 2
    metadata["candidate_binary"] = str(candidate)
    metadata["candidate_sha256"] = sha256_file(candidate)
    metadata["selected_case_count"] = len(selected)
    metadata["active_fixture_count"] = len(fixture_paths)
    metadata["coverage_limitation"] = manifest["coverage_limitation"]
    (work_dir / "run-metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(json.dumps(metadata, indent=2), flush=True)

    failures = []
    results = []
    case_runs = {}
    total_start = time.monotonic()
    invocation_count = 0
    default_repeat = manifest.get("default_repeat", 1)
    for case_index, case in enumerate(selected, 1):
        case_start = time.monotonic()
        case_failures = []
        fixture = next((item for item in manifest["fixtures"] if item["id"] == case.get("fixture")), None)
        fixture_context = "none" if fixture is None else (
            f"{fixture['path']} group={fixture['group']} sha256={fixture['sha256']} "
            f"provenance={json.dumps(fixture['provenance'], sort_keys=True)}"
        )
        slug = re.sub(r"[^A-Za-z0-9_.-]+", "_", case["id"])
        case_dir = work_dir / "cases" / f"{case_index:04d}-{slug}"
        case_dir.mkdir(parents=True)
        reference = None
        repetitions = []
        for repetition in range(1, case.get("repeat", default_repeat) + 1):
            rep_dir = case_dir / f"rep{repetition}"
            oracle_dir = rep_dir / "oracle"
            candidate_dir = rep_dir / "candidate"
            oracle_dir.mkdir(parents=True)
            candidate_dir.mkdir(parents=True)
            excluded_files = set()
            excluded_dirs = {str(path) for path in case.get("precreate_dirs", [])}
            for directory in excluded_dirs:
                (oracle_dir / directory).mkdir(parents=True, exist_ok=True)
                (candidate_dir / directory).mkdir(parents=True, exist_ok=True)

            input_name = None
            if fixture is not None:
                input_name = case.get("input_name") or pathlib.Path(fixture["path"]).name
                safe_relative(input_name)
                excluded_files.add(input_name)
                for output_dir in [oracle_dir, candidate_dir]:
                    destination = output_dir / input_name
                    destination.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(fixture_paths[fixture["id"]], destination)
            for companion in case.get("companions", []):
                name = companion["name"]
                safe_relative(name)
                excluded_files.add(name)
                source = fixture_paths[companion["fixture"]]
                for output_dir in [oracle_dir, candidate_dir]:
                    destination = output_dir / name
                    destination.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(source, destination)
            declared_names = []
            if input_name is not None:
                declared_names.append(input_name)
            for companion in case.get("companions", []):
                declared_names.append(companion["name"])
            oracle_before_inputs = snapshot_declared(oracle_dir, declared_names)
            candidate_before_inputs = snapshot_declared(candidate_dir, declared_names)
            invoke_args = [part.format(input=input_name or "") for part in case["args"]]
            oracle_status, oracle_time = invoke(oracle, invoke_args, oracle_dir, "oracle", case["timeout"])
            candidate_status, candidate_time = invoke(candidate, invoke_args, candidate_dir, "candidate", case["timeout"])
            invocation_count += 2
            oracle_after_inputs = snapshot_declared(oracle_dir, declared_names)
            candidate_after_inputs = snapshot_declared(candidate_dir, declared_names)
            oracle_changed_inputs = changed_declared(oracle_before_inputs, oracle_after_inputs)
            candidate_changed_inputs = changed_declared(candidate_before_inputs, candidate_after_inputs)
            oracle_tree = snapshot(oracle_dir, excluded_files, excluded_dirs)
            candidate_tree = snapshot(candidate_dir, excluded_files, excluded_dirs)
            context = (
                f"case {case['id']} repetition {repetition}; fixture {fixture_context}; "
                f"options {json.dumps(invoke_args)}; expected {json.dumps(case['expected'], sort_keys=True)}; "
                f"oracle status {json.dumps(oracle_status, sort_keys=True)}; "
                f"candidate status {json.dumps(candidate_status, sort_keys=True)}"
            )
            if oracle_status != case["expected"]:
                case_failures.append(context + "; ORACLE STATUS DOES NOT MATCH MANIFEST")
            if candidate_status != oracle_status:
                case_failures.append(context + "; CANDIDATE STATUS DIFFERS")
            changed_names = oracle_changed_inputs | candidate_changed_inputs
            oracle_changed_tree = {
                name: oracle_after_inputs[name]
                for name in changed_names
                if name in oracle_after_inputs
            }
            candidate_changed_tree = {
                name: candidate_after_inputs[name]
                for name in changed_names
                if name in candidate_after_inputs
            }
            for difference in compare_trees(oracle_changed_tree, candidate_changed_tree):
                case_failures.append(context + "; CHANGED INPUT " + difference)
            if case.get("expect_empty_outputs") and oracle_tree:
                case_failures.append(context + f"; ORACLE REFUSAL OUTPUT NOT EMPTY: {sorted(oracle_tree)}")
            if case.get("expect_empty_outputs") and candidate_tree:
                case_failures.append(context + f"; CANDIDATE REFUSAL OUTPUT NOT EMPTY: {sorted(candidate_tree)}")
            for difference in compare_trees(oracle_tree, candidate_tree):
                case_failures.append(context + "; " + difference)
            current = (oracle_status, candidate_status, oracle_tree, candidate_tree)
            if reference is None:
                reference = current
            else:
                if oracle_status != reference[0] or candidate_status != reference[1]:
                    case_failures.append(context + "; REPEATED STATUS DIFFERS FROM FIRST REPETITION")
                for difference in compare_trees(reference[2], oracle_tree):
                    case_failures.append(context + "; ORACLE REPEAT DIFFERS: " + difference)
                for difference in compare_trees(reference[3], candidate_tree):
                    case_failures.append(context + "; CANDIDATE REPEAT DIFFERS: " + difference)
            repetitions.append(current)
            print(
                f"{case['id']} rep{repetition}: oracle={oracle_status} candidate={candidate_status} "
                f"times={oracle_time:.3f}/{candidate_time:.3f}s",
                flush=True,
            )
        case_runs[case["id"]] = repetitions
        elapsed = time.monotonic() - case_start
        results.append({"id": case["id"], "runtime_seconds": elapsed, "failures": len(case_failures)})
        if case_failures:
            failures.extend(case_failures)
            print(f"FAIL {case['id']} ({len(case_failures)} findings)", flush=True)
        else:
            print(f"PASS {case['id']} ({elapsed:.3f}s)", flush=True)

    relation_results = []
    skipped_relations = []
    selected_ids = {case["id"] for case in selected}
    for relation in manifest.get("output_relations", []):
        relation_id = relation["id"]
        left_id, right_id = relation["cases"]
        if left_id not in selected_ids or right_id not in selected_ids:
            skipped_relations.append(relation_id)
            print(f"SKIP RELATION {relation_id}: filter did not select both cases", flush=True)
            continue
        relation_failures = []
        left_runs = case_runs[left_id]
        right_runs = case_runs[right_id]
        for repetition, (left, right) in enumerate(zip(left_runs, right_runs, strict=True), 1):
            context = (
                f"OUTPUT RELATION {relation_id} repetition {repetition}; "
                f"cases {left_id} versus {right_id}"
            )
            if left[0] != right[0]:
                relation_failures.append(
                    context + "; ORACLE STATUS "
                    + json.dumps(left[0], sort_keys=True)
                    + " versus "
                    + json.dumps(right[0], sort_keys=True)
                )
            if left[1] != right[1]:
                relation_failures.append(
                    context + "; CANDIDATE STATUS "
                    + json.dumps(left[1], sort_keys=True)
                    + " versus "
                    + json.dumps(right[1], sort_keys=True)
                )
            for difference in compare_trees(left[2], right[2]):
                relation_failures.append(context + "; ORACLE TREE " + difference)
            for difference in compare_trees(left[3], right[3]):
                relation_failures.append(context + "; CANDIDATE TREE " + difference)
        relation_results.append({
            "id": relation_id,
            "repetitions": len(left_runs),
            "failures": len(relation_failures),
        })
        if relation_failures:
            failures.extend(relation_failures)
            print(f"FAIL RELATION {relation_id} ({len(relation_failures)} findings)", flush=True)
        else:
            print(f"PASS RELATION {relation_id}", flush=True)

    total_runtime = time.monotonic() - total_start
    summary = {
        "case_count": len(selected),
        "invocation_count": invocation_count,
        "relation_count": len(relation_results),
        "skipped_relations": skipped_relations,
        "relations": relation_results,
        "runtime_seconds": total_runtime,
        "failure_count": len(failures),
        "results": results,
        "failures": failures,
        "work_dir": str(work_dir),
        "coverage_limitation": manifest["coverage_limitation"],
    }
    (work_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"Cases: {len(selected)}; invocations: {invocation_count}; runtime: {total_runtime:.3f}s", flush=True)
    print(f"Relations: {len(relation_results)}; skipped: {len(skipped_relations)}", flush=True)
    print(f"Manifest SHA-256: {metadata['manifest_sha256']}", flush=True)
    print(f"Runner SHA-256: {metadata['runner_sha256']}", flush=True)
    print(f"Oracle SHA-256: {metadata['oracle_sha256']}", flush=True)
    print(f"Candidate SHA-256: {metadata['candidate_sha256']}", flush=True)
    print(f"Active-coverage limitation: {manifest['coverage_limitation']['statement']}", flush=True)
    print(f"Retained work directory: {work_dir}", flush=True)
    if failures:
        print(f"\nALL FAILURES ({len(failures)}):", flush=True)
        for failure in failures:
            print(failure, flush=True)
        return 1
    print("ALL ACTIVE CASES MATCH", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
