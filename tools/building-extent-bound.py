#!/usr/bin/env python3
"""Bounds the world size of a building footprint sample from the buildings the
original game placed (#137, M9 gap G3; docs/evidence/building-extent-bound-v1.md).

The original refuses to place a building that overlaps another (RT3.lng 190),
so no two buildings in a save overlap. Draw each marker's occupied samples
(value 1-3; the track lane, value 4, is not an obstacle) as a rectangle of
`s` world units per sample, centred on the marker, turned by its heading under
one of eight readings, and find the largest `s` at which no pair overlaps.

    python3 tools/building-extent-bound.py <rt3ctl> <installation> <save>...

Standard library only; reads the installation and the saves, writes nothing.
Needs a built `rt3ctl` (for `map buildings --json`). Not part of `make test`.
"""
import glob
import json
import math
import os
import subprocess
import sys

TILES, TILE = 6, 48  # the shipped .bty grid: 6 x 6 tiles of 48 x 48 samples
SIDE = TILES * TILE
BLOB_AT, BLOB_LEN = 0xCF, TILES * TILES * TILE * TILE // 2


def extents(installation):
    """Per type: first and last occupied row and column (value 1-3), in the
    288 x 288 grid read tile after tile, high nibble first (rt3-kit's order)."""
    result = {}
    for path in glob.glob(os.path.join(installation, "Data", "BuildingTypes", "*.bty")):
        blob = open(path, "rb").read()[BLOB_AT : BLOB_AT + BLOB_LEN]
        rows, cols = [], []
        sample = 0
        for byte in blob:
            for value in (byte >> 4, byte & 15):
                if value and value != 4:
                    tile, within = divmod(sample, TILE * TILE)
                    rows.append((tile // TILES) * TILE + within // TILE)
                    cols.append((tile % TILES) * TILE + within % TILE)
                sample += 1
        if rows:
            name = os.path.basename(path)[: -len(".bty")]
            result[name] = (min(rows), max(rows), min(cols), max(cols))
    return result


def rectangle(box):
    """Local x (columns) and z (rows run toward local -Z) bounds in samples,
    the grid's centre being the marker's origin."""
    r0, r1, c0, c1 = box
    half = SIDE / 2
    return (c0 - half, c1 + 1 - half, -(r1 + 1 - half), -(r0 - half))


def axes(turn):
    c, s = math.cos(turn), math.sin(turn)
    return (c, -s), (s, c)


def overlap(a, b, scale):
    """Separating-axis test of two turned rectangles at `scale` units/sample."""
    shapes = []
    for (px, pz), turn, (x0, x1, z0, z1) in (a, b):
        ax, az = axes(turn)
        shapes.append((px, pz, ax, az, x0 * scale, x1 * scale, z0 * scale, z1 * scale))
    for _, _, ax, az, *_ in shapes:
        for axis in (ax, az):
            spans = []
            for px, pz, bx, bz, x0, x1, z0, z1 in shapes:
                values = [
                    (px + x * bx[0] + z * bz[0]) * axis[0] + (pz + x * bx[1] + z * bz[1]) * axis[1]
                    for x in (x0, x1)
                    for z in (z0, z1)
                ]
                spans.append((min(values), max(values)))
            if spans[0][1] <= spans[1][0] or spans[1][1] <= spans[0][0]:
                return False
    return True


def first_overlap(a, b, top=8.0):
    """The smallest scale at which the pair overlaps; `top` if none up to it."""
    if not overlap(a, b, top):
        return top
    low, high = 0.0, top
    for _ in range(20):
        mid = (low + high) / 2
        if overlap(a, b, mid):
            high = mid
        else:
            low = mid
    return high


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    rt3ctl, installation, saves = sys.argv[1], sys.argv[2], sys.argv[3:]
    boxes = extents(installation)
    placed = []
    for save in saves:
        out = subprocess.run(
            [rt3ctl, "map", "buildings", save, "--json"], capture_output=True, text=True, check=True
        )
        markers = [m for m in json.loads(out.stdout)["building_markers"] if m["type"] in boxes]
        placed.append((save, markers))
    print(f"{len(boxes)} types with an occupied footprint; saves: {len(saves)}")
    for sense in (1, -1):
        for quarter in range(4):
            houses, everything = [], []
            for _, markers in placed:
                pos = [(m["position"][0], m["position"][2]) for m in markers]
                turns = [sense * m["heading"] + quarter * math.pi / 2 for m in markers]
                for i, mi in enumerate(markers):
                    for j in range(i + 1, len(markers)):
                        if abs(pos[i][0] - pos[j][0]) > 700 or abs(pos[i][1] - pos[j][1]) > 700:
                            continue
                        mj = markers[j]
                        value = first_overlap(
                            (pos[i], turns[i], rectangle(boxes[mi["type"]])),
                            (pos[j], turns[j], rectangle(boxes[mj["type"]])),
                        )
                        everything.append(value)
                        if "House" in mi["type"] and "House" in mj["type"]:
                            houses.append(value)
            print(
                f"turn {sense:+d}*heading + {quarter * 90:3d} deg: "
                f"pairs {len(everything)}, largest scale with no overlap: "
                f"all {min(everything):.3f}, houses {min(houses):.3f} units/sample"
            )


if __name__ == "__main__":
    main()
