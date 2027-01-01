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
- no iterating use of a swapped public field name (pbc_twin, pbc_node_type)
  in any production file, including qualified receivers like mesh.pbc_twin
  (these fields are declared in meshew-io but used across crates, so the
  same-file binding scan cannot see them);
- no wall-clock or randomness source (RandomState, DefaultHasher, SystemTime,
  Instant, rand::, getrandom).

std::time::Duration and std::thread::sleep stay allowed: a fixed-duration sleep
reads no clock and introduces no scheduling order. Line comments are stripped
with full Rust string-literal awareness (normal, raw, byte, and char literals,
including multi-line strings): // inside a string does not start a comment.
The gate is fail-closed: exit 0 when clean, exit 1 with one file:line finding
per offending line. Tests are out of scope, mirroring the audit's production
scope.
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
# containers. Two binding shapes are recognised:
#   NAME: [&mut] [std::collections::] HashMap<...> / HashSet<...>
#   NAME [:=] [std::collections::] HashMap:: / HashSet::
_IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
_HASH_TYPE = r"(?:std::collections::)?(?:HashMap|HashSet)"
HASH_BINDING = re.compile(
    rf"\b({_IDENT})\s*"
    rf"(?:"
    rf":\s*(?:&\s*(?:mut\s+)?)?{_HASH_TYPE}\s*<"
    rf"|[:=]\s*{_HASH_TYPE}::"
    rf")"
)

# The method-name group shared by every iterating-use pattern.
_ITERATING_METHODS = r"(?:iter|iter_mut|keys|values|values_mut|drain|into_iter)"

WALL_CLOCK_OR_RANDOMNESS = [
    (r"\bRandomState\b", "RandomState"),
    (r"\bDefaultHasher\b", "DefaultHasher"),
    (r"\bSystemTime\b", "SystemTime"),
    (r"\bInstant\b", "Instant"),
    (r"\brand::", "rand::"),
    (r"\bgetrandom\b", "getrandom"),
]


def strip_comments(text):
    """Remove // line comments from Rust source text.

    Tracks normal, raw, byte, and char string literals so that // inside a
    literal does not start a comment. Newlines are preserved so that
    line numbers in the output match the input.
    """
    result = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        # Raw string: r"...", r#"..."#, br"...", br#"..."#
        if ch == 'r' and i + 1 < n and text[i + 1] in ('"', '#'):
            j = i + 1
            hashes = 0
            while j < n and text[j] == '#':
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                k = j + 1
                closed = False
                while k < n:
                    if text[k] == '"':
                        m = k + 1
                        count = 0
                        while m < n and text[m] == '#' and count < hashes:
                            count += 1
                            m += 1
                        if count == hashes:
                            i = m
                            closed = True
                            break
                    k += 1
                if not closed:
                    i = n
                continue
        # Byte string b"..." or normal string "..."
        if ch == '"' or (ch == 'b' and i + 1 < n and text[i + 1] == '"'):
            if ch == 'b':
                i += 1
            i += 1
            while i < n:
                if text[i] == '\\':
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        # Char literal: 'x' or '\escape'
        if ch == "'":
            if i + 2 < n and text[i + 1] != '\\' and text[i + 2] == "'":
                i += 3
                continue
            if i + 1 < n and text[i + 1] == '\\':
                j = i + 2
                while j < n and text[j] != "'" and text[j] != '\n':
                    j += 1
                if j < n and text[j] == "'":
                    i = j + 1
                    continue
        # Line comment: skip to newline, preserve the newline
        if ch == '/' and i + 1 < n and text[i + 1] == '/':
            while i < n and text[i] != '\n':
                i += 1
            continue
        result.append(ch)
        i += 1
    return ''.join(result)


def hash_binding_names(code):
    names = set()
    for match in HASH_BINDING.finditer(code):
        names.add(match.group(1))
    return names


def iterating_use(name, line):
    patterns = [
        rf"\b{name}\s*\.\s*{_ITERATING_METHODS}\s*\(",
        rf"\.extend\s*\(\s*&?\s*{name}\s*\)",
        rf"\bin\s+&?\s*(?:mut\s+)?{name}\b",
    ]
    for pattern in patterns:
        if re.search(pattern, line):
            return pattern
    return None


# Public struct fields swapped from ordered to unordered containers
# (issue #64 item 1). They are declared in meshew-io/src/mesh.rs but used
# from other crates, so the same-file binding scan cannot see them; their
# iterating uses are denied in every production file, including qualified
# receivers (mesh.pbc_twin).
SWAPPED_FIELD_NAMES = ["pbc_node_type", "pbc_twin"]


def swapped_field_iterating_use(name, line):
    patterns = [
        rf"\b{name}\s*\.\s*{_ITERATING_METHODS}\s*\(",
        rf"\.extend\s*\(\s*&?\s*(?:{_IDENT}\s*\.\s*)*{name}\s*\)",
        rf"\bin\s+&?\s*(?:mut\s+)?(?:{_IDENT}\s*\.\s*)*{name}\b",
    ]
    for pattern in patterns:
        if re.search(pattern, line):
            return pattern
    return None


def scan_file(path):
    findings = []
    text = path.read_text(encoding="utf-8")
    stripped_text = strip_comments(text)
    stripped_lines = stripped_text.splitlines()
    names = hash_binding_names(stripped_text)
    for line_number, line in enumerate(stripped_lines, 1):
        for name in sorted(names):
            if iterating_use(name, line):
                findings.append(f"{path}:{line_number}: iterating use of unordered container '{name}'")
        for name in SWAPPED_FIELD_NAMES:
            if swapped_field_iterating_use(name, line):
                findings.append(f"{path}:{line_number}: iterating use of swapped unordered field '{name}'")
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
