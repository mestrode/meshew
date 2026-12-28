# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Generate meshew-owned A5 synthetic parity fixtures.

Usage: python3 generate_synthetics.py KELVIN_ARCROUND_FEM OUT_DIR
"""

import pathlib
import sys


def section(lines, name):
    index = next(i for i, line in enumerate(lines) if line.startswith(f"[{name}]"))
    return index, int(lines[index].split("=")[1])


def derive_kelvin(source, out_dir):
    raw = source.read_bytes().decode("utf-8")
    newline = "\r\n" if "\r\n" in raw else "\n"
    lines = raw.split(newline)

    index, count = section(lines, "NumArcSegments")
    rows = [lines[index + 1 + k].split("\t") for k in range(count)]
    assert rows[0][:5] == ["1", "2", "90.00000000000001", "5", "1"]
    assert rows[3][:5] == ["6", "7", "89.99999999999999", "5", "1"]
    rows[0][2] = "90"
    rows[3][2] = "90"
    for k in range(count):
        lines[index + 1 + k] = "\t".join(rows[k])
    half = newline.join(lines)
    (out_dir / "kelvin_half.fem").write_bytes(half.encode("utf-8"))

    boundary_header, boundary_count = section(lines, "BdryProps")
    assert boundary_count == 4
    blocks = []
    cursor = boundary_header + 1
    for _ in range(boundary_count):
        assert lines[cursor].strip() == "<BeginBdry>"
        end = next(i for i in range(cursor + 1, len(lines)) if lines[i].strip() == "<EndBdry>")
        blocks.append(lines[cursor:end + 1])
        cursor = end + 1
    aux_index = next(i for i, block in enumerate(blocks) if any("AuxAxis" in line for line in block))
    assert aux_index == 3
    reordered = [blocks[3], blocks[0], blocks[1], blocks[2]]
    lines[boundary_header + 1:cursor] = [line for block in reordered for line in block]

    marker_map = {"0": "0", "1": "2", "2": "3", "3": "4", "4": "1"}
    for name, column in (("NumPoints", 2), ("NumSegments", 3), ("NumArcSegments", 4)):
        index, count = section(lines, name)
        for k in range(count):
            row = lines[index + 1 + k].split("\t")
            row[column] = marker_map[row[column]]
            lines[index + 1 + k] = "\t".join(row)
    auxfirst = newline.join(lines)
    (out_dir / "kelvin_half_auxfirst.fem").write_bytes(auxfirst.encode("utf-8"))


def write_focused(out_dir):
    (out_dir / "malformed.poly").write_bytes(b"not a poly\n")
    template = """[MinAngle] = 40
[NumPoints] = 3
{points}
[NumSegments] = 1
0 1 0.25 1 0 0
[NumArcSegments] = {arcs}
{arc_rows}[NumHoles] = 0
[NumBlockLabels] = 0
"""
    grammar_points = """  0x0p+0	0x0p+0	1	0	0.5
+0x1p+0	0	0	0	0
0	0x1p+0	2	0"""
    grammar_arcs = """1 2 0x1.ep+4 0x1.4p+3 2 0 0
"""
    (out_dir / "strtod-grammar.fem").write_text(
        template.format(points=grammar_points, arcs=1, arc_rows=grammar_arcs),
        encoding="utf-8",
        newline="\n",
    )
    special_points = """nan	0	1	0	0.5
inf	0	0	0	0
0	-inf	2	0"""
    (out_dir / "strtod-special.fem").write_text(
        template.format(points=special_points, arcs=0, arc_rows=""),
        encoding="utf-8",
        newline="\n",
    )
    (out_dir / "companion-square.node").write_text(
        """4 2 0 1
1 0 0 0
2 1 0 0
3 1 1 0
4 0 1 0
""",
        encoding="utf-8",
        newline="\n",
    )
    (out_dir / "companion-square.poly").write_text(
        """0 2 0 1
4 1
1 1 2 1
2 2 3 1
3 3 4 1
4 4 1 1
0
0
""",
        encoding="utf-8",
        newline="\n",
    )
    (out_dir / "zero-indexed.poly").write_text(
        """4 2 0 1
0 0 0 0
1 1 0 0
2 1 1 0
3 0 1 0
4 1
0 0 1 1
1 1 2 1
2 2 3 1
3 3 0 1
0
0
""",
        encoding="utf-8",
        newline="\n",
    )


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: generate_synthetics.py KELVIN_ARCROUND_FEM OUT_DIR")
    source = pathlib.Path(sys.argv[1])
    out_dir = pathlib.Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)
    derive_kelvin(source, out_dir)
    write_focused(out_dir)


if __name__ == "__main__":
    main()
