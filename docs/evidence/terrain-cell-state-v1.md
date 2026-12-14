# The original's per-cell terrain state (Ghidra, #145 / G11)

Status: static reading of `RT3.exe`, 2026-12-14 (runner
`tools/ghidra/headless.sh`, [environment.md](../environment.md); addresses are
the image's, base `0x00400000`), with one corpus measurement on three shipped
maps. It answers part of G11 ([m9-gaps.md](../m9-gaps.md)): what the per-cell
arrays are and what rule the original uses to call a cell water. It does not
decode the per-tile 53-value records (the water *source*, below), tree
placement or ground-type names, and nothing was run in the original.

## The terrain object's arrays

`FUN_00532c80(this, cols, rows)` is the terrain constructor. It stores `cols`
at `+0x15d9`, `rows` at `+0x15d5` and the row stride `cols + 1` at `+0x15dd`,
and allocates, each over `(cols + 1) × (rows + 1)` cells:

| field | per cell | initial | what |
|---|---|---|---|
| `+0x1605` | 4 bytes | 0 | the heights (the decoded height grid) |
| `+0x1631…+0x163d` | four arrays of 1 byte | read from the file (`FUN_00448f60`, tags `0x9471`…`0x9472`) | the four **layer arrays** |
| `+0x1655` | 1 byte | 2 | a byte per cell, set to a value from `FUN_00532a30` when a cell is edited and to 0 on a water change |
| `+0x1659` | 1 byte | 1 | a second byte per cell |
| `+0x165d` | **3 bytes** | 0 | the **cell state word** (below) |

The cell index is `stride × y + x` with `x` along the columns, the same
terrain-cell coordinates the placement check uses
([bty-loader-v1.md](bty-loader-v1.md)).

## The four layer arrays

`FUN_0044a9a0` is a paint brush over the four arrays: for each of the four it
converts the byte to a fraction (`FUN_00449050`, byte to float), blends it
toward a target by the brush strength and writes it back (`FUN_004490a0`, float
to byte). Its modes: set to four given targets, random pick weighted by the
four, scale up to full (`× (1 + s)`, capped at 1) and scale down
(`× (1 − s)`). The shoreline code `FUN_0044e940` writes `0xff` into all four
at a cell it turns to water. So the four arrays are **independent layer
intensities of 0 to 255**, with 255 the untouched value, painted as a splat
(each layer its own opacity), not four weights that sum to a constant.

The corpus agrees. On `State of Germany`, `Poland` and `British Isles`, every
array reaches 255 and the commonest per-cell sum over the four is `1020`
(= 4 × 255): 35,310 of 264,196 cells, 9,229 of 144,900 and 90,270 of 165,508.
The arrays average 217 to 250 on cells whose height is 0 or NaN and 62 to 201
on land (the cell grid and the height grid share their first row and column
indices; the arrays have one more row and column).

## The cell state word

Three bytes per cell at `+0x165d`. The readers and writers in `0x448c20…0x448f30`,
`0x534e10…0x534f00` and `0x4499c0` give these fields:

| bits | meaning as read |
|---|---|
| byte 0, bits 0–2 (`& 7`) | a **shore class** 0 to 5; 0 is no water at all |
| byte 1, bit 1 (the `u16`'s bit 9) | a flag `FUN_00534e90` reads, which the water test below counts as water |
| byte 2, bit 4 (`0x10`) | a flag set by `FUN_00448d90`, read by `FUN_00448f30` |
| byte 2, bits 0–3 | a four-bit value (`FUN_00448df0` read, `FUN_00448e20` write) |

The shore class has these predicates, each a read of `byte 0 & 7`:

| function | true for classes |
|---|---|
| `FUN_00448f00` (any) | every non-zero value |
| `FUN_00534e10` | 1, 3, 4, 5 |
| `FUN_00534e50` | 1, 4 |
| `FUN_00534f00` | 3, 5 |
| `FUN_00534ec0` | 2, 4, 5 |

`FUN_00448c20` and `FUN_00448cb0` are the two edits that add a diagonal:
from class 2 they give 4 and 5 and from anything else 1 and 3, and they zero
the byte at `+0x1655` and ask the terrain to redraw (`FUN_00534270(x, y, 6)`).
The classes therefore look like a cell's quad cut by the water line along one
of its two diagonals, with class 2 a cell that is wet without a cut (an
inference; the names are not read).

## The original's water rule

`FUN_00449980(x, y)`, the water test of the track tool
([track-refusals-v1.md](track-refusals-v1.md)): a cell is water when
`byte 0 & 7 != 0`, or else when the bit-9 flag is set. `FUN_004499c0(x, y)`
is the version for a placement: the cell, then its eight neighbours (offset
tables at `0x624b28`, `0x624b48`) are tested by the same `& 7`, and a cell
on the map's outer ring counts a neighbour only if it lies inside the grid.

**This is a table lookup, not a height test.** The engine's declared rule is
height 0 or NaN at any corner of the triangle under the point
(`crates/engine/src/track.rs`, `is_water`). They agree where the table was
made from the heights, and differ where the shore classes cut a cell, or
where the table holds water the heights do not show.

## What stays open

- **Where the state word comes from on load.** The constructor zeroes it; it
  is not one of the four arrays read by `FUN_00448f60`. It may be derived
  from the heights, or from the per-tile records (the 53 optional values and
  fixed bytes of [gmp-terrain-v1.md](gmp-terrain-v1.md)); the loader that fills
  it was not found. Until it is, the corpus check "declared rule against the
  original's" cannot be run from the file alone.
- The bytes at `+0x1655` and `+0x1659`, the names of the four layers
  (ground types), and tree placement.

## Reproduce

```sh
cargo run -p rt3ctl --example terrain_layers -- "$RT3_HOME"/maps/*.gmp   # the layer statistics above
sh tools/ghidra/headless.sh Decomp.java 0x00532c80 0x00448f60 0x0044a9a0 0x00449980 0x004499c0
sh tools/ghidra/headless.sh Decomp.java 0x00448c20 0x00448cb0 0x00534e10 0x00534e50 0x00534e90 0x00534ec0 0x00534f00
sh tools/ghidra/headless.sh FieldRefs.java 0x165d 0x1631
```
