# Original save inventories (v1)

Claim level: **structural parse of three original version-9701 saves**, one
owner-supplied and two independently generated at controlled states.
Established 2026-11-24, milestone 4. Implemented as `rt3_kit::save` and
`rt3ctl save inspect --path <file> [--json]`.

## Fixture identity and read-only handling

- Supplied file: `Central west Pacific 1.gmc`, provided by the owner after the
  oracle-input investigation on issue #30.
- Size: 8,490,851 bytes.
- SHA-256: `3c11cbbdde844273c499086a8a4c23df9e1cfe9837910696fa13bf32d121d99b`.
- The working copy stays in the gitignored `review-tmp/saves/` area.
  `RT3_SAVE` names it for tests and evidence regeneration. Original bytes
  are never committed. CI self-skips the optional fixture when unset.

## Supplied-save structural inventory

The container reports version 9701 and satisfies every existing framed
parser: coarse terrain, per-cell/tile records, and sparse city, building,
company, player and event collections. Company/player framing is documented in
[gmp-actors-v1.md](gmp-actors-v1.md).

| Section | Offset | Records / dimensions |
|---|---:|---:|
| Coarse terrain | 35,804 | 257 rows × 385 columns; −12.0…1821.4 m |
| Tiles | 2,601,345 | 6,144 records; 0 dynamic entries |
| Buildings | 3,579,183 | 430 slots; 410 records |
| Companies | 4,063,347 | 5 capacity; 0 records |
| Players | 4,063,823 | 6 capacity; 4 records |
| Cities | 4,084,035 | 70 slots; 59 records |
| Events | 4,244,640 | 30 slots; 17 records |

The exact artifact, including all terminator offsets, is
[save-inventory-v1.json](save-inventory-v1.json). Its producer is
`rt3ctl save inspect --path "$RT3_SAVE" --json` and is checked by
`tools/evidence.sh` whenever `RT3_SAVE` is set.

## Source-map field

Both saves contain a NUL-terminated source-map basename at fixed file offset
`0x73d0`, inside the 51-byte region ending before the following display-label
field at `0x7403`:

- supplied save: `Go West!.gmp`;
- controlled save: `British Isles.gmp`, independently confirmed by the native
  scenario launch and subsequent original-game read-back.

The same offset is empty in the shipped British Isles `.gmp`, so this is a
save-populated field rather than coincidental scenario prose. The parser
accepts only a printable ASCII `.gmp` basename without path separators.
Both JSON artifacts expose it as `source_map`.

## Independently generated control save

Native Windows AutoHotkey automation started **British Isles**, dismissed the
briefing, created the default company **Great Republic**, and saved while the
game displayed **January 1829** and **$1,100K**. No track, train or economic
action followed company creation. The save dialog truncated the requested
long name; the resulting unique file is `rt3engine-bi-18290101-202.gms`.
This is an independently generated **`.gms`**, not the previously assumed
`.gmc` extension.

- Size: 10,285,120 bytes.
- SHA-256: `f892bc28ea1fb3bb1ff60f3ed443e82de7818d3fd7a7c26a93e974cfb69ac6bc`.
- Private working copy: `review-tmp/saves/rt3engine-bi-18290101-202.gms`;
  `RT3_CONTROL_SAVE` names it for tests and evidence regeneration.

| Section | Offset | Records / dimensions |
|---|---:|---:|
| Coarse terrain | 33,069 | 513 rows × 321 columns; 0.0…760.5 m |
| Tiles | 3,574,574 | 10,240 records; 0 dynamic entries |
| Buildings | 5,096,090 | 530 slots; 520 records |
| Companies | 5,710,149 | 5 capacity; 3 records |
| Players | 5,801,645 | 4 capacity; 3 records |
| Cities | 5,817,066 | 70 slots; 68 records |
| Events | 5,992,027 | 50 slots; 39 records |

The companies' founding-year fields are `[1830, 1830, 1829]`: the two
liquidated AI companies retain 1830, while Great Republic matches the controlled
January 1829 creation state.

