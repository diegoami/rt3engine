# What the shipped placements say about a footprint sample's size (#137)

Status: measured on the owner's saves, 2026-12-08. A bound and a contradiction,
not a decode: the size of a sample in world units stays open
([m9-gaps.md](../m9-gaps.md), G3).

## Method

The original refuses to place a building that overlaps another (`RT3.lng`
190), so no two buildings in a save overlap. Take each marker's occupied
samples (values 1–3; the lane, value 4, is not an obstacle) as the bounding
rectangle of the grid read as in
[typed formats](typed-formats-v1.md#building-footprint-grid) (columns along
local X, rows along local −Z, the grid's centre at the marker). Draw it at
`s` world units per sample, turned by the marker's heading under one of eight
readings (`±heading` plus 0°, 90°, 180°, 270°). The largest `s` at which no
pair of buildings overlaps is an upper bound on the sample size under that
reading; a rectangle is larger than the occupied samples, so the bound is
conservative (the true limit is no lower).
`tools/building-extent-bound.py` runs it:

```sh
python3 tools/building-extent-bound.py target/debug/rt3ctl "$RT3_HOME" \
  "$RT3_TRACK_SAVE" "$RT3_CONTROL_SAVE" "$RT3_CONTROL_SAVE_2" "$RT3_SAVE"
```

## Result (four British Isles and Pacific saves, 988 pairs within 700 units)

| Reading | All buildings | Houses only |
|---|---:|---:|
| `+heading`, 0° | **2.300** | 2.760 |
| `+heading`, 90° | 2.123 | 2.400 |
| `+heading`, 180° | 1.969 | 2.905 |
| `+heading`, 270° | 1.797 | 2.400 |
| `−heading`, 0° | 2.135 | 2.905 |
| `−heading`, 90° | 1.968 | 2.400 |
| `−heading`, 180° | 2.044 | 2.300 |
| `−heading`, 270° | 2.253 | 2.400 |

Units per sample. Under every reading the sample is at most **about 1.8 to
2.3 world units**. The earlier per-type fit of track distance against the
lane's row gave about 2.19 units per sample
([G3](../m9-gaps.md#g3--per-type-footprint-extent)); the bound agrees with
it, and at 2.19 only two readings survive: `+heading` with no turn (the city
trace's sense, [c1-heading-protocol](c1-heading-protocol.md)) and `−heading`
turned by 270°. That is a weak constraint on the heading convention, not a
corroboration of C1: the rectangles overstate the footprints, and the readings
differ by a few per cent.

## The declared extents are contradicted

A session booted from a save declares a house footprint of 46 × 46 half units
(92 wide: one terrain cell, `engine::site::HOUSE_HALF`). In the four saves
**94 pairs of shipped houses stand closer than 92 units apart**, the nearest
at 37.9 units (two `VictorianHouse07` in `b1.gms`). Two congruent houses
cannot stand closer than twice their inradius, so those two are at most
about 38 wide in their shorter direction. At about 2.19 units per sample a `TudorHouse01` (20 × 16 occupied
samples) is about 44 × 35 units, a half extent of about 22 × 17: the
declared 46 is two to three times too wide, and a house drawn from it would
overlap its neighbours. The works are contradicted too, less often: 16 pairs
of shipped buildings that are neither houses nor stations stand closer than
the 184 units their declared 92 half extents make them wide, the nearest at
102.9 (a `RetailSml` and a `CommercialM02` in `b1.gms`).

## What this changed (2026-12-09)

The owner decided to replace the declared table with per-type extents from
the grid at a declared scale: `engine::site::Extents` reads
`Data/BuildingTypes`, `SAMPLE_UNITS = 92 / 48` (the 48-sample tile is one
terrain cell, a little under the 2.19 of the per-type fit, inside the 1.8 to
2.3 bound), each footprint a centred rectangle of the obstacle samples, still
tagged `declared`. A house is now about 38 × 31 units (it was 92 × 92) and
the largest works are bigger than before (the port is 274 × 213 half units).
That moves what `CrossesFootprint` refuses and what the client draws.

One check of the scale against the original's own track: in `b1.gms`, 2 of
the 61 saved track pieces had a corner inside a footprint of the old table
(the original laid track through a rectangle the table called solid); under
the grid extents none does. A saved station's own track stays clear (the
install-backed `the_booted_session_keeps_track_out_of_the_saves_buildings`).

It does not close #137: the sample's size, the grid's origin and axis
directions and the meaning of the values 2 and 3 remain open, and the
loader's consumers have not been read.
