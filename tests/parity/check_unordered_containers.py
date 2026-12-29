# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Mechanical R5 gate for the production Rust sources.

The R5 audit (tests/parity/audit-r5-unordered-containers.md, issue #14) found
every HashMap/HashSet in production code membership- or lookup-only, all
output-feeding iteration over ordered containers, and no wall-clock or
randomness source reaching any output. Its reopen condition is "reopen R5 only
if an iterated unordered container is introduced". This gate enforces that
condition mechanically instead of relying on review discipline:

- no iterating use (.iter(), .iter_mut(), .keys(), .values(), .values_mut(),
  .drain(), .into_iter(), for-in, extend) of an identifier that the same file
  declares as HashMap or HashSet;
- no wall-clock or randomness source (RandomState, DefaultHasher, SystemTime,
  Instant, rand::, getrandom, thread::spawn).

std::time::Duration and std::thread::sleep stay allowed: a fixed-duration sleep
reads no clock and introduces no scheduling order. Line comments are
ignored. The gate is fail-closed: exit 0 when clean, exit 1 with one
file:line finding per offending line. Tests are out of scope, mirroring the
audit's production scope.
"""

import argparse
import pathlib
import re
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
PRODUCTION_DIRS = [
    "crates/meshew/src",
    "crates/meshew-io/src",
    "crates/meshew-cli/src",
    "crates/meshew-capi/src",
]

# Bindings, struct fields, function parameters and type aliases of unordered
# containers: NAME: [&mut] HashMap/<...> or NAME: HashMap::new()/NAME = ...::.
HASH_BINDING = re.compile(
    r"\b([A-Za-z_][A-Za-z0-9_]*)\s*"
    r"(?:"
    r":\s*(?:&\s*(?:mut\s+)?)?(?:std::collections::)?(?:HashMap|HashSet)\s*<"
    r"|[:=]\s*(?:std::collections::)?(?:HashMap|HashSet)::"
    r")"
)

WALL_CLOCK_OR_RANDOMNESS = [
    (r"\bRandomState\b", "RandomState"),
    (r"\bDefaultHasher\b", "DefaultHasher"),
    (r"\bSystemTime\b", "SystemTime"),
    (r"\bInstant\b", "Instant"),
    (r"\brand::", "rand::"),
    (r"\bgetrandom\b", "getrandom"),
    (r"\bthread::spawn\b", "thread::spawn"),
]


def strip_line_comment(line):
    # "https://" must survive; a plain // comment is dropped.
    return re.split(r"(?<!:)//", line, maxsplit=1)[0]


def hash_binding_names(code):
    names = set()
    for match in HASH_BINDING.finditer(code):
        names.add(match.group(1))
    return names


def iterating_use(name, line):
    patterns = [
        rf"\b{name}\s*\.\s*(?:iter|iter_mut|keys|values|values_mut|drain|into_iter)\s*\(",
        rf"\.extend\s*\(\s*&?\s*{name}\s*\)",
        rf"\bin\s+&?\s*(?:mut\s+)?{name}\b",
    ]
    for pattern in patterns:
        if re.search(pattern, line):
            return pattern
    return None


def scan_file(path):
    findings = []
    text = path.read_text(encoding="utf-8")
    stripped_lines = [strip_line_comment(line) for line in text.splitlines()]
    code = "\n".join(stripped_lines)
    names = hash_binding_names(code)
    for line_number, line in enumerate(stripped_lines, 1):
        for name in sorted(names):
            if iterating_use(name, line):
                findings.append(f"{path}:{line_number}: iterating use of unordered container '{name}'")
        for pattern, label in WALL_CLOCK_OR_RANDOMNESS:
            if re.search(pattern, line):
                findings.append(f"{path}:{line_number}: wall-clock or randomness source '{label}'")
    return findings


def scan_root(root):
    findings = []
    scanned = 0
    for relative in PRODUCTION_DIRS:
        directory = root / relative
        if not directory.is_dir():
            findings.append(f"missing production source directory: {directory}")
            continue
        for path in sorted(directory.rglob("*.rs")):
            scanned += 1
            findings.extend(scan_file(path))
    return findings, scanned


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=pathlib.Path, default=REPO_ROOT)
    args = parser.parse_args()
    findings, scanned = scan_root(args.root.resolve())
    for finding in findings:
        print(finding)
    if findings:
        print(f"unordered-container gate: {len(findings)} finding(s) in {scanned} file(s)")
        return 1
    print(f"unordered-container gate: clean ({scanned} files scanned)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