The exact artifact is
[controlled-save-inventory-v1.json](controlled-save-inventory-v1.json), with
producer `rt3ctl save inspect --path "$RT3_CONTROL_SAVE" --json`.
The native save has been privately transferred and parsed. Original-game
read-back was verified on 2026-11-25 through the reviewed elevated disposable
launcher: **Single Player → Load Game → Start** returned to British Isles at
January 1829 with $1,100K.

## Second independent control and differential

A second fresh-scenario save, `rt3c-bi-1829-02.gms`, was generated independently
at the same recorded company start. It is 10,315,724 bytes with SHA-256
`225a98ff8939ae3b4ff5fb6f36cc4b730042017d83f379333d55d783ab0e75b6`.
`RT3_CONTROL_SAVE_2` names its private fixture. Both actors and founding years
match the first control; measured section and record differences are documented
in [controlled-save-diff-v1.md](controlled-save-diff-v1.md).

A copy of the game at `RT3_HOME` is not by itself sufficient to isolate native
writes: this RT3 installation uses GOG's registry `SAVEGAMEFOLDER`. Future
native runs must redirect and verify that setting before saving, keep the
original installation read-only, and restore its registry values immediately
after startup. No save bytes or original assets are committed.

## Shared parser checks

A dependency-free SHA-256 implementation identifies each fixture and has a
standard `abc` known-vector test. (Since 2026-12-24 the `sha2` crate, with the
same results: [decision 0009](../decisions/0009-sha2-in-rt3-kit.md).) Save parsing rejects other versions and any
missing proven section. Fixture regressions check file size, hash, source-map
basename, dimensions and every collection count above.

## Rail infrastructure sections (structural)

The same container carries stations, cars, trains, track and track lines. The
generic collection reader (`FUN_00518680`) walks the declared capacity, treats
a set mask bit as an absent slot, reads fixed records or per-record length
prefixed blobs, and may end with an opaque trailer between two tags.
`rt3-kit::rail` reads:

| Section | Outer / inner tag | Stored records | End tags / trailer |
|---|---|---|---|
| Stations | `0x332a` / `0x4a9d` | fixed 1,549 B | `0x4a3a` … `0x4a3b` |
| Cars | `0x332b` / `0x4a39` | 6-byte prefix + u16 length + blob | `0x4a3a` … `0x4a3b` |
| Trains | `0x32cd` / `0x5209` | fixed 469 or 473 B; level-1 payload `capacity × 12` when present | `0x520a` … `0x520b` |
| Track | `0x32cf` / `0x38a5` | 6-byte prefix + u16 length + blob | `0x38a6` … `0x38a7` |
| Track lines | `0x32d3` / `0x396d` | fixed 36 B (reader argument) | `0x396e` |

The supplied save and both controlled saves carry these sections with zero
records; the empty track section has a 4-byte trailer. A populated private
fixture (`RT3_TRACK_SAVE`, British Isles, SHA-256 `2a8f6e72…`) saved after one
month with Great Republic, a Bath–Gloucester line, one Planet 2-2-0 and four
cars parses as **3 stations, 4 cars, 1 train, 61 track records and 5 track
lines**, with trailers of 867, 718, 110 and 339 bytes.

The station section is `gpdStationDB`, so it holds station-like facilities,
not only passenger stations: the populated fixture's three records carry
distinct type-like values (3, 8 and 23) and the third is the trackside service
tower. The field's meaning is not proven.

