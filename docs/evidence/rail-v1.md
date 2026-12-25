# Track graph (v1 — declared connectivity)

Claim level: **declared track graph**. The connectivity rule is a declared
model, not a recovered game semantic. Established 2026-11-27, milestone 6,
from the rail readers landed in PR #63 and the field decode in
[#62](https://github.com/diegoami/rt3engine/issues/62).

[The 2026-11-30 correction](#measured-track-footprint-correction) revises
the original record below.
[The track capacity correction](#track-capacity-correction) lifts the
track reader’s slot and trailer bounds.

## Proven layout

Each track record is a sparse blob of **599 bytes**. The first 12 bytes are a
three-word id header; the next three little-endian f32 values at `+12` are the
piece origin. The per-record reader is `RT3.exe FUN_0048dcf0`; the section and
its inner tag are documented in [gmc-save-v1.md](gmc-save-v1.md).

On the private populated fixture (British Isles, SHA-256 `2a8f6e72…`, one month
after company start, one Planet 2-2-0 with four cars, 61 track pieces, no
bridge or tunnel), the 61 origins form three contiguous runs in record order:

| Records | Run | y range |
|---|---|---|
| 0–4 | Bath-end pieces | 8,230.7 → 8,363.0 |
| 5–9 | Gloucester-end pieces | 10,052.5 → 10,185.8 |
| 10–60 | main line | 8,394.2 → 10,019.4 |

## Declared rule

1. Split runs where consecutive origins are more than **100 units** apart.
2. `piece_length` is the median consecutive-origin step within the runs.
3. Join the ends of any two runs whose anchors (origin components 0 and 1)
   are within one `piece_length`, end to start, end to end or start to
   start. The original lists a run in the direction it was laid, so a line
   laid from its far end meets the other runs end to end; the third origin
   component is a corner of the piece (`+20`, see the correction below) and
   changes with that direction, so it is left out of the join distance.
   Before 2026-12-07 the rule joined end to start only, on all three
   components: it accepted the fixture and refused a one-line save whose
   second run was laid backwards (the owner's `1.gms`: three runs, six ends,
   no join; now two joins and one path). The fixture's join set is the same
   under both rules.

On the fixture the median step, and therefore `piece_length`, is **34.234776**
(≈ 34.2; the join check asserts the range `30.0..36.0` and the join set, not
this printed value). It yields two joins — piece 4 ↔ 10 at 32.241863 and
60 ↔ 5 at 33.210583, both within one `piece_length` — and **60 edges over 61
pieces**: a single path from the Bath end to the Gloucester end. That is a
declared reading of the measured origins; the owner's ground truth (one line,
no branch) agrees, but the game's own connectivity is not claimed.

## Open in the original v1 record

The 2026-11-30 correction supersedes the first two bullets about blob
layout. See [remaining questions](#remaining-questions) for the current
status of those fields and the station link.

- The axis order and meaning of the three origin components.
- The piece orientation/endpoint fields at `+24` … `+60` and the `-131072`
  sentinel.
- Station positions. The track trailer holds 3D model names
  (`…CapST.3dp`, bridges, tunnels), not coordinates; the path-to-station link
  is not claimed.

## Reproduce

```sh
export RT3_HOME="${RT3_HOME:?set RT3_HOME to the installation root}"
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo test -p rt3-kit rail
```

## Measured track footprint correction

Correction dated 2026-11-30. The original layout grouped `+20` with
`+12/+16` as an origin triple. Measurements for [#62](https://github.com/diegoami/rt3engine/issues/62)
identify the following little-endian f32 fields at offsets inside each blob.

| Offsets | Measured role |
| --- | --- |
| `+12/+16` | Two-component anchor |
| `+20/+32/+44/+56` | Starts of four three-component corners |

The anchor matches the centroid of corner components 0 and 2. In all 61
599-byte records of the populated save, the distance from the anchor to
that centroid is below **0.002 units** (maximum observed **0.001092**).
Matching the edge at `+20/+32` to the reversed edge at `+56/+44` on other
pieces yields 60 exact matches, including **4→10** and
**60→5** between the runs above. Pieces 0 and 9 each have degree 1. The
other 59 pieces each have degree 2.

The executable confirms where the base records end. The section reader
`0x493be0` calls the generic collection reader `0x518680` at `0x493c10`
before seeking `0x38a6`. It calls `0x48dcf0` at `0x493c7e` within the
per-piece trailer loop before seeking `0x38a7`. The original description
attributed the base record read to the trailer routine. Separately,
`0x489e90` calls `0x5394b0`, which copies four triples from in-memory
offsets `0x14/0x20/0x2c/0x38`. Those offsets coincide with the serialized
positions measured in the fixtures. The measurements establish the blob
layout independently of the in-memory copy.

### Shipped-map corroboration

The same offsets fit 1,548 track pieces from five shipped maps. The midpoint
of the four corners in components 0 and 2 is within 0.003 units of the
`+12/+16` pair in every record. The `RT3_HOME` fixture check verifies the
observed blob sizes and counts.

| Shipped map | Version | Records | Bytes per record | Edges shared by three pieces |
| --- | ---: | ---: | ---: | ---: |
| Dutchlantis | 9701 | 50 | 599 | 0 |
| East Coast, USA | 9701 | 555 | 599 | 2 |
| Eastern Canada | 9701 | 36 | 599 | 0 |
| Rhodes Unfinished | 9701 | 75 | 600 | 1 |
| Tutorial_2 | 9609 | 832 | 599 | 2 |

A shared edge has two identical three-component endpoints, in either order.
Edges shared by three pieces require further evidence to determine original
junction routing. The map results corroborate the geometry seen in the save.

At the time of the footprint check, the reader accepted the five map
fixtures in the table. Five other shipped version-9701 maps include track collections with capacities
of 2,000–6,500, above the reader’s former 1,024-slot limit. See the
[track capacity correction](#track-capacity-correction) for the current bounds.

### Remaining questions

- The corner triples occupy `+20` through `+64`. Their fixture geometry
  establishes the horizontal anchor and shared edges. The exact axis
  semantics, any separate orientation field, and the purpose of the
  `-131072` sentinel observed at `+68` remain open.
- The original junction routing and station positions remain open.
  [Station database links](#station-database-links) records the decoded
  attachment. Mapping that attachment to a simulation stop remains open.

The engine's declared graph uses the values at `+12/+16/+20`. The first
two form the anchor and the third is the first corner's first component.
The footprint check lives in the rail test module.

### Reproduce the correction

Set `RT3_HOME` to the original installation and run this from the checkout.

```sh
export RT3_TRACK_SAVE=review-tmp/saves/b1.gms
cargo test -p rt3-kit rail::tests -- --nocapture
objdump -d --no-show-raw-insn --start-address=0x493be0 --stop-address=0x493ce0 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x489e90 --stop-address=0x489f33 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x5394b0 --stop-address=0x539521 "$RT3_HOME/RT3.exe"
```

The save and shipped-map checks require `RT3_TRACK_SAVE` and `RT3_HOME`,
respectively.

— Implementer (zai-coding-plan/glm-5.3), with shipped-map verification by Codex

## Track capacity correction

Correction dated 2026-11-30. The track reader accepts up to **6,500 slots**
and **112,280 trailer bytes**, the largest values measured in the shipped
maps. War Effort reaches both limits. The trailer search includes the
four-byte ending tag beyond the trailer payload. Other sparse collections
used the 1,024-slot limit and 64 KiB search window. Since #526 and #533 these limits are those of the
format ([save-formats-v1.md](save-formats-v1.md)).

The five previously rejected collections now parse to the measured end
and trailer tags.

| Shipped map | Capacity | Active records | Trailer bytes |
| --- | ---: | ---: | ---: |
| Japan Trembles | 2,000 | 1,533 | 37,575 |
| Poland | 2,000 | 1,666 | 9,648 |
| Southern Pacific | 2,500 | 2,055 | 13,910 |
| Greenland Growing | 6,000 | 5,626 | 49,331 |
| War Effort | 6,500 | 6,269 | 112,280 |

With `RT3_HOME` set, run `cargo test -p rt3-kit rail::tests`. The fixture
test checks every row of the table. The synthetic regression accepts a
collection at both limits and rejects either limit exceeded by one.
The existing sparse-reader test covers the default slot limit.

— Implementer (zai-coding-plan/glm-5.3), with bounded-reader refinement by Codex

## Station trailer framing

The station collection reader now admits up to 70 slots, the largest
capacity in the 43 shipped maps. Six maps have more than the former
16-slot cap. The collection stores a 1,549-byte fixed record per active
slot. After the collection's `0x4a3a` tag, each active record has one
trailer entry in record order. The entry begins with `0x4e21` and a
little-endian 32-bit count, followed by the groups below and `0x4e24`.
The collection's `0x4a3b` follows the last entry.

| Count source | Bytes read |
| --- | ---: |
| Trailer count, also stored at record `+0x462` in the fixtures | 6 × count |
| Record `+0x30` | Three groups of 5 × count |
| Five record words at `+0x590` through `+0x5a0` | 8 × count for each group |
| Record `+0x38` | 12 × count |

The original station collection reader calls `0x47d8e0` at `0x4812d6`
for each active record. The entry reader seeks `0x4e21` at `0x47d8f5`,
reads the count at `0x47d909`, and uses the four byte-size rules at
`0x47d94e`, `0x47d972`, `0x47d9bc`, and `0x47d9f2`. It seeks
`0x4e24` at `0x47da2e`. The matching writer at `0x47da40` emits
the same tags, count and groups.

The framing accounts for 222 entries across nine shipped maps and all
three entries in the populated save. The other 34 shipped maps have
empty station trailers. The five eight-byte-group counts were zero in
these fixtures. The executable establishes their size rule. Station
positions, names, and the groups' payload semantics remain open.

| Shipped map | Capacity | Active records | Trailer bytes |
| --- | ---: | ---: | ---: |
| East Coast, USA | 10 | 8 | 3,111 |
| Eastern Canada | 10 | 1 | 318 |
| Greenland Growing | 70 | 54 | 13,662 |
| Japan Trembles | 30 | 23 | 8,487 |
| Poland | 30 | 14 | 4,200 |
| Rhodes Unfinished | 10 | 1 | 318 |
| Southern Pacific | 50 | 38 | 9,174 |
| Tutorial_2 | 30 | 20 | 8,652 |
| War Effort | 70 | 63 | 24,228 |

The populated save's entry lengths are 261, 228 and 378 bytes. Set
`RT3_HOME` and `RT3_TRACK_SAVE` to run the corpus and save checks.

```sh
cargo test -p rt3-kit rail::tests
objdump -d --no-show-raw-insn --start-address=0x481210 --stop-address=0x481305 "$RT3_HOME/RT3.exe"
objdump -d --no-show-raw-insn --start-address=0x47d8e0 --stop-address=0x47db2e "$RT3_HOME/RT3.exe"
```

## Station database links

The first three little-endian words in a 1,549-byte station record are
the station database slot at `+0x00`, the building slot at `+0x04`,
and the attached track slot at `+0x08`. The track record's reverse
station slot is at `+0x222`. The two attachment fields use `-1` for
an absent link. Database lookup rejects slot zero.

The allocation wrapper at `0x481390` calls the station constructor
`0x480210` with the newly allocated station slot. The constructor writes
the station and building slots at `0x480227` and `0x480221`. It looks
up the building at `0x48027f` in the same database the loader reads
after tag `0x3315` at `0x444467`. At `0x480475` the constructor
stores the selected track slot. Unless the slot is `-1`, it looks up
that track at `0x480481` and calls `0x48abc0`, which writes the station
slot to the track record's `+0x222` field. The map loader reads that
track database at `0x444623` after tag `0x32cf`. The shared lookup
at `0x518140` checks the slot and the absence mask.

`rt3_kit::rail::station_links` and `rt3_kit::rail::track_station_slot`
read these fields from the existing record types. The station slot is
stored independently of its index in the active records. Greenland
Growing has gaps in the active slots. The gaps agree with the
collection's absence mask.

All 222 station records in the shipped maps and all three in the
populated save point to occupied building and track slots. The save's
station, building and track slot triples are `(1, 511, 3)`,
`(2, 512, 8)` and `(3, 513, 23)`. Of the 225 forward links,
218 have matching reverse links. Seven entries in War Effort point to
occupied track slots with `-1` in the reverse field. The affected
station–track pairs are `(1, 3)`, `(2, 171)`, `(3, 399)`,
`(4, 484)`, `(5, 609)`, `(7, 1507)` and `(8, 2667)`.

With `RT3_HOME` and `RT3_TRACK_SAVE` set, run
`cargo test -p rt3-kit rail::tests`. The checks compare station IDs
with the mask order and resolve the forward links against the
corresponding collections. They also verify the seven absent reverse
links and the populated save's exact triples. The decoder exposes the
links to library callers. Simulation stop placement uses its declared
rule. The [station name follow-up](#saved-station-names) reads the names
directly. Station positions remain open.

## Train destinations

The train collection uses fixed records with a stored width of 469 or
473 bytes. The previous reader accepted only 473. The 469-byte width
occurs in twelve shipped maps, including Poland's three active records.
The other 31 shipped maps and the populated save use 473 bytes.

The train wrapper emits the inner `0x5209` tag at `0x4b27b0` before it
calls the generic collection writer at `0x4b27bd`. The generic writer
then emits seven header words at section offsets `+0x08` through
`+0x20`. Its write at `0x517dea` sends the active count from object
`+0x18` to section `+0x1c`. Its write at `0x517df8` sends the serial
counter from object `+0x1c` to section `+0x20`. The following write
at `0x517e10` begins the level table at section `+0x24`.

Allocation increments the serial counter and uses it to derive an
identifier (`0x5189b5`–`0x5189bf`). Deletion decrements the separate
active count (`0x518a89`). In the measured maps, Greenland Growing
has one active train and serial counter 2, Tutorial_2 has 12 and 13,
and War Effort has five and 17. The reader uses the active count
and checks collection capacity independently.

Between the collection's `0x520a` and `0x520b`, each active train has one
trailer entry in record order. The entry begins with `0x5dc1`, contains
51 bytes per destination, and ends with `0x5dc2`. The train record's
`+0x04` word is the destination count. Its signed `+0x08` word gives
the current zero-based destination index. The indexed lookup at
`0x4b2bd0` returns no destination when its signed test branches at
`0x4b2bd5`. The fixtures use `-1` for no index.

The collection reader `0x4b2700` calls the entry reader at `0x4b2765`.
The entry reader `0x4a84b0` scales the count by 51 at `0x4a84de` and
the writer `0x4a7030` emits the same framed bytes. The lookup at
`0x4b2bd0` uses the index and the same stride to select a destination.

At `0x4a83c8`, the executable checks bit 7 of the destination's
`+0x28` byte. When clear, it reads a little-endian u16 station slot at
`+0x29` (`0x4a8402`) and looks up the station database. When set, it
returns the little-endian u32 track waypoint slot at `+0x2b`
(`0x4a83fa`). The station branch can resolve the selected station's
attached track using its `+0x08` field (`0x4a844a`). The track-waypoint
branch is established by the executable and exercised with a synthetic
entry. The checked original routes use station destinations.

| Fixture | Width | Trains | Trailer bytes | Destinations |
| --- | ---: | ---: | ---: | ---: |
| East Coast, USA | 473 | 4 | 440 | 8 |
| Greenland Growing | 473 | 1 | 161 | 3 |
| Japan Trembles | 473 | 4 | 440 | 8 |
| Poland | 469 | 3 | 534 | 10 |
| Tutorial_2 | 473 | 12 | 1,422 | 26 |
| War Effort | 473 | 5 | 40 | 0 |
| Populated save | 473 | 1 | 110 | 2 |

The other 37 shipped maps have empty train collections. All 55
destinations in the shipped maps and both destinations in the
populated save resolve to station records. The save orders station
slots 1 and 2. War Effort's five trains have empty routes and
index `-1`.

`rt3_kit::rail::train_routes` reads destinations and the current index
from a parsed train collection. It checks the entry lengths and tags,
index bounds and complete consumption of the trailer. Train route
execution and loading settings remain open. With `RT3_HOME` and
`RT3_TRACK_SAVE` set, run `cargo test -p rt3-kit rail::tests`.

## Saved consists

The train record holds the first car slot at `+0x41` and the last
at `+0x45`. Each car record holds its previous and next slots at
`+0x34e` and `+0x352`. A slot is a car database index and `-1` marks
the end of a link. The train routine reads the first slot at
`0x4a824b`, resolves it through the car database at `0x4a825b`, and
walks the next slots at `0x4a82b5`. The loader identifies that database
at `0x444522`–`0x44452b` after tag `0x332b`. When appending a car,
the original stores the old last slot as its predecessor at
`0x4a9d11`, sets the old last car's next slot at `0x4a9d26`, and
updates the train's last slot at `0x4a9d2c`.

A car's NUL-terminated type key occupies a 30-byte field at `+0x36a`.
The original per-car load routine `0x41cd10` calls the catalogue
lookup at `0x41cd45`. That lookup clears the stored type slot at
`+0x388` (`0x41ac6c`), compares the key with the installed type
(`0x41ac83`–`0x41acbf`), and stores the matched slot at `0x41acd5`.
In the fixtures, the keys match the installed `.car` identifiers
exposed by `CarType.id_name`. The stored type slot records the save's
catalogue index. The type key is the value the loader uses to rebind it.

All 29 trains in the shipped maps and the one train in the populated
save have bounded chains with matching endpoints and previous links.
The chains account for 110 car records in the maps and four in the save.
The save's slots 1 through 4 use the keys `PlanetL`, `PlanetT`, `FlatA`
and `BoxA` in order, and carry stored catalogue slots 107, 108, 71 and 20.
The two former keys are the Planet locomotive and tender. The four
database records therefore include those two vehicles as well as the
two freight cars.

`rt3_kit::rail::train_consists` exposes the chains to library callers.
It refuses truncated referenced records, missing slots, cycles, shared
vehicles and inconsistent links. The default simulation continues to use
its declared consist. With `RT3_HOME` and `RT3_TRACK_SAVE` set, run
`cargo test -p rt3-kit rail::tests`. The map test resolves all 110 saved
type keys against the installed catalogue and the save test pins the
exact four slots and keys.

## Saved station names

The station name starts at record offset `0x46b`. The constructor
clears the first byte at `0x480238`. The naming routine copies a
NUL-terminated label into that address at `0x481100`–`0x48110e`,
walks the string at `0x481110`–`0x481125`, and trims trailing spaces
at `0x481130`–`0x481144`.

`rt3_kit::rail::station_name` reads up to the first NUL and returns the
name bytes with the saved database slot at `+0x00`. It bounds the
search before the coordinate field at `0x4a8`. The native name array's
exact width and the encoding outside the ASCII fixtures remain open.

All 222 station names in the shipped maps and all three in the
populated save are printable ASCII and terminate inside the bound.
The longest is 48 bytes. The populated save's station slots 1, 2 and
3 are Bath, Gloucester and Bath Service Tower. The populated-save
check pins the three names and their slots. With `RT3_HOME` and
`RT3_TRACK_SAVE` set, run `cargo test -p rt3-kit rail::tests`
and `cargo test -p rt3ctl --test save_consist`.

## Resolved train destinations

`rt3_kit::rail::resolved_train_routes` combines the saved train
destination trailer with the station and track databases. A station
destination selects the saved database slot at station record
`+0x00`, yielding its name and attached track slot. A direct track
waypoint selects its occupied track slot. An absent station
attachment is retained as such. A missing or ambiguous station
reference, an invalid name or a reference to an unoccupied track
slot stops resolution. The index and both record orders come from
the saved route.

The corpus check resolves the 55 shipped-map station destinations
and their track attachments. The populated save's two targets
resolve to Bath (station slot 1, track slot 3) and Gloucester
(station slot 2, track slot 8). The saved current destination is
index 1. The declared boot path runs between track slots 1 and 10
on that fixture, with the two saved attachments in its interior.

The view is available through
[optional route inspection](gmc-save-v1.md#optional-route-inspection).
With the fixture variables set, run `cargo test -p rt3-kit rail::tests`
and `cargo test -p rt3ctl --test save_consist`. The library covers
direct track waypoints with synthetic records. The populated-save
CLI check pins the exact route, names, slots and current index.

## Station buildings

Measured 2026-12-02 for [#136](https://github.com/diegoami/rt3engine/issues/136)
(M9 gap G2). `rt3_kit::rail::station_buildings` joins each saved station
to the building marker in its building slot (`+0x04`) and to the
measured footprint of the piece in its track slot (`+0x08`), read by
`rt3_kit::rail::track_footprint` (anchor `+12/+16`, corners at
`+20/+32/+44/+56`, see the
[footprint correction](#measured-track-footprint-correction)). The join
is all or nothing: a station whose building has no marker, or whose
track slot has no readable piece, makes it `None`.

The join is total on all nine shipped maps with stations (222 stations,
Tutorial_2's 20 included) and on the populated save (3). Every station
names a track slot. The save's joins are station 1 → building 511
`VictorianStationMed` → piece 3, station 2 → building 512
`VictorianStationMed` → piece 8, and station 3 → building 513
`ServiceTower` → piece 23.

The relation below uses the city-marker heading convention traced in
[the rotation-axis follow-up](gmp-cities-v1.md#rotation-axis-and-application-order).
It was not traced for buildings, so the relation is **measured, not
decoded**. With heading `h` the stored Y rotation, local `+X` is
`(cos h, −sin h)` and local `+Z` is `(sin h, cos h)` in world `(x, z)`.
The offset is the piece anchor minus the building position, expressed
in those axes. Over the 225 joined stations:

- every building stands within 96.43 units of its piece's anchor;
- the track lies on a **fixed side per building type**, the outliers
  included: at local `+Z` for every station and service tower (175), at
  local `−Z` for every maintenance building (50);
- off three outliers, local `+X` is parallel to the piece axis within
  0.0048 rad modulo π, the anchor's displacement along local `X` is at
  most 2.61 units (the offset is almost all along local `Z`), and the
  track's local `Z` is near-constant per type. The ranges below are
  rounded outward to 0.01 and hold for the shipped maps and the save
  together:

| Type | Joined | Local `Z` of the track |
|---|---:|---|
| `ServiceTower` | 81 | 28.69 to 28.81 |
| `Maintenance` | 50 | −24.99 to −24.91 (49); −25.08 (outlier) |
| `ClpbrdStationSml` | 15 | 49.81 to 49.92 |
| `ClpbrdStationMed` | 7 | 53.64 to 53.70 (6); 44.89 (outlier) |
| `ClpbrdStationLrg` | 2 | 72.84 to 72.86 |
| `TudorStationSml` / `Med` / `Lrg` | 2 / 8 / 7 | 51.76–51.78 / 57.50–57.56 / 69.00–69.03 (6); 96.42 (outlier) |
| `VictorianStationSml` / `Med` / `Lrg` | 6 / 21 / 14 | 51.75–51.78 / 57.48–57.53 / 65.16–65.22 |
| `KyotoStationLrg` | 10 | 82.39 to 82.44 |
| `PersianStationLrg` | 1 | 86.25 to 86.26 |
| `SoWestStationLrg` | 1 | 74.76 to 74.77 |

The three outliers are Poland station 1 (`TudorStationLrg`, 0.107 rad
off, track 96.4 units away), War Effort station 17 (`ClpbrdStationMed`,
0.015 rad, local `X` offset 7.9) and War Effort station 62
(`Maintenance`, 0.011 rad). They stay on their type's side. Whether
their pieces are curved is open (G4).

Adding a half-turn to a heading leaves its modulo-π axis error unchanged
but reverses the sign of local `Z`. Under the assumed building transform,
the fixed side per type therefore shows that the stored headings make one
consistent choice modulo 2π across this sample. Modulo π alone would not
have fixed that choice. The side relative to the piece's stored corner
order is split (115 against 110), so no single side is shared in corner
order. Which local direction is the model's visual front is **not**
shown, and the transform is not traced for buildings; both need
[#135](https://github.com/diegoami/rt3engine/issues/135). The station record's own coordinate
field at `0x4a8` stays open.

With `RT3_HOME` and `RT3_TRACK_SAVE` set, run
`cargo test -p rt3-kit rail::tests`.
`joins_station_buildings_in_shipped_maps` pins the per-map counts and
the relation, and `joins_station_buildings_in_the_populated_save` pins
the three joins; both check the relation against one table of per-type
ranges, so the save must fall inside the shipped ranges. `decodes_track_footprints_and_their_axis` covers the
footprint decode without fixtures.
