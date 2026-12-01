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

The [2026-12-01 correction](#marker-transform-and-flag-bytes) below
corrects the setter call attribution in this cross-check.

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
The [numbered behavior follow-up](#numbered-behavior-names) below traces
the generator for the names that this comparison left unmatched.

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

## Numbered behavior names

Follow-up dated 2026-11-30. The 605 literal misses fall into the numbered
families below. All 20 distinct names fit the executable's generated
name range of 00–11 for each family. [#8](https://github.com/diegoami/rt3engine/issues/8)

| Family | Observed suffixes | Records |
| --- | --- | ---: |
| Port | 00–08 and 11 | 269 |
| Warehouse | 00–09 | 336 |

In the `.bca` loader `0x004120b0`, the prefix branches at
`0x00412448..0x004124ca` put the base name in a stack buffer. The loader
uses that buffer to search the table at `0x005ed338` and stores the
resulting classification index at behavior `+0x798`. The stored name
at behavior `+4` remains the lookup key.

After the file loop, the directory loader `0x00412fb0` calls
`0x00412d70` at `0x00413068`. This routine returns early when
`0x006cec78` is null. Its outer loop has two passes, each iterating 12
slots with stride `0x4e1` and limit `0x3a8c`. It finds or allocates a
behavior entry and formats its name at `+4`. At `0x00412f3b` the
entry's `+0xba` flag selects `Warehouse%02d` (`0x005c93d8`) or
`Port%02d` (`0x005c93e8`). The format call is at `0x00412f59`.

The city routine calls `0x00412b70`. Its inner lookup `0x00412af0`
compares the full name case-insensitively against behavior `+4` at
`0x00412b34`. This allows numbered names to match entries populated
by the generator. Scenario-specific slot population and the gameplay
of the individual caller modes remain open.

### Reproduce the follow-up

Set `RT3_HOME` to the original installation and run from the checkout.

```sh
cargo test -p rt3-kit reads_all_shipped_city_marker_streams
objdump -d --no-show-raw-insn --start-address=0x412448 --stop-address=0x41250e "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x41305f --stop-address=0x413074 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x412d70 --stop-address=0x412fa4 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x412af0 --stop-address=0x412b70 "$RT3_HOME/RT3.exe"
```

The fixture check keeps the 605 literal misses and requires the exact
20-name set. A scratch copy with a single changed suffix fails even
though the totals still match.

— Implementer (zai-coding-plan/glm-5.3), with fixture-check refinement by Codex

## Marker transform and flag bytes

Correction dated 2026-12-01. The [coordinate cross-check](#city-coordinate-cross-check)
assigned the first and second triples to the wrong setters. The position
anchor and the shipped-map measurements still hold.

- The city vtable at `0x005c9a28` dispatches the six-float reader
  `0x00455870` at slot `+0x48`. Its first three reads go to
  `0x00530720` and land at object offsets `+0x1e2/+0x1e6/+0x1ea`.
  That setter uses the first and third values for spatial bucket lookup.
  The next three reads go to `0x0052e8b0` and land at `+0x4b/+0x4f/+0x53`.
- The writer at slot `+0x4c` (`0x00455930`) calls the position getter
  `0x0052e720` and then the rotation getter `0x0052e880`. It writes
  the two triples in that order. The transform builder at
  `0x0052f194..0x0052f1c4` passes the latter fields to `0x0056e1a8`
  before composing the result with the position and scale matrix.
  The scalar dispatch table copied by `0x00571493` resolves this call
  to `0x0056f882`, which builds a quaternion and converts it to a
  matrix. The scalar quaternion path at `0x0056e7ea` uses each
  angle's half-angle sine and cosine. The increment routine at
  `0x0052e8e0` uses the full-turn constant (approximately 2π) at
  `0x005c8768` when wrapping those three fields. This identifies the
  second triple as radian rotation inputs in disk order.
- The two bytes previously recorded as a little-endian word are
  written separately by `0x0052ec50` after the float writer and read
  by `0x0052ebd0` after the float reader. They carry bits 5 and 6
  of object byte `+0x20`, in that order. The shipped pair is `(1, 0)`.

The library and JSON report expose the rotation values as `secondary`.
The corpus test checks zero rotations across all 3,726 groups. The
synthetic reader test checks distinct nonzero values in disk order.
Coordinate calibration, the rotation axis order, and the gameplay
meaning of the flag bits remain open. See the [position calibration](#position-on-the-terrain-grid)
for a later measurement of the position axes. The [rotation axis follow-up](#rotation-axis-and-application-order) traces
the three angles through the scalar transform.

```sh
objdump -d --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x455870 --stop-address=0x455a36
objdump -d --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x52ebd0 --stop-address=0x52ec94
objdump -d --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x52f194 --stop-address=0x52f1c9
cargo test -p rt3-kit cities::tests
```

— Implementer (zai-coding-plan/glm-5.3), with executable verification by Codex

## Position on the terrain grid

Follow-up dated 2026-12-01. The position triple is `[x, y, z]`. In the
stored corner grid, fractional column is `x / 92` and fractional row
is `z / 92`, measured from the first stored corner. The middle component
is elevation. These are stored grid coordinates. The minimap orientation
comparison is recorded in [the terrain evidence](gmp-terrain-v1.md).

- The marker position setter `0x00530720` passes the first and third
  values through the reciprocal spacing constant at `0x005dcfe8`,
  approximately `1 / 92`, before deriving spatial bucket indices.
  At `0x0045ba5c..0x0045baa1`, marker placement multiplies two grid
  coordinates by the f32 constant 92 at `0x005c8700`, samples their
  ground height with `0x00534490`, and passes the two horizontal values
  around that height to the same setter.
- The height sampler divides the horizontal values by the same spacing.
  Its corner index at `0x00534532..0x0053454a` is
  `row * (width + 1) + col`: the first horizontal component selects
  column, the third position component selects row. The sampler
  selects a triangle according to the two fractional offsets
  and calls the plane-height routine `0x00533a30`. Both triangles
  share the diagonal from corner `(row, col)` to `(row + 1, col + 1)`.

A read-only check across the 43 installed maps found all 3,726 marker
positions inside cells with four available corners. Sampling with the
two triangles above gives a finite height at every marker. In 3,440 cases
the sampled height is within 0.01 of saved `y`, including every marker
on 27 maps. The other 286 saved elevations differ from the current sampled
height. Keep the saved elevation when reproducing a marker position.

The library corpus test uses `terrain::read_framed` to validate the
same bounds and match totals. The check identifies the position axes and
pitch. The rotation axis order, editor interactions and reasons for the
elevation differences remain open. See the [rotation axis follow-up](#rotation-axis-and-application-order) below.

```sh
objdump -d --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x45ba5c --stop-address=0x45baa6
objdump -d --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x534490 --stop-address=0x5345b7
cargo test -p rt3-kit reads_all_shipped_city_marker_streams
```

## Rotation axis and application order

Follow-up dated 2026-12-01. The three stored rotation angles are about
X, Y and Z respectively. Read the stored rotation block by rows and
apply it as `v' = v * M`. In that convention the block is
`Rz * Rx * Ry`. Each `R` uses the row-vector direction shown in the
single-axis table below.

- The reader passes the three stored angles to `0x0052e8b0` in disk
  order. The setter assigns them to object offsets `+0x4b`, `+0x4f`
  and `+0x53` and clears bit 7 of object byte `+0x20`, selecting the
  angle branch at `0x0052f192`.
- At `0x0052f194..0x0052f1a5` that branch passes the fields to
  `0x0056e1a8` in argument order `(+0x4f, +0x4b, +0x53)`,
  after the output matrix pointer. The scalar dispatch forwards those
  arguments through `0x0056f882` to the quaternion builder
  `0x0056e7ea`. The latter uses half-angle sine and cosine and
  produces `qY * qX * qZ` in Hamilton quaternion notation.
- The scalar converter `0x0056e098` writes the quaternion's rotation
  matrix, with element `M[i,j]` at byte offset `16*i + 4*j`.
  For a quaternion `(qx, qy, qz, qw)`, the stores at `0x0056e108`
  and `0x0056e11d` put `2*qx*qy + 2*qz*qw` at offset `+4`
  and `2*qx*qy - 2*qz*qw` at offset `+16`, respectively.
  For a positive quarter turn about Z, these are approximately
  `+1` and `-1`. The two offsets distinguish the stored block from
  its transpose. The table gives the row-vector result of setting
  one saved input to `π/2` and the others to zero, rounded to integers.

| Saved angle slot | Basis vector held fixed | Another basis vector after rotation |
| --- | --- | --- |
| First | +X | +Y → +Z |
| Second | +Y | +Z → +X |
| Third | +Z | +X → +Y |

As a mixed-angle check, use saved angles `(0.3, -0.6, 0.8)` radians.
The quaternion in X, Y, Z, W order is approximately
`(0.01770533, -0.32473052, 0.40852401, 0.85284513)`. The scalar
converter stores the following 3×3 block, shown by rows and rounded
to six decimal places.

```text
+0.455316 +0.685317 +0.568356
-0.708314 +0.665589 -0.235121
-0.539424 -0.295520 +0.788473
```

Before rounding, the block is within `10⁻⁶` of `Rz * Rx * Ry`
entry by entry. Each of the other five multiplication orders differs
by at least 0.119 in one entry. The 3,726 shipped markers all have
zero angles. The nonzero examples are synthetic and trace the
executable's scalar path. The [editor region experiment](#editor-region-label-and-industry-weight)
below correlates the saved records with the Cities/Regions controls.

```sh
objdump -d -Mintel --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x52f192 --stop-address=0x52f1c9
objdump -d -Mintel --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x56e7ea --stop-address=0x56e8c3
objdump -d -Mintel --no-show-raw-insn "$RT3_HOME/RT3.exe" \
  --start-address=0x56e098 --stop-address=0x56e17a
```

## Editor region label and industry weight

Follow-up dated 2026-12-01. In the original 1.05 editor, the Paint Regions
palette leads to the Cities/Regions properties. The region name is
stored in the base city record. The Bauxite Mine control writes its
fractional industry weighting to the nested marker record.

### Controlled saves

The experiment used a disposable Wine copy under the shared capture
lock documented in [the environment guide](../environment.md#conventions).
From Extras → Editor → New Map → From Scratch, accept the 320×320
dimensions and save as `ProbeCityBase.gmp`. Open the details for
Region 00 in Paint Regions. The form shows City ID 1 and a Bauxite Mine
weighting of 20%. Click that weighting's right arrow once, verify 21%,
exit the form, and save as `ProbeW.gmp`. Reopen the same details,
rename the region to `Probe Region`, and save as `ProbeR.gmp`.

All three version-9701 maps contain 24 base records and 24 marker
groups, both indexed by slots 1 through 24. In the baseline, the labels are Region 00
through Region 23. The first marker field is the nine-byte
`Marker09` string including its NUL. The other two fields are empty.
Each marker has 17 nested entries. For slot `s`, the saved position is
`[368, 0, 92 * (2*s - 1)]`, and all three saved rotation angles are
zero. This matches the initializer at `0x00421b60`, which calls
`0x00421660` with horizontal grid coordinates 4 and 1, 3, …, 47.
In the shared initializer, `0x00421407` supplies the model-name string
at `0x005c9ad4` to `0x00455b70`.

| Comparison | Whole-file difference | Decoded change |
| --- | --- | --- |
| Baseline → weighting | Three consecutive bytes from `0x2bcef8` | City slot 1, nested slot 14, Bauxite Mine, f32 0.20 → 0.21 |
| Weighting → rename | Twelve consecutive bytes from `0x2b7a61` | City slot 1, base label at blob offset 854, Region 00 → Probe Region |

The byte offsets refer to these captures. The weighting edit changes
only one nested float. After the rename the complete parsed trailer
is identical to the weighting save. This correlates the region setup
controls with the city collection and its trailer.

### Reproduce the comparison

Use the editor steps above in a disposable copy. Set `probe` to the
directory containing the three saved maps.

```sh
for name in ProbeCityBase ProbeW ProbeR; do
  cargo run --quiet --release -p rt3ctl -- map markers "$probe/$name.gmp" --json \
    > "$probe/$name.json"
done
for name in ProbeCityBase ProbeW ProbeR; do
  jq -c '{count:(.city_markers|length),
    weight:(.city_markers[]|select(.city_slot==1)|
    .behaviors[]|select(.slot==14)|.value)}' "$probe/$name.json"
done
cmp -s "$probe/ProbeW.json" "$probe/ProbeR.json"
cmp -l "$probe/ProbeCityBase.gmp" "$probe/ProbeW.gmp" | wc -l
cmp -l "$probe/ProbeW.gmp" "$probe/ProbeR.gmp" | wc -l
```

The counts are 24, 24 and 24. The final two commands count 3 and
12 changed bytes respectively. `CityRecord::label_bytes` identifies the
second change in the fixed record.

## Library marker reader

`rt3_kit::cities::read_markers` reads the tagged trailer from the same
map image as the base `CityCollection`. It returns each marker with its
saved city slot, raw length-prefixed fields, position anchor, following
three floats, and nested behavior records. Each behavior carries its
slot from the nested absence mask, its saved key and its stored float.

The reader checks the tag sequence, position bytes shared with the
base city, finite marker and behavior floats, the short length prefixes
observed in the shipped maps, nested header and mask consistency, and
the terminating `0x520b`. A malformed group causes the call to return
no trailer result. The base collection remains available through
`cities::read`.

The synthetic check verifies two city groups with sparse city slots
and a nested capacity divisible by eight. It rejects truncation,
aligned extended length prefixes, non-finite marker floats, a changed
trailer word, invalid masks and a mismatched anchor.
The shipped-map check uses the library reader and retains the
installed behavior-name and threshold checks. Set `RT3_HOME` and
run `cargo test -p rt3-kit cities::tests`.

## Inspecting marker groups

`rt3ctl map markers <map-file>` prints the city slot, position values,
raw string fields and nested behavior records from a supported map.
With `--json`, the `city_markers` array keeps the saved city order and
the `behaviors` array keeps the nested slot order. Invalid UTF-8 bytes
in string fields display as replacement characters. The command accepts
versions 9609, 9610 and 9701 with the measured city framing.

Malformed city framing or marker groups cause exit status 1 before
output. `cargo test -p rt3ctl --test map_markers` compares the British
Isles output with the parsed records and exercises the refusal on a
scratch copy. Set `RT3_HOME` to run the check.

## Open in the original city collection record

The 2026-11-30 [marker correction](#per-city-marker-stream-correction) and
[nested-record follow-up](#nested-record-names-and-tail-floats) update the
status of the second and third items below. The
[numbered behavior follow-up](#numbered-behavior-names) documents how the
remaining literal-miss names are formed.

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