Correction dated 2026-11-30. Values 3, 8 and 23 are attached track slots.
See [station database links](rail-v1.md#station-database-links) for the
reader, writer and fixture evidence.

See [the station trailer follow-up](rail-v1.md#station-trailer-framing)
for the measured station framing and capacity. The trailer data groups'
payload meanings remain open. The header's record-size word is 74 for
track lines while the stored record is 36 bytes, so `rt3-kit::fixed`
separates the header value from the stored size.

[Train destinations](rail-v1.md#train-destinations) documents the two
observed train record widths and the per-train trailer.
[Saved consists](rail-v1.md#saved-consists) documents the ordered car
chain and the catalogue type keys stored in the save.

## Optional calendar inspection

Follow-up dated 2026-11-30. Use `rt3ctl save inspect --path <save-file> --calendar` to display the
start date, current date, and stored minute counter. With `--json`,
the command includes a `calendar` object with `start`, `current` and
`minutes`. Dates use the readable form `YYYY-MM-DD HH:MM` in the
game's 28-day-month calendar.
[Tagged calendar layout](gmp-format-v1.md#scenario-calendar)

The calendar option checks the frame tags, both date records and
their derived bytes, and the current date's agreement with the minute
counter. A malformed calendar produces an error before any inventory
output. The default inspection invocation uses the v1 inventory
schema exercised by the evidence gate.

## Optional consist inspection

`rt3ctl save inspect --path <save-file> --consist` reports the
[saved vehicle chains](rail-v1.md#saved-consists). Text labels each
consist by its zero-based position in the active train records.
With `--json`, `consists` is an array in that same order, with
vehicles listed front to back. Each vehicle has a `car_slot`,
`type_id`, and `stored_type_slot`. The ID is the saved catalogue key.
Output replaces invalid UTF-8 bytes in the key with replacement
characters. The stored slot is the original numeric field.

A save with no active trains produces an empty array in JSON.
Invalid links, empty type keys and keys without a terminator cause
exit status 1 before the command prints inventory. The flag works with `--calendar` and uses only the save.
The default inventory keeps its v1 schema.

## Optional station name inspection

`rt3ctl save inspect --path <save-file> --station-names` lists each
[saved station name](rail-v1.md#saved-station-names) with its database
slot. JSON adds a `station_names` array of `station_slot` and `name`
pairs in active record order. The flag works alongside the calendar
and consist options. Output displays the saved name bytes as text,
using replacement characters for invalid UTF-8 bytes.

An empty station collection yields an empty array in JSON. Invalid
slots, empty names or missing terminators produce exit status 1
before an inventory is printed.

## Optional route inspection

`rt3ctl save inspect --path <save-file> --routes` shows the saved
routes in active train order and their destinations in route order.
The current destination is a zero-based index into that route.
JSON adds a `routes` array with `current_destination` and
`destinations` per route. Station entries carry `kind: "station"`,
`station_slot`, `name`, and `track_slot`. Track waypoints carry
`kind: "track"` and `track_slot`. An absent current index or
station attachment appears as JSON null. Text shows the same slots
and names. Invalid UTF-8 bytes in a name display as replacement characters.

An empty train collection produces an empty route list. Invalid
trailer framing or an unresolved reference produces exit status 1
before an inventory is printed. The other inspection flags can be
combined with this view.

## Open in the original inventory record

The [dated calendar follow-up](#optional-calendar-inspection) resolves
the tagged dates mentioned in the first item below.

- Save-specific date, economy and campaign fields; rail record fields, the
  trailer contents and the track geometry.
- Meanings of the retained terrain/tile/blob fields beyond the already
  documented structural layouts.
- Meanings of the measured company/player changed-byte offsets and other
  save-specific fields beyond the structural differential.
- Original save *writing* is not claimed.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
export RT3_SAVE="review-tmp/saves/Central west Pacific 1.gmc"
export RT3_CONTROL_SAVE="review-tmp/saves/rt3engine-bi-18290101-202.gms"
export RT3_CONTROL_SAVE_2="review-tmp/saves/rt3c-bi-1829-02.gms"
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo test -p rt3-kit save
cargo test -p rt3-kit rail
cargo run -q --release -p rt3ctl -- save inspect --path "$RT3_SAVE" --json
cargo run -q --release -p rt3ctl -- save inspect --path "$RT3_CONTROL_SAVE" --json
cargo run -q --release -p rt3ctl -- save diff --path-a "$RT3_CONTROL_SAVE" --path-b "$RT3_CONTROL_SAVE_2" --json
make evidence-check
```
