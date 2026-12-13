# What the original does with a `.bty` footprint grid (Ghidra, #137)

Status: static reading of `RT3.exe`'s loader and its placement check,
2026-12-13, with the Ghidra project of the executable (the runner is
`tools/ghidra/headless.sh`, [environment.md](../environment.md)). Addresses are
the image's (base `0x00400000`). One link is inferred, not read; it is named
below. Nothing here changes the engine.

## The loader reduces the grid to four bit planes

`FUN_00414490` (`0x00414490`, the `.bty` record loader, whose field reads match
[typed formats](typed-formats-v1.md)) reads the cell blob (`w·h·t·t/2` bytes,
`t` = `dims.2` = 48) and then, for each of the `w × h` tiles, builds **four
bit planes**, `w·h·0x20` bytes each (256 bits, one bit per **cell**, per
tile), stored at record offsets `+0xCF`, `+0xD3`, `+0xD7` and `+0xDB`:

| plane | record offset | set when a sample in the cell has value | present flag |
|---|---|---|---|
| 0 | `+0xCF` | 1 | `+0x177` |
| 1 | `+0xD3` | 2 | `+0x17B` |
| 2 | `+0xD7` | 3 | `+0x17F` |
| 3 | `+0xDB` | 4 (the track lane) | `+0x183` |

A plane with no bit set is freed and its pointer cleared at the end of the
loader. A **cell is a 3 × 3 block of samples** (`t >> 4 = 3` nibble columns
read over three consecutive rows, whose bytes lie `t / 2 = 24` apart), and a
cell's bit is set if **any** of its nine samples has the plane's value (a
logical OR, not a majority). A tile is thus **16 × 16 cells**, walked as 4 × 4
blocks of 4 × 4 cells. The values are exactly 1–4: nibbles 5–15 set no bit
(the loader's switch has no case for them), which fits the corpus where only
1–4 occur.

## The placement check reads them on a finer grid than the terrain

`FUN_00416ec0` (`0x00416ec0`, called from `FUN_00418be0` in the place-building
command path) takes a building type id, a position `(x, z)` and a rotation
angle. It allocates four masks of `(max(w, h) · 4 + 2)²` bytes, so **four
"fine" cells per tile along each axis** (plus a margin of two), and then:

- multiplies the position by the constant `4.0` (the float at `0x005C8568`)
  to get a fine-cell coordinate;
- for each set bit of each plane, places the bit at its cell offset from the
  **grid's centre** (`w · 4 / 2` fine cells; the origin is the centre of the
  grid, as the engine's footprint rectangle assumes), turned by the rotation
  angle through a 360-entry sine/cosine table (`IDIV` by `0x168`, i.e. whole
  degrees), and divides by `4.0` (the double at `0x005C87B8`): **four cells to
  a fine cell**, so a tile is 16 cells or **4 fine cells** across;
- marks the fine cell's byte once (several bits fall on one fine cell), then
  tests it against the world: `>> 2` of a fine coordinate indexes the coarser
  grid (`FUN_00534e10`, `FUN_004499C0`), so **four fine cells make one coarse
  cell**.

The planes are visited in the order lane (4), 1, 2, 3 (`FUN_00416ec0`'s
`local_1070` 0–3), each with its own refusal branch (`FUN_00448af0` with the
modes 0, 2 and 3, and the terrain tests above). The meaning of the values is
not read here beyond that the lane is tested apart from the other three.

## What it says about the scale (and what it does not)

Chain, from the sample up: 3 samples = 1 cell; 4 cells = 1 fine cell; 4 fine
cells = 1 tile; a tile is 48 samples. If the coarse grid is the terrain grid (92
world units a cell, which the `>> 2` fold suggests) and the position argument
is in terrain cells (which the `× 4.0` suggests), then **a tile is one terrain
cell, 92 units, and a sample is 92 / 48 ≈ 1.917 units**: the declared scale of
[`engine::site::SAMPLE_UNITS`](../../crates/engine/src/site.rs), which the
placements bound ([building-extent-bound-v1.md](building-extent-bound-v1.md))
already allowed. The two readings the chain leans on are **inferences**: that
the coarse grid is the terrain grid, and that the position the callers pass
(`FUN_00418be0`, reached from `FUN_0040F6D0` and `FUN_0040EF10`) is in terrain
cells and not in the marker's raw units. Reading those callers closes it. The
**origin at the grid centre** is read, not inferred.

Not read here: the meaning of values 1, 2 and 3 beyond "separate planes with
separate refusals"; the sign of the rotation (the sine/cosine table's layout
and the angle's origin; the C1 session settles the heading from the original's
own drawing); the other consumers of the four planes (the field-offset scan
lists about 60 functions, most of which are other structures sharing the
offsets).

## Reproducing

```sh
sh tools/ghidra/headless.sh Decomp.java 0x00414490 0x00416ec0 0x00418be0
sh tools/ghidra/headless.sh ReadConst.java 0x005c8568 0x005c87b8
sh tools/ghidra/headless.sh Disasm.java 0x004171ba 90   # the per-bit coordinates
sh tools/ghidra/headless.sh Callers.java 0x00416ec0
sh tools/ghidra/headless.sh FieldRefs.java 0xcf 0xd3 0xd7 0xdb
```
