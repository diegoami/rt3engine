# GMP city collections (v1)

Claim level: **structural parse and raw label extraction for all 43
shipped maps**. Established 2026-11-24, milestone 3b, issue
[#8](https://github.com/diegoami/rt3engine/issues/8). Implemented as
`rt3_kit::cities`; per-map summaries are the `cities` objects in
[terrain-scan-v1.json](terrain-scan-v1.json). The
[2026-11-30 correction](#per-city-marker-stream-correction) extends the
record with the per-city marker and coordinate evidence.

## Provenance

Main map loader `RT3.exe 0x00443a50` seeks `0x332d` at `0x0044483d` and
calls `0x00421510` at `0x00444887`. The matching save-side label is
`gpdCityDB`. The collection reader seeks `0x5209`, invokes the generic
collection reader `0x00518680`, seeks `0x520a`, performs per-entry
virtual reads, and finally seeks `0x520b`. This evidence establishes
the city collection, not every field's gameplay meaning.

## Proven collection layout

All 43 maps use the same fixed collection area:

```text
u32 0x332d
u32 0x5209
u32 0, 6, 10, 20
u32 capacity
u32 active
u32 0
u32 level[4][3] = (1,0,0), (0,0,0), (0,0,0), (0,0,0)
u8 absent[ceil(capacity/8)]
repeat capacity slots, skipping absent bits:
    u8 prefix[6]
    u16 blob_bytes = 905
    u8 blob[905]
u32 0x520a
```

`cities::read` checks the full header, level triples, sparse slot count,
every blob length and the exact terminator. Capacity is bounded; record
and blob storage use fallible reservations, and an active-count guard
prevents growth beyond the declared records. Direct regressions cover
strict truncations, mismatched active counts, invalid blob lengths and
the terminator. Every shipped collection matches: **4,130
slots, 3,726 active records**. Ireland has 90 slots and 76 records;
British Isles has 70 and 68. Every active blob is exactly 905 bytes.

## Raw labels

Each blob has a 48-byte label field at offset 854. `CityRecord` retains
the complete blob and exposes this field as raw bytes. Known labels
include Dublin in Ireland and Manchester in British Isles.

Three shipped labels have leading control bytes: Louisville in
Germantown, plus South Bend and Louisville in Mississippi Valley. The
parser does not silently trim or normalize them. A regression checks
this exact count as well as Dublin, Manchester, all map totals and every
blob size.

## Per-city marker stream correction

Correction dated 2026-11-30. The original open item below named an
unparsed region between `0x520a` and `0x520b`. A forward walk identifies
one marker and one nested collection for each active city. The marker
starts at `0x55f1` and ends at `0x55f3`. The stream is byte-packed, so the
first word-aligned survey undercounted its tags. [#58](https://github.com/diegoami/rt3engine/issues/58)

### Provenance

- The city DB reader `RT3.exe 0x00421510` ends the fixed collection at
  `0x520a` and dispatches once per active city through vtable slot `+0x40`.
- The city wrapper's vtable at `0x005c9a28` resolves `+0x40` to `0x0041f5c0`
  and `+0x48` to `0x00455870`.
- `0x0041f5c0` calls the marker reader `0x00455fc0`, then initializes and
  reads a nested fixed collection with `0x00518b90` and `0x00518680` — the
  generic collection reader the city collection itself uses.
- `0x00455fc0` parses the `0x55f2` payload through slot `+0x48`, that is
  `0x00455870`, which reads six consecutive four-byte values.

### Measured framing

Method: a read-only sweep of the 43 installed maps, walking forward from
each city collection's `0x520a` end tag. One marker group per active city:

```text
u32 0x520a
repeat once per active city:
    u32 0x55f1
    3 × (u8 length + bytes)      observed lengths below 0x80
    u32 0x55f2
    26 payload bytes: 6 × finite f32 + u16 1
    u32 0x55f3
    u32 1, 34, 2, 2
    u32 nested capacity, nested active, 0
    u32 level[4][3] = (1,0,0), (0,0,0), (0,0,0), (0,0,0)
    u8 absent[(nested capacity + 8) >> 3]
    34 × nested active record bytes
u32 0x520b
```

Across the 43 maps: **3,726 marker groups** — exactly one per active city,
matching every map's city active count — and **26,865 nested records**, with
nested capacities from 2 to 90. The walk lands on `0x520b` exactly in every
map. The clear bits of the absence mask over the declared nested capacity
equal the nested active count. In 114 groups the capacity is divisible by
eight, which exercises the extra byte in `(capacity + 8) >> 3`. The first
length-prefixed field is nine ASCII bytes beginning `Marker` in every
group. The other two fields are empty.

### City coordinate cross-check

The first three f32 values after `0x55f2` are byte-identical to the group
at `+482/+486/+490` in the corresponding 905-byte city blob in all
3,726 records. The reader passes these three values to `0x0052e8b0`,
which stores them in consecutive object fields. This identifies a
position anchor in both serialized views. The latter three f32 values
are zero in every group and go to `0x00530720`. Axis calibration,
population, and the remaining marker fields remain open. The dated
[nested-record follow-up](#nested-record-names-and-tail-floats) below
identifies both nested fields and traces their use. [#8](https://github.com/diegoami/rt3engine/issues/8)

### Reproduce the correction

Set `RT3_HOME` to the original installation and run from the checkout.

```sh
cargo test -p rt3-kit cities::tests -- --nocapture
objdump -d --no-show-raw-insn --start-address=0x41f5c0 --stop-address=0x41f648 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x455870 --stop-address=0x455923 "$RT3_HOME/RT3.exe"
```

`reads_all_shipped_city_marker_streams` checks a marker and nested collection
for each active record and verifies the coordinate group before consuming
the payload. It asserts totals of 3,726 marker groups and 26,865 nested
records and stops exactly at the city section's closing tag in every map.

— Implementer (zai-coding-plan/glm-5.3), with coordinate verification by Codex

## Nested record names and tail floats

Follow-up dated 2026-11-30. This extends the marker correction with the
contents of the nested records between `0x520a` and `0x520b`. See the
[original open list](#open-in-the-original-city-collection-record).

Each of the 26,865 nested 34-byte records holds a nonempty NUL-terminated
ASCII name in its first 30 bytes and a finite little-endian f32 in the final
four, observed in 0.01..=1.0 across the corpus. Comparing the names
case-insensitively with the 30-byte names at `+4` in the installed
`.bca` headers matches 26,260 records. The other 605 use 20 distinct keys.
Their provenance and the original generation rules remain open.

### Provenance

- `RT3.exe 0x0041fac0` reads a nested entry from the city wrapper's `+0x37f`
  collection, copies the name byte-by-byte up to its NUL, and returns the
  four-byte value at `+0x1e` through an output pointer.
- The city routine calls the lookup `0x00412b70` on the name with
  `this = [0x0062b268]` (for example at `0x00420463`). The initializer stores
  the result of `0x004131f0` in `0x0062b268`, and `0x004131f0` invokes the
  `.bca` loading driver `0x00412fb0`; the lookup itself iterates the DB and
  compares names — the original executable's counterpart of the `.bca`
  cross-check above.
- At `0x00423aeb` the city routine retrieves both fields. When the mode at
  `0x00423af0` is greater than 1, `0x00423afe` draws through `0x00518be0`
  with an upper argument of 1000 and `0x00423b13` divides by the PE constant
  1000.0 (the f64 at `0x5c87f8`); the getter's float is compared with the
  normalized draw before the behavior lookup at `0x00423b35`. This identifies
  the threshold used by that branch. The role of each caller mode remains open.

### Reproduce the follow-up

Set `RT3_HOME` to the original installation and run from the checkout.

```sh
cargo test -p rt3-kit cities::tests -- --nocapture
objdump -d --no-show-raw-insn --start-address=0x41fac0 --stop-address=0x41fb00 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x423aeb --stop-address=0x423b40 "$RT3_HOME/RT3.exe"
```

`reads_all_shipped_city_marker_streams` now inspects every nested record —
nonempty NUL-terminated ASCII name and finite f32 within 0.01..=1.0 — and
cross-checks the normalized names against the `.bca` header names parsed by
`BuildingBehavior::parse`, asserting 26,260 matches, 605 unmatched records
and 20 distinct unmatched keys out of 26,865.

— Implementer (zai-coding-plan/glm-5.3), with corpus-check refinement by Codex

## Open in the original city collection record

The 2026-11-30 [marker correction](#per-city-marker-stream-correction) and
[nested-record follow-up](#nested-record-names-and-tail-floats) update the
status of the second and third items below.

- Meanings of the six prefix bytes and other blob fields.
- Per-entry virtual-read data between `0x520a` and `0x520b`.
- City coordinates, population, industries and relationships to other
  map object collections.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
cargo test -p rt3-kit cities
cargo run -q --release -p rt3ctl -- map terrain --all --json
make evidence-check
```
