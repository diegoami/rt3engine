# GMP map format (v1 — prelude)

Claim level: **parse (prelude only)**. Established 2026-11-22, milestone 3,
issues [#8](https://github.com/diegoami/rt3engine/issues/8) and
[#9](https://github.com/diegoami/rt3engine/issues/9). Implemented in
`rt3-kit::map` (`crates/rt3-kit/src/map.rs`); inventory evidence in
[maps-inventory-v1.json](maps-inventory-v1.json) (43 maps: 40 current,
3 legacy).

The original inventory view and provenance notes below are historical.
The [dated correction](#tagged-scenario-record) records the tagged payload
used by the loader, including its file offset and read address.

## Proven layout (version 9701)

```text
u32 version = 9701
map record, 20,268 bytes (fixed raw read in the loader):
  extent/config words at record+8 .. record+0x27 (semantics open)
  scenario intro text at record+0x78 (NUL-terminated, 8-bit codepage
    prose — length recorded, content never committed)
u32 skipped
auxiliary record, 3,001 bytes (largely 0xCC debug fill in shipped files)
u32 skipped
auxiliary record, 3,001 bytes
map-specific tail (terrain + objects; grammar open — see below)
```

## Provenance

- Loader: Ghidra `0x00444dd0` (located via the unique version-constant
  computation `0x25E5 + (flag ? 100 : 0)`; note 0x25E5 = 9701). Read
  primitives: `0x00531340` skips 4 bytes; `0x00531030(this, dest, size)`
  reads raw bytes — the .gmp is a fixed-record file the loader cherry-picks
  through, not a chunk stream.
- Read order in the driver: skip4, RAW 20,268, skip4, RAW 3,001, skip4,
  RAW 3,001, skip4, then section handlers (`FUN_00482160` and others) own
  the tail.
- Byte validation: all 40 version-9701 maps parse; all 3 legacy maps
  (9609 ×2 tutorial, 9610 ×1 Pacific Coastal) are recognized with a
  different pre-text layout (their text at 0x78 lands mid-sentence).

## Corrected claims (supersede issue #8 comments 1–2)

- There is no length-prefixed chunk stream: the file is a cherry-picked
  fixed record. The earlier "universal chunk prelude" reading was a
  misinterpretation of the fixed record's zero region.
- Offset bases must be stated precisely (round-1 review finding):
  - `u32` at **file offset 0x3008** (= record+0x3004, inside the fixed
    map record): nonzero in all 43 shipped maps — 4,227,072 in 36 maps,
    37,781,504 / 21,004,288 / 54,558,720 in the others. A genuine
    per-map, size-like field; semantics open (terrain scale unproven).
  - `u32` at **record offset 0x3008** (file offset 0x300C): 0 in every
    shipped map — the value my original check (mis-labeled as file+0x3008)
    actually measured.

## Tagged scenario record

Correction dated 2026-11-30. The original inventory reader slices a view
starting at file byte 4. The tagged payload used by the executable begins
at byte **978** in all 43 shipped maps, including the three legacy maps.
The opening u32 `0x32c8` is at byte 974. The payload is **20,268 bytes**
and the closing u32 `0x32c9` is at byte 21,246.
[#8](https://github.com/diegoami/rt3engine/issues/8)

At `0x00445b30` the caller passes the object at `[0x006cec78]` to
`0x00443a50`. That loader seeks the opening tag at `0x00443dc9`.
Its call at `0x00443de3` copies `0x4f2c` bytes into object `+4`.
The writer at `0x00444dd0` writes the matching frame at
`0x00444f83..0x00444fa0`. For byte positions inside the payload, object
offsets equal file offsets measured from the opening tag.

The [numbered-behavior generator](gmp-cities-v1.md#numbered-behavior-names)
uses this same object. It reads the rule count at object `+0x1024`
plus the slot stride, copies that many 188-byte records from
`+0x1028`, and copies the word at `+0x13d4` to behavior `+0x2a`.

The table starts at payload `+0x0fe3`, object `+0x0fe7` or file byte
5045. It contains 12 slots of 1,249 bytes (`0x4e1`) each.

| Slot offset | Measured shape |
| --- | --- |
| `+0` | 61-byte label field with a nonempty, NUL-terminated ASCII name |
| `+61` | Little-endian u32 count selecting 0–5 of the rule positions |
| `+65` | Five consecutive 188-byte positions |
| `+1005` | Four-byte word, observed as f32 values from 3.0 to 50.0 |
| `+1009` | 240 remaining bytes |

Across 516 slots, the count histogram for 0–5 rules is
`[340, 30, 17, 20, 52, 57]`, totaling 617 selected rule records. The
[dated cargo-fields section](#cargo-fields-in-behavior-rules) measures
their kinds, quantities, names and cargo indices. The slot labels,
the word at slot `+1005` and runtime slot activation remain open. Closed
2026-12-23 (#379): the word is the yearly capacity, and a town names the slot its
port or warehouse follows ([freight-model-v1.md](freight-model-v1.md)).

With `RT3_HOME` set, run `cargo test -p rt3-kit parses_every_shipped_map`
to verify the frame boundaries, slot fields and histogram.

— Implementer (zai-coding-plan/glm-5.3), with fixture-check refinement by Codex

## Cargo fields in behavior rules

Follow-up dated 2026-11-30. The corpus contains 617 selected scenario
rules and 99 standalone `.bca` rules. Both use 188-byte records.
[#8](https://github.com/diegoami/rt3engine/issues/8)

| Record offset | Measured field |
| --- | --- |
| `+0` | Little-endian u32 kind, observed 0 or 1 |
| `+4` | Little-endian f32 quantity |
| `+8` | 20-byte output-name or text field |
| `+28` | Little-endian u32 output cargo index for kind 0 |
| `+44` | Little-endian u32 input count |
| `+48` | Five 28-byte positions, selected by the input count |

Each selected input position holds a 20-byte cargo name, a u32 cargo
index at input `+20`, and an f32 quantity at input `+24`. The named
fields are NUL-terminated and match the installed `.cty` headers
case-insensitively.

The standalone loader reads the full record at `0x004121f3`. For kind
0 it looks up the output name and writes the returned cargo index at
`+28` (`0x00412209..0x00412215`). It uses the input count and a
28-byte stride to look up each selected input and write its index
(`0x00412245..0x004122b1`). The lookup at `0x0041e9f0` compares
names in the cargo catalogue. The path at `0x00412700` loads the input
quantity as f32. The kind-0 path without inputs loads the output
quantity at `0x004127dc`.

| Source | Kind 0 with 0, 1, 2 inputs | Kind 1 with 1 input | Kind-1 field at `+8` |
| --- | --- | ---: | --- |
| 43 maps | 202, 88, 0 | 327 | Empty |
| 67 standalone `.bca` files | 20, 38, 6 | 35 | NUL-terminated braced text |

The map quantities span 1.0–26.0 for kind-0 outputs and 1.0–36.0 for
inputs. The standalone ranges are 0.06–3.0 and 0.01–6.0, respectively.
Both corpora store zero at `+4` for kind 1.

The 705 named map references use a stable index per cargo name across
the corpus. Each index equals the one-based position in the installed
catalogue sorted by case-insensitive name. The `.cty` files' stored
indices represent a different ordering. All 149 named standalone
references hold zero before the loader resolves their names.

Set `RT3_HOME` and run
`cargo test -p rt3-kit checks_behavior_rules_in_maps_and_catalogue` to
check both corpora. The test verifies the measured profiles, names,
indices and quantity ranges. Quantity units, text execution and the remaining fields are open. The
[rule-bounds follow-up](#behavior-rule-bounds) traces one eligibility check.

— Implementer (zai-coding-plan/glm-5.3), with independent corpus measurements by Codex

## Behavior rule bounds

Follow-up dated 2026-11-30. The executable reads little-endian i16
bounds at rule `+32/+34` (`0x20/0x22`). At `0x00412585..0x00412597`,
the predicate compares the scenario word at object `+0x0d` against
both bounds. It rejects values below the lower bound or above the upper
bound. The endpoints are inclusive. [#8](https://github.com/diegoami/rt3engine/issues/8)

The standalone loader raises the lower bound when a named cargo's
[availability cutoff](typed-formats-v1.md#cargo-availability-cutoff)
is greater. It reads cargo object `+0x21` in the output branch at
`0x0041222f` and in the input loop at `0x0041228c`.

All 617 selected scenario rules hold the pair **1800–9999**. The 99
standalone rules contain 12 distinct pairs, with 85 rules using
1800–9999. Standalone lower bounds span 1800–1950 and upper bounds
span 1876–9999. These measurements are of the file fields before
runtime adjustment.

With `RT3_HOME` set, run
`cargo test -p rt3-kit checks_behavior_rules_in_maps_and_catalogue`.
It checks the exact scenario pair and standalone pair histogram.
The other predicates and their gameplay effects remain open.

— Implementer (zai-coding-plan/glm-5.3), with executable and corpus checks by Codex

## Scenario calendar

Evidence dated 2026-11-30. The tagged record carries two eight-byte
dates and a stored minute counter. These are object-relative offsets.
Subtract four for offsets relative to the `0x32c8` payload.

| Object offset | Field |
| --- | --- |
| `+0x05` | Start date |
| `+0x0d` | Current date |
| `+0x15` | Little-endian u32 current minute counter |

Each date starts with a little-endian u16 year. Its month, day, hour
and minute are bytes `+2`, `+4`, `+5` and `+6`, respectively.
The inverse routine at `0x0051d460` also writes the derived bytes
`1 + day / 7` at `+3` and `1 + hour / 6` at `+7`, using integer
division.

At `0x0040741e` the executable converts the start date and subtracts
the result from the stored counter. At `0x0046b92e` it passes
the current date to the same converter, `0x0051d3c0`. For valid
fields the calculation is:

```text
((12 * year + month) * 28 + day - 29) * 1440 + hour * 60 + minute
```

This is a 28-day-month game calendar. The converter reproduces the
stored counter in all 43 shipped maps and all four private saves.
Seventeen maps and one private save have distinct start and current
dates. The two January 1829 control saves carry 1829-01-01 00:00 in
both records. The populated save carries that start date and
1829-02-13 03:00 as its current date.
[Save fixture evidence](gmc-save-v1.md)

Run `cargo test -p rt3-kit parses_every_shipped_map` with `RT3_HOME`
set. Run `cargo test -p rt3-kit checks_calendar_in_private_saves`
with the available `RT3_SAVE`, `RT3_CONTROL_SAVE`,
`RT3_CONTROL_SAVE_2` and `RT3_TRACK_SAVE` fixture variables.
Both checks verify the date fields and minute conversion directly.

— Implementer (zai-coding-plan/glm-5.3), with executable and corpus checks by Codex

## Open

- The map-specific tail: terrain encoding — step 1 (the coarse
  heightfield) is proven, see [gmp-terrain-v1.md](gmp-terrain-v1.md);
  city collection framing is parsed in
  [gmp-cities-v1.md](gmp-cities-v1.md); building/event structural
  collections are in [gmp-collections-v1.md](gmp-collections-v1.md).
  Their gameplay field semantics and relationships remain. The remaining
  section handlers' own reads must be mapped.
- Legacy 9609/9610 non-prelude/non-terrain sections; their coarse grids
  share the explicit frame described in gmp-terrain-v1.md.
- Semantics of the extent/config words.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
make evidence-check                 # includes maps-inventory-v1.json
cargo test -p rt3-kit map           # fixtures + install-backed check
cargo run -q -p rt3ctl -- map list
```
