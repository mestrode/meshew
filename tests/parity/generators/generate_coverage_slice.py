# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode

"""Generate original meshew-owned synthetic coverage fixtures.

Usage: python3 generate_coverage_slice.py OUT_DIR
"""

import pathlib
import sys


def write_clean_sort_ties(out_dir):
    pts = ([(float(x), 0.0, 1) for x in range(6)]
           + [(5.0, float(y), 1) for y in range(1, 5)]
           + [(float(x), 4.0, 1) for x in range(4, -1, -1)]
           + [(0.0, float(y), 1) for y in range(3, 0, -1)])
    exact = pts[5]
    pts.insert(6, (exact[0], exact[1], 3))
    pts[5] = (exact[0], exact[1], 2)
    near = next(i for i, p in enumerate(pts) if p[:2] == (0.0, 4.0))
    pts[near] = (0.0, 4.0, 4)
    pts.insert(near + 1, (0.0, 4.0000000000000001, 5))
    lines = [f"{len(pts)} 2 0 1"]
    lines += [f"{i + 1} {x:.17g} {y:.17g} {m}" for i, (x, y, m) in enumerate(pts)]
    lines += [f"{len(pts)} 1"]
    lines += [f"{i + 1} {i + 1} {(i + 1) % len(pts) + 1} 1" for i in range(len(pts))]
    lines += ["0", "0", ""]
    (out_dir / "clean-sort-ties.poly").write_text(
        "\n".join(lines), encoding="utf-8", newline="\n"
    )


def write_age_pbc(out_dir, duplicate):
    c = 0.5
    s = 0.8660254037844386
    radii = [1.0, 2.0, 10.0, 20.0]
    pts = [(r, 0.0) for r in radii] + [(r * c, r * s) for r in radii]
    if duplicate:
        pts.append(pts[5])
    lines = ["[MinAngle] = 20", "[DoSmartMesh] = 0", "[ProblemType] = planar",
             "[Coordinates] = cartesian", "[PointProps] = 0", "[BdryProps] = 4"]
    for name, kind in [("ordinary", 0), ("inner-pbc", 5), ("outer-pbc", 5), ("gap", 7)]:
        lines += ["<BeginBdry>", f'<BdryName> = "{name}"', f"<BdryType> = {kind}",
                  "<InnerAngle> = 0", "<OuterAngle> = 0", "<EndBdry>"]
    lines += ["[BlockProps] = 0", "[CircuitProps] = 0", f"[NumPoints] = {len(pts)}"]
    lines += [f"{x:.17g}\t{y:.17g}\t0\t0" for x, y in pts]
    lines += ["[NumSegments] = 4", "0\t1\t-1\t2\t0\t0", "2\t3\t-1\t3\t0\t0",
              "4\t5\t-1\t2\t0\t0", "6\t7\t-1\t3\t0\t0", "[NumArcSegments] = 4"]
    lines += ["0\t4\t60\t60\t1\t0\t0", "1\t5\t60\t15\t4\t0\t0",
              "2\t6\t60\t15\t4\t0\t0", "3\t7\t60\t60\t1\t0\t0", "[NumHoles] = 0",
              "[NumBlockLabels] = 2"]
    for r, marker, area in [(1.5, 1, 5.0), (15.0, 2, 100.0)]:
        lines += [f"{r * 0.8660254037844386:.17g}\t{r * 0.5:.17g}\t{marker}\t{area}\t0\t0\t0\t1\t0", ""]
    name = "age-pbc-duplicate.fem" if duplicate else "age-pbc-base.fem"
    (out_dir / name).write_text(
        "\n".join(lines), encoding="utf-8", newline="\n"
    )


def write_coverage_slice(out_dir):
    write_clean_sort_ties(out_dir)
    write_age_pbc(out_dir, False)
    write_age_pbc(out_dir, True)


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: generate_coverage_slice.py OUT_DIR")
    out_dir = pathlib.Path(sys.argv[1])
    out_dir.mkdir(parents=True, exist_ok=True)
    write_coverage_slice(out_dir)


if __name__ == "__main__":
    main()
