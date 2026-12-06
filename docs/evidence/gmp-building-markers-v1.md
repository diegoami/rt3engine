# Placed-building markers: type, position and rotation (v1)

Claim level: **parse** (read side), with the position tie as the validation.
Established 2026-12-02 for [#62](https://github.com/diegoami/rt3engine/issues/62)
and [#8](https://github.com/diegoami/rt3engine/issues/8), as bounded headless
input to milestone 9 (placed objects need an orientation to be drawn, in any
rendering route). Implemented in `rt3-kit::buildings::read_markers`
(`crates/rt3-kit/src/buildings.rs`), reported by
`rt3ctl map buildings <map-or-save-file> [--json]`.

## Layout

The placed-building collection (`0x3315`/`0x36b1`) is followed by a tagged
stream that starts at the collection's first ending tag (`0x36b2`) and holds one
group per placed building, in record order. Tags are little-endian `u32`:

```text
0x36b2
per building:
  0x55f1  field field field        length-prefixed strings: type name (NUL
                                   included), empty, group name
  0x55f2  f32 x y z                position anchor, byte-identical to the base
                                   record at +482/+486/+490
          f32 rx ry rz             saved rotation (radians)
          u16 flags                0x0101 in every sample
  0x55f3
  0x5dc1  field field              type name, group name (NUL included)
          u8  flag                 0, or 1 in 10 shipped buildings
          u32 word, u32 word       meaning open (an id-like word, and 0xffffffff
                                   or a small integer)
  0x5dc2
```

The structure mirrors the city markers (`gmp-cities-v1.md`): same `0x55f1`–
`0x55f3` tags, the same position tie and the same six-float transform block.

## Validation

- The marker position must equal the base record's `+482..+494` bytes exactly;
  that ties each marker to its building and rejects any misalignment. The
  reader rejects any deviation, truncation, non-finite float or wrong tag.
- **All 18 non-empty shipped collections parse: 2,044 markers**, equal to the
  record counts (`reads_all_shipped_building_markers`). The populated save
  fixture (`RT3_TRACK_SAVE`) parses 515 of 515
  (`reads_the_building_markers_of_the_populated_save`).
- In all 2,044 markers: `flags` is `0x0101`; the X and Z rotations are exactly
  zero, so only a heading about Y is stored; the second outer field is empty;
  the nested strings repeat the outer type and group names. The group name
  equals the type name in 698 markers and otherwise names a family (for
  example `VictorianStations` for `VictorianStationLrg`).
- Y rotations are stored **unwrapped**: 1,409 of 2,044 have magnitude above one
  turn. Only the value modulo 2π carries a heading.
- 1,755 of 2,044 headings (86%) are exact multiples of π/2 (481 at 0, 439 at
  π/2, 457 at π, 378 at 3π/2); the remaining 289 are arbitrary angles.
- The collection holds houses, stations and industries together: 121 distinct
  type names in the shipped maps (for example `ServiceTower`,
  `SoWestHouse01`…, `TudorHouse01`…, `Church`, `FarmOrchard`, `Coalmine`,
  `Port`, `ClpbrdStationSml`, `VictorianStationLrg`).
- Negative cases: the synthetic test rejects every truncation, a moved
  position, a NaN rotation and a corrupted tag; breaking the final tag in the
  reader made it fail before it was restored.

## Open

- **The rotation's meaning is not corroborated.** The values are decoded and
  tied to their building, but which direction heading 0 faces, the sense of
  positive rotation relative to the map's row/column axes, and where a model's
  own origin sits are not verified. The city evidence reads the transform block
  as Z, X, then Y rotations; that is not independently confirmed for buildings.
  A controlled editor/oracle correlation, as done for city markers in #58, is
  the remaining step before a client draws orientation as fact. Its protocol
  and check are written ([c1-heading-protocol.md](c1-heading-protocol.md));
  the session has not been run.
- The `u16` flags, the nested `flag` byte and the two words after it.
- The footprint, mesh and size of each building type live in the typed building
  tables and the 3D model files (`.3dp`), neither of which is linked to these
  markers here.
- Track pieces and stations carry their own orientation fields (#62); this
  change does not decode them.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
export RT3_TRACK_SAVE=/path/to/populated/save
cargo test -p rt3-kit buildings
cargo test -p rt3ctl --test map_buildings
rt3ctl map buildings "$RT3_HOME/maps/Dutchlantis.gmp" --json
rt3ctl map buildings "$RT3_TRACK_SAVE"
```
