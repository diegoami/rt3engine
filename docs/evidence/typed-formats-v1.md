# Typed game-data formats (v1)

Claim level: **parse** (read side, structural). Established 2026-11-22,
milestone 2, issues
[#5](https://github.com/diegoami/rt3engine/issues/5) and
[#6](https://github.com/diegoami/rt3engine/issues/6). Implemented in
`rt3-kit::typed` (`crates/rt3-kit/src/typed.rs`); aggregate evidence in
[typed-tables-v1.json](typed-tables-v1.json).

All records are little-endian. Names are NUL-padded fixed-width ASCII
fields; the original authoring tools left `0xCC`/`0xCD` debug fill in
unused space, which readers tolerate after the terminator. Field semantics
beyond those named below are open; every layout was validated against all
shipped files with exact-length (EOF) checks.

## Layouts

### `CargoTypes/*.cty` — 41 files, 62 bytes each, version 1002

```text
i32 version; char name[20]; f32 price; f32 factor; u8 category;
u32 icon; char car_type[21]; i32 cargo_index
```

The loader (Ghidra `0x0041ede0`) uppercases `car_type`, special-cases
`Mail`/`Passengers`/`Troops`, and derives display pricing from `price`
through two era-dependent constants. Observed: price 1e4..2.35e5, factor
0.1..0.55, category 0..11, icon 0x708..0x776, index 1..42 (file order). Corrected
2026-12-23 (#379): a cargo's number in the game, in saves and in the freight cells is
its place among the file names in alphabetical order, from 1, not this index.

#### Cargo availability cutoff

Correction dated 2026-11-30. The u32 historically labeled `icon` at
file `+33` is used as a cargo availability cutoff. Across the 41
installed cargo files, the observed range is **1800–1990**. The public
`CargoType::icon` field exposes this value under its historical name.
This corrects the label and the earlier reported upper bound.

The loader reads the word into the temporary record at
`0x0041f08a..0x0041f091`. At `0x0041f15b..0x0041f162` it passes
that record into the cargo database's insertion slot
(`0x005c9980` → `0x00518900`). The copy at `0x00518961` carries the
word to cargo object `+0x21`. The predicate at `0x0041e220` compares
this word with scenario `+0x05` or `+0x0d`, selected by the flag at
scenario `+0x46c38`, and rejects values below the cutoff. The caller
at `0x0046b92e` passes scenario `+0x0d` to the calendar conversion at
`0x0051d3c0`, which multiplies the first u16 by 12 before incorporating
the month. Both scenario words contain 1829 in the two control saves
recorded at January 1829. The flag's gameplay meaning remains open.

The standalone behavior loader also uses this cutoff when resolving
cargo names. See [rule bounds](gmp-format-v1.md#behavior-rule-bounds).
With `RT3_HOME` set, run
`cargo test -p rt3-kit parses_every_shipped_typed_file` to verify the
exact distribution of the cutoff word.

— Implementer (zai-coding-plan/glm-5.3), with executable and corpus checks by Codex

### `BuildingTypes/*.bty` — 190 files, version 1004

```text
i32 version; char names[6][30]; u8 dim_w, dim_h, dim_t; u32 f[4]; u16 g[2];
blob w*h*t*t/2 bytes; (v>1000) u32 ×2; (v>1002) 12 × (u8 + u16 ×2);
(v>1003) char name[30]; u32; char tail[46]
```

Loader: Ghidra `0x00414490` (called per file by the `FindFirstFile` driver
`0x004196c0`); it special-cases `ServiceTower` and `Maintenance` and
allocates four `dim_w*dim_h*0x20` cell planes. Observed dims (6,6,48);
`g[2]` uses 0xFFFF sentinels. Added 2026-12-23 (#379): `f[2]` has a bit for each
of the six town styles that have the type, the last name is the crop planted
around eight farms, and the u32 after it is the size word
([industry-recipes-v1.md](industry-recipes-v1.md)).

### Building footprint grid

Measured 2026-12-02 for [#137](https://github.com/diegoami/rt3engine/issues/137)
(M9 gap G3). This is a measured layout, not a decoded one.
`BuildingType::grid` reads the cell blob at `0xCF` as
`dim_w × dim_h` tiles of `dim_t × dim_t` four-bit samples:
- tile after tile in file order, with tile `t` at tile row `t / dim_w` and
  tile column `t % dim_w`;
- within a tile, row after row;
- two samples per byte, the **high nibble first**.

With the observed dims every grid is 288 × 288. A record whose dims give
an odd sample count has no nibble for its last sample and gets no grid;
none ships.

**Nibble order.** The two orders give the same value sets and the same
rows, so the choice rests on spatial coherence. Read high nibble first,
the 190 grids have 15,201 value changes between horizontally adjacent
samples; low nibble first, 32,190. High-first has fewer in 145 types and
more in none; the other 45 tie, being empty or symmetric under the swap.
Vertical changes are equal under both orders. High-first also makes each
track lane below a single connected region. A wrong order makes
neighbouring samples alternate, and high-first is the order that does not.

Read this way:

- The non-zero value sets split the 190 types cleanly: 8 are empty (rulers,
  smoke), 161 use value 1 alone, `Port` alone uses 1, 2 and 3, and exactly
  20 use 1 and 4. Those 20 are the track-attached types: the 18 station
  types (Clpbrd, Kyoto, Persian, SoWest, Tudor and Victorian, each in three
  sizes), `ServiceTower` and `Maintenance`. `RadioStation` uses value 1
  alone.
- In each of the 20, the 4s form one connected lane along the columns,
  123 to 168 columns long and at most 38 rows deep, crossing every
  column-tile seam it spans.
- **Axis.** The lane runs along the columns, and the joined track pieces
  run along each building's local `X`
  ([rail-v1.md](rail-v1.md#station-buildings), *Station buildings*). So,
  under the assumed heading convention, columns follow local `X`. The
  direction of `X` along the columns is open.
- **Side.** The lane lies above the grid's centre row for every station
  and for `ServiceTower`, and below it for `Maintenance`, whose body of 1s
  straddles the lane. Every joined station and service tower has its
  track at local `+Z` and every maintenance building at local `−Z`.
  **Taking the grid's centre as the marker's origin**, rows therefore
  follow local `−Z`. That assumption is not established: per-type origin
  rows could fit the opposite direction.
- **Coverage.** The side comparison covers the 14 types joined in the
  shipped maps and the populated save, the save alone contributing two of
  them. The other six station types have grid observations only.

**Scale: open.** One unweighted point per joined type: the mean signed
local `Z` of its attached pieces' anchors, against `143.5 − lane row`. The
lane row is the midpoint of the first and last rows holding at least 90 %
of the widest row's 4s. A straight-line fit with an intercept over the 14
points gives 2.1931 units per sample, with a largest residual of 17.88
units, outliers included. Without the three named outliers it gives
2.1792 and 17.75. So no single affine map from the lane's row to the
piece anchor fits every type. How the lane relates to the track's
position, the model origin and the anchor stays open, and no scale is
claimed. Also open: the meaning of each value, the sign of local `X`, and
the loader's four cell planes.

With `RT3_HOME` set, run `cargo test -p rt3-kit typed`:
`check_footprint_grids`, in the install-backed typed check, pins the
nibble-order comparison, the value sets, the 20 types and their lanes, and
`reads_the_footprint_grid_tile_by_tile_high_nibble_first` covers the
layout through `BuildingType::parse` without fixtures, with unequal tile
counts.

### `BuildingTypes/*.bca` — 67 files, version 1010

```text
i32 version; char name[30]; fields...; u32 cost; ... u32 count @0x33
(unaligned); count × subrecord[188]; tail[169]
```

Header is 55 bytes; `size = 55 + count*188 + 169` holds for every file.
Subrecords carry cargo production/consumption rules (99 across the
installation; 35 only consume and hold the placeholder `{Demand Only}`, which
is no script). Parser: Ghidra `0x004120b0` (driver `0x00412fb0`). Correction
dated 2026-12-23: the field map of the header, the subrecord and the trailer,
open here before, is in [industry-recipes-v1.md](industry-recipes-v1.md).

### `EngineTypes/*.lco` — 66 files, 91 bytes each, version 2005

```text
i32 version; char name[30]; f32 speed, power, price, reliability; u8;
u32 ×7; u8 ×4; i32 a (clamped 0..8); i32 b (clamped 0..9)
```

Loader: Ghidra `0x00461f10` (with legacy `version < 2005` handling).
Values are era-ordered (Adler 1835: 31 mph / 8 power / $1.3k; 242.A1:
95 mph / 175 / $22k).

Known since #394: the first float is the top speed; the words at 63 and 75 are floats, the price and the
upkeep for a year; the word at 67 is the power (0 steam, 1 diesel, 2 electric); the bytes at
79 to 81 say North America, Europe, the rest of the world. In the `.car`
the words at 258 and 264 are the first and last year
([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)).

### `EngineTypes/*.car` — 145 files, 272 bytes each, version 1002

```text
i32 version; u32 flag; u32 string_id; char display[60]; char lco_ref[60];
char id[30]; char short[30]; char tail_name[60]; u32; u8; u8; u32; u8; u8;
u32; u32
```

The original record cited the loader at `0x0041d7c0` and attributed the
`.lco` reference to stored `flag == 1`. Correction dated 2026-12-01.
In the installed catalogue, all 66 `.car` files whose `lco_ref` matches
an installed `.lco` filename stem use stored kind 2. The other 79
`.car` records have no matching `.lco` reference. The typed catalogue
test checks both directions. `EngineTypes` also holds 48 further files
(`.cgo`, `.cct`, …).

### Text families

- `TreeTypes/TreeTypes.txt`: whitespace rows `name class density` (268
  data rows), `;` comments.
- `Other/AirplaneTypes.txt`: 7 whitespace rows under a `;` column header.
- `Language/RT3.lng`: `id text` lines (`;` comments; `\n` escapes a
  newline; 3,868 strings). One shipped line glues the id to its text
  (`1"Warning"`); ids parse as leading digits. The file is 8-bit text
  (Windows codepage), decoded lossily here.

### `Configuration/*.cfg`

- `engine.cfg` / `default_engine.cfg`: 980 bytes; header `0x41B`, then
  `width`, `height` (u32) and a fixed field map cross-checked against
  [rt3conf](https://github.com/MichaelMcDonnell/rt3conf) (MIT), which
  documents sound/music/voice volumes and the render toggles by
  byte-offset. Our parser exposes width/height and validates length.
- `game.cfg`: 1,169 bytes; leading u32 (`1065` observed) — its exact
  semantics are open (it is **not** the file length).

## Provenance

- Ghidra 12.2 project on the GOG `RT3.exe` (same copy as the PK4 record;
  loaders located via format-string cross-references, decompiled
  headless; scripts under `~/ghidra/scripts`, not committed).
- Byte-level validation of every shipped file of every family (exact EOF
  consumption where the layout implies it); aggregate counts in the JSON
  artifact.
- rt3conf (MIT) used as a cross-check for `engine.cfg` only; no code
  copied.

## Open

- Field semantics marked open above (`.bty` u32/u16 groups, `.lco` u32 block, `.car` tail ints, `game.cfg`
  leading u32).
- The 48 non-`.car`/`.lco` files in `EngineTypes` (`.cgo`, `.cct`).
- Legacy versions below those shipped (loaders contain ladders).

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
make evidence-check                 # includes typed-tables-v1.json
cargo test -p rt3-kit typed         # fixtures + install-backed check
cargo run -q -p rt3ctl -- typed list
```
