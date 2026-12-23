# The original's accessors of a track piece's four corner triples (Ghidra, #138)

Status: static reading of `RT3.exe`, 2026-12-13 (runner:
`tools/ghidra/headless.sh`, [environment.md](../environment.md); addresses are
the image's, base `0x00400000`). It answers part of G4
([m9-gaps.md](../m9-gaps.md)): what the piece's corner triples *mean*. It
does not settle curves, junctions or the `+68` sentinel (below).

**Correction (2026-12-23, #142):** `0x0048a790` is called with corners T1 and T3,
so it is the rise **along** the piece, the displayed grade, and not a difference
across an end edge ([track-laying-rules-v1.md](track-laying-rules-v1.md#grade)).

## The accessor and its users

`FUN_005394b0` copies the four triples at offsets `+0x14`, `+0x20`, `+0x2c`
and `+0x38` of a piece object (the in-memory form of the serialized corners at
`+20…+56`, [rail-v1.md](rail-v1.md)) into up to four caller-supplied
three-float buffers, skipping any null one. It has some 70 callers, all in
`0x489e90…0x4a2bff` and `0x529b50`: the track piece class. Read here are the
small ones, which turn the triples into the numbers the rest of the game
uses. Call the triples T1…T4 and their components `[0]`, `[1]`, `[2]`.

| function | what it computes | from |
|---|---|---|
| `FUN_0048b900` | the first end's anchor: `((T1[0] + T2[0]) / 2 / 92, (T1[2] + T2[2]) / 2 / 92)` | T1, T2 |
| `FUN_0048b950` | the second end's anchor, the same | T3, T4 |
| `FUN_0048b9a0` | the distance between those two anchors, in terrain cells (`FUN_0051db80` is the plain distance) | T1…T4 |
| `FUN_0048bc50` | **the grade angle**: `atan((meanY(T1,T2) − meanY(T3,T4)) / length)` (or the opposite sign, by its argument), `length` = distance between the two edge midpoints in components `[0]` and `[2]`; `0` if the length is `0` | T1…T4 |
| `FUN_0048bb40`, `FUN_0048ba40` | the piece's **heading** about the vertical: `atan((T1[2] − T4[2]) / (T1[0] − T4[0]))`, quarter-turn and half-turn adjusted, folded into `[0, 2π)`; `FUN_0048ba40` without the offset | T1, T4 |
| `FUN_0048a790` | an end edge's cross difference: `(T2[1] − T1[1]) × 0.0050928`, absolute value when asked | T1, T2 |

`FUN_005a1270` is the `atan` (a one-argument `fpatan`); the constants are read
from the image (`2.0`, `92.0`, `0.0050928`, `π`, `2π`).

## What it settles

1. **Axes.** Component `[1]` is the **elevation** and components `[0]` and `[2]`
   are the horizontal plane. That is the reading the corpus assumed
   ([track-limits-corpus-v1.md](track-limits-corpus-v1.md)); now it is the
   original's own.
2. **Corner order.** The corners are the quad in perimeter order, **T1 and T2
   one end edge, T3 and T4 the other**, with T1 and T4 on the same long side
   (the heading comes from T1 to T4; the anchors are the midpoints of T1–T2
   and T3–T4). This is the pairing `track_limits.rs` already uses.
3. **Units.** The anchors are divided by `92.0` to give terrain-cell
   coordinates, so the corner units are the world units of 92 to a cell, the
   same unit the placement check uses ([bty-loader-v1.md](bty-loader-v1.md)).
   Elevation and the horizontal axes share the unit: the grade is their ratio
   with no scale between them.
4. **Grade.** The original's piece grade is the rise between the *mean
   elevations of the two end edges* over the distance between the *edge
   midpoints*: what `crates/rt3ctl/examples/track_limits.rs` computes. The
   corpus figures are the original's own measure (as a tangent; the game
   keeps the angle).
5. **Orientation.** A piece's heading is **derived** from its corners, not
   stored in a separate field (at least by the code that reads it here).
   The "any separate orientation field" item of G4 is answered for this
   accessor: none is needed to draw or turn the piece.

## What stays open

Curves (the same four triples serve a curved piece or a chain of straight
quads: not told by these accessors); junction routing; the `-131072` sentinel
at `+68`; the other 60-odd users, which read the same triples for placement,
hit tests and drawing; and `FUN_0048a790`'s scale `0.0050928` (an elevation
difference across an end edge, plausibly the banking, not identified).

## Reproduce

```sh
sh tools/ghidra/headless.sh Callers.java 0x005394b0
sh tools/ghidra/headless.sh Decomp.java 0x005394b0 0x0048bc50 0x0048bb40 0x0048b900 0x0048a790
sh tools/ghidra/headless.sh ReadConst.java 0x005c878c 0x005c8700 0x005cfd88 0x005c96b8
```
