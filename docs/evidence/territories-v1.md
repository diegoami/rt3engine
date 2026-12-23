# Territories (v1)

Claim level: **structural parse, field names read from the executable, and
corpus checks**. Established 2026-12-23,
[#364](https://github.com/diegoami/rt3engine/issues/364). Implemented by
`rt3_kit::territories`; the per-company side is `rt3_kit::companies`
([company-finance-v1.md](company-finance-v1.md)). Addresses are the image's,
base `0x00400000`. Nothing was run in the original.

Each statement below is one of: **read** (from `RT3.exe`), **measured** (over
the 43 shipped maps or the saves held) or **inferred**.

## The records

`gpdTerritoryDB` is loaded by `0x00487cc0` (read). It is an ordinary sparse
collection ([gmp-collections-v1.md](gmp-collections-v1.md)): tags
`0x32d2 / 0x61a9`, header `0, 6, 10, 20`, records with a six-byte prefix and a
`u16` length, ending tags `0x61aa / 0x61ab`. Every map holds **24 records of
3,537 bytes** in slots 1 to 24, whether they are painted or not (measured).

| Offset | Type | Field | Basis |
|---:|---|---|---|
| `+0x00` | i32 | id, equal to the slot | `0x00487650`; measured |
| `+0x04` | 41 bytes | name, NUL-terminated | the next field starts at `+0x2d`; measured |
| `+0x2d` | i32 | restricted: a new company starts without access | `0x00428420`, `0x00426be0` |
| `+0x31` | i32 | the border is drawn (default 1) | `0x0044e270` |
| `+0x35` | i32 | the territory it is drawn as when it is not | `0x0044e270`, `0x00487780` |
| `+0x39` | i32 | access price, default 100,000 | `0x00487540`, `0x004879f0` |
| `+0x3d` | i32 | dry cells painted with it | `0x004881b0` |
| `+0x41` | i32 | dry cells of the territories drawn as it | `0x004881b0` |
| `+0x45`, `+0x1fd` | f32 | loads delivered here, this year and before | `0x00487820`, `0x00487690` |
| `+0x49`, `+0x201` | f32 | loads hauled from here | `0x00487880`, `0x00487690` |
| `+0x4d`, `+0x205` | f32 | revenue of the loads delivered here | `0x004878e0`, `0x00487690` |
| `+0x51`, `+0x209` | f32 | revenue of the loads hauled from here | `0x00487920`, `0x00487690` |
| `+0x55`, `+0x20d` | 53 f32 each | delivered here, per cargo | as above |
| `+0x129`, `+0x2e1` | 53 f32 each | hauled from here, per cargo | as above |
| `+0x3b5` | 614 i32 | effect table in percent; entries 51 to 54 (`+0x481`) are the four territory variables | `0x00436590`, `0x0042e580` |
| `+0xd51` | 7 i32 | track pieces: single, double, transition, electric, overpass, bridge, tunnel | `0x00487960`, `0x0042e580` |

The names of the counters are those of the event variables. `0x0042e580`
returns the value of event variable *n*. The table that names them starts at
`0x005f3e05`, 129 bytes an entry with the language string first: 2214 + *n* up
to variable 130, so 66 is string 2280, "YTD Loads To Terr. by Comp." (read).

## The map

One byte per game cell, in the terrain section. The loader `0x0044cfb0` reads,
after the terrain itself (read):

1. nine words, of which words 4 to 7 are the columns, the rows and four times
   each; then tags `0x2ee3` and `0x2ef4`;
2. one bit per quarter cell, then tags `0x2ef5` and `0x2ef6`;
3. **the cell bytes**, `columns × rows`, kept at the terrain object's
   `+0x2131`;
4. `(columns + 1) × (rows + 1)` corner bytes, then tag `0x2ee4`. The older
   tutorial maps do not store the corner bytes.

`byte >> 3` is the territory slot (`0x0044ad60`, `0x0047f170`). The low bits
are flags: bit 1 is set under ordinary track and bit 2 under a structure
(`0x0048bdb0`); bit 0 is set where a building is placed (`0x00415820`).

A position is mapped by truncating `x / 92` to the column and `z / 92` to the
row, the units of the city markers. **Row 0 is the southern edge.**

Measured over the 43 maps: all have the section; the grid is one less than the
terrain's stored columns and rows; no cell uses slot 0 or a slot above 24; 272
territories are painted, 128 of them restricted. For all 1,032 records the
stored `+0x3d` equals the count of cells with that slot and no shore class
([terrain-cell-state-v1.md](terrain-cell-state-v1.md)), which confirms the
layout, the row order and the slot shift together.

## Access

A company holds one byte per territory at record
`+0x1d9f + slot × 0x38d`: non-zero is access (`0x00424010`). (Read, unless
said otherwise.)

- **At the founding** the constructor `0x00428420` grants every territory
  except the restricted ones.
- **By purchase**, `0x004c6a00` sets the byte and takes the price from cash.
  It touches no income line, so a purchase lowers the book value by the price
  and leaves the year's profit as it was. The price is `+0x39` times the
  effects of entry `0x1c5`, rounded to 1,000 (`0x004879f0`). A territory is
  for sale only while it is restricted (`0x00426be0`).
- **By event**, effect 3 of `0x00431b20` writes the byte.
- **By takeover**, `0x00427e20` keeps the union of both companies' access.

The byte decides afterwards, not the territory's flag. Measured: the 37
shipped companies lack access 163 times, nine of them to a territory whose
flag now says open (*Germany* 8, *Tutorial 2* 1), so the flag was changed
after the founding.

In both British Isles saves the owner's Great Republic has access to
territories 1 and 5, which are restricted at 5,000,000, while its cash is the
full starting sum. What granted it (an event of the scenario, or the founding
dialog) is open.

## Texas Tea

Two territories are painted:

| Slot | Name | Restricted | Price | Dry cells |
|---:|---|---|---:|---:|
| 1 | United States | no | 100,000 | 191,819 |
| 2 | Mexico | **yes** | **1,000,000** | 71,758 |

| City | Column, row | Territory |
|---|---|---|
| Monterrey | 270.9, 45.9 | Mexico |
| Ciudad Juarea | 28.9, 331.5 | Mexico |
| McAllen | 336.8, 57.7 | United States |
| El Paso | 30.2, 352.8 | United States |
| Laredo | 292.2, 119.4 | United States |

Matamoros (366.8, 40.6) stands on a tongue of cells, four wide, painted United
States and surrounded by Mexico on three sides. It lies in the United States
as the original computes it, whatever the author meant.

The map holds no company. One founded here starts without Mexico, and pays
$1,000,000 for it unless an event says otherwise.

A load is counted on arrival, by the station of the train's previous stop and
the station it arrived at, per cargo and separately for each direction
(`0x004abf00`; [company-finance-v1.md](company-finance-v1.md#territory-accounts)). There is no counter for
"from A **to** B": a condition naming both needs two variables.

Other maps with a neighbour: *Germantown* has an open Canada; *Go West!* a
restricted Canada at 1,000,000; *Southern Pacific* and *Tex-Mex* a restricted
Mexico at 1,000,000.

## Open

- Who grants the player of the British Isles saves the restricted territories.
- The first bit array, the corner bytes' meaning, and the fields from `+0xd6d`
  on (25 words, cleared by the constructor).
- Whether a station straddling a border counts by its anchor alone. The
  counters read the anchor.
- The label of effect entry `0x1c5`.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
cargo test -p rt3-kit territories
cargo run --release -p rt3-kit --example finance_records -- --cities "$RT3_HOME/maps/Texas Tea.gmp"
sh tools/ghidra/headless.sh Decomp.java 0x00487cc0 0x00487540 0x004879f0 0x004881b0 0x0044cfb0 0x0044ad60
sh tools/ghidra/headless.sh Decomp.java 0x00424010 0x00428420 0x00426be0 0x004c6a00 0x00431b20 0x004abf00 0x0042e580
```
