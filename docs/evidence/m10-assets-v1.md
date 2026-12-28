# Real assets in the 3D client (v1)

Claim level: the rules the client follows are **read from the executable**
([rt3-exe-assets-v1.md](rt3-exe-assets-v1.md)) and **measured on the
installation**; the placement and the scale are **declared**, each on what was
read or seen. Established 2026-12-16 and corrected 2026-12-17, milestone 10
claim C3, issue [#280](https://github.com/diegoami/rt3engine/issues/280).
Implemented in `rt3_kit::vehicle` (`crates/rt3-kit/src/vehicle.rs`: the
rules), `rt3play::assets` (`crates/rt3play/src/assets.rs`: the loader), the
placement (`rt3play::world`, `crates/rt3play/src/world.rs`; until
2026-12-22 in `host.rs`), the scene's per-vehicle
lengths (`crates/client-core/src/scene.rs`) and the textured triangle of
`raster3d` (`crates/raster3d/src/raster.rs`); the models and the corpus are in
[three-dp-v1.md](three-dp-v1.md) and
[three-dp-corpus-v1.json](three-dp-corpus-v1.json). Nothing here claims that
the rendering matches the original's.

## What is drawn

With an installation, the 3D view of a session pair draws:

- **every vehicle of every train by its type's own model.** A train's
  locomotive and car names are resolved to `.car` records — by the record's
  `id`, its display name or its `.lco` reference, either case — and each
  record gives the body with its wheel sets and trucks, the texture, the
  couplers, and the tender: an engine ending in `L` has the record ending in
  `T` drawn behind it. A train with a name no record answers to keeps the
  declared geometry. (The engine's `BuyTrain` takes any clean name: for a
  model, a player must name a type of the catalogue.)
- **every station by its saved building type's model** — the `.bty` record's
  `names[2]` — with the texture the same record names in `names[4]`; a type
  without a record draws as `ClpbrdStationSml`;
- **every other building of the map by its saved building type's model**
  (since 2026-12-22, the [visual plan](../ui/visual-plan.md)'s V4). A type no
  record answers to keeps the declared box: only a station takes the default
  station's model;
- **a town the map holds no dwellings for by a marker**, a cluster of plain
  authored houses ([below](#buildings-and-towns-the-visual-plans-v4)).

Each is drawn with its texture chain, the largest image whose texels are
still a pixel wide. Vehicles follow one another **coupled, with no gap, each
as long as its own type**: the declared box of 24 with a gap of 4 is replaced
for a train the installation covers in full, in the 2D view as in the 3D.
`rt3play --boxes` keeps the declared geometry; without an installation the
host loads nothing and keeps it too.

## Read from the executable

The addresses are in [rt3-exe-assets-v1.md](rt3-exe-assets-v1.md).

| Rule | What the executable does | In the client |
| --- | --- | --- |
| finding a resource | a case-insensitive hash of the name | lookups by lower-cased name |
| a model | geometry by name, plus the chain `<family>_A.dds` … `_H`, `.dds` then `.jpg` then `.tga`, stopping at the first missing letter | `Archives::texture` |
| the reader | every vertex less the mesh's origin, `y` and `z` swapped (memory `y` is up); texture coordinates unchanged | coordinates as stored; the origin cancels for a part drawn unturned |
| a vehicle's parts | `<id>_Body`, `<id>_Truck<N>`, `<id>_Bogie<N>` else the misspelt `_Boggie<N>`, numbered from 1 while they open; `<id>_LengthPoint`, `<id>_TrackPoint` | `rt3_kit::vehicle::Parts`, `Assets::built` |
| the texture's family | `short` when a resource of that name opens; else `id` by four tests; else `short` | `rt3_kit::vehicle::texture_family` |
| the lengths | two points per type in `LengthPoint`: the couplers; vehicles placed half a length apart, coupled | `TrainInput::lengths`, `VehicleModel::length` |

## Measured on the installation

Producer: `rt3ctl models corpus --json` (`vehicles` and `buildings` in the
artifact); the same numbers are asserted by `rt3ctl`'s `model_vehicles` and
`model_scale` tests.

### The catalogue, by the executable's rules

- 145 `.car` records: 66 engines (kind 2), **33 tenders** (kind 3), 37 cars
  (kind 1), 4 of kind 0, 4 of kind 4 and 1 of kind 5. **All 145 have a body**
  and a texture chain; **132 have a `LengthPoint`**. The 13 without one are
  exactly the thirteen engine files the executable's own loader sets aside
  for a second pass (`242_a1_l`, `242_a1_t`, `u1l`, `u1t`, `gp35l`,
  `class_460`, `class_p8l`, `class_p8t`, `class_a1l`, `class_a1t`,
  `class_qjl`, `class_qjt`, `zephyrl`): a train of one of those keeps the
  declared geometry.
  **Correction (2026-12-23, #394):** these thirteen are in `rt3_Expansion.PK4` with all
  their points and textures, which the view now opens. And the front of a vehicle's model is the
  *lesser* end of its axis, not the greater as below: locomotives were drawn backwards
  ([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)).
- At most 3 trucks and 16 wheel sets on one type (`AMD103L`: 2 trucks, no
  wheel sets; `BigBoyL`: 2 trucks and 6).
- The texture's family is the `id` for 126 types and **the `short` name for
  19** — the two differ where a type has a texture under another name
  (`242_A1L` → `242_A1_A.dds`; the engine and its tender `242_A1T` share it).
- **Every tender is one engine's, and every engine paired with a tender has
  exactly one**: 33, 33, 33, by the rule that the tender's `id` is the
  engine's with the last `L` turned to `T` (`PlanetL`/`PlanetT`,
  `AMER440L`/`AMER440T`, `beuth222l`/`beuth222t`). The 33 engines without one
  include the diesels and electrics (`AMD103L`, `GG1L`, `GP7L`, …) and the
  special engines without a `LengthPoint`.
- All 66 `.lco` records have a `.car` whose `id` is the `.lco`'s name, which
  is what a session calls its locomotive.

### The point models are data, not shape

Each is two meshes of one vertex, a front and a rear point on the vehicle's
axis (`+` forward), in thousandths of a model unit:

| type | `LengthPoint` front, rear | `TrackPoint` front, rear |
| --- | --- | --- |
| `PlanetL` | 6426, −9515 | 2140, −4195 |
| `PlanetT` | 8189, −8354 | 4068, −2244 |
| `BoxA` | 7589, −6194 | 3045, −3029 |
| `AMD103L` | 42901, −43564 | 27500, −26250 |
| `BigBoyL` | 53660, −55697 | 19376, −22579 |

The `LengthPoint` points are the couplers: a `Planet` reaches 15.9 units from
coupler to coupler and its tender 16.5, a `BoxA` car 13.8, a `Big Boy` 109.4.
The `TrackPoint` points are the wheel sets' places: for 29 of the 53 types
  with wheel sets a point is within 0.1 of a wheel-set model's origin
  (`PlanetL`: `bogie3` at 2.147, `bogie1` at −4.216).

### The wheel quad fixes the texture's orientation

The coordinates are used **as stored**: `v` runs down the image. The wheel set
`PlanetL_bogie1` is a diamond 5.2 units across whose coordinates centre on
**(0.79, 0.38)** — the place of the small orange wheel in the `PlanetL`
atlas, counted from the top; the body has no face in that corner. Turned
over, the quad lands on a riveted plate below the wheel, which is what an
earlier build drew. (The flip was adopted on 2026-12-16 by eye, from a
station that looked right with its atlas upside down; it is corrected here.)

### Buildings

190 `.bty` records: **190 have `<names[2]>_body.3dp` and 190 have a texture
chain under `names[4]`** — `ClpbrdStations` for the three `Clpbrd` stations,
`TudorStations`, `KyotoStations`, the singular `SoWestStation` and
`RadioStation`, `Hotel`, `PostOffice`. 113 of the families end in `s`. The
two texture archives share no entry name (1,464 and 295), so the order they
are searched in does not matter.

### A model unit is a world unit, to within about a tenth in the middle

For every building type that has a footprint grid and a body model — 182
types, 364 half extents — the box of the model's first mesh against the box
of the grid's obstacle samples (at the declared size of a sample, `92 / 48`),
along each axis:

| | Model's half extent over the grid's |
| --- | ---: |
| least | 0.343 |
| middle | 0.906 |
| greatest | 1.607 |
| within 15 % of one | 195 of 364 halves |

The models' boxes line up with their grids' axes and are of the same size: a
model unit is a world unit, **declared on this**. Just over half the halves
are within 15 % of one; the three station styles' small bodies have ratios
0.914 and 0.840 (`ClpbrdStationSml`), 0.991 and 0.847 (`ClpbrdStationMed`).
Every body model's origin is (0, 0, 0) (the stations, `Hotel`,
`PostOffice`, `BigBoyL`, `BoxD`, `AMD103L`, `PlanetT`); the parts' are their
pivots.

### Every face is wound with its own normals

For each face of the models drawn, the cross product of its winding and the
sum of its corners' stored normals agree on every face: 406 of 406
(`PlanetL_body`), 46 of 46 (`boxA_body`), 108 of 108 (`ClpbrdStationSml_body`
and `PlanetT_body`), 497 of 497 (`BigBoyL_body`), 662 of 663 with one flat
(`TudorStationLrg_body`). By the 3D view's rule a face is seen from the side
that product points to, so the faces are drawn as wound.

## Buildings and towns (the visual plan's V4)

Added 2026-12-22. Placement is presentation only: a placed model is no
obstacle, is not picked, is in no digest and is not saved.

**What the maps hold** (measured on the 41 maps of `maps/`):

- 627 placed buildings, and **every one names a `.bty` record by its
  `names[2]`**: 627 known, 0 unknown; no two of the 190 records share that
  name. A 515-building save (`RT3_TRACK_SAVE`) is 515 known, 0 unknown.
- ***Go West!* holds one building**, a `Port` east of Boston. The towns'
  own buildings are not in the map file: the original's fresh game shows them
  (the private captures `69-go-west-ready` and `72-go-west-station-preview`),
  so it makes them when the game starts. How it does is not read (gap); the
  cities' nested records name what a city may hold
  ([gmp-cities-v1.md](gmp-cities-v1.md)), not where.
- A building's saved elevation is the ground at its place for most types (the
  middle difference is 0; trackside towers on slopes differ), but **every one
  of the 9 `Port`s is saved 70 units below it**. A `Port` is therefore set 70
  units below the ground at its middle, and its piles go into the water;
  every other type stands as a station does.
- The Boston port corroborates the heading: turned as footprints are, its
  pier (the model's `+x`) ends over water and its other side reaches land.
  Turned half round, the pier would lie on land.

**The town marker is declared**, geometry and rule. The map gives no place,
number or type for a town's houses, so none of the original's models is used:
the marker says that a town is here and stands for no building of the game,
and for no industry.

- Three authored gabled houses, about the size of the shipped dwellings, on
  one street plan of 18 places turned differently for each town. The middle
  stays open.
- It is drawn for a session's place with no dwelling of the map's own (a
  type named `<style>House<number>`) within five terrain cells. A `Port`,
  `SchoolHouse` or `Warehouse` is not a dwelling.
- A place in the plan stays empty in the water, on a footprint or on laid
  track; the other houses do not move. **The player can build where a house
  stands**, and the house gives way.
- It is drawn without an installation and with `--boxes` too, in the 3D view
  only.

**Distance.** Outside the frame, or under 3 pixels across, a building keeps
its declared box and a marker's house is left out. A station is always
placed. A family's texture is read once and shared by its types.

**Time**, release build, 800 × 446, one cloud machine, one frame each: Boston
14 ms at the Game zoom and 12 to 13 ms closer in, 19 ms with a station built;
Buffalo 6 to 9 ms. At the densest place of the 515-building save: 27 ms at
Game (19 ms with the declared boxes), 34 ms at Region (26 ms).

## Declared

- **Placement.** A vehicle's model stands with its origin behind its
  vehicle's front by the type's front coupler, facing along the line, with
  its lowest vertex on the rail: the wheel sets are the lowest part, so the
  wheels stand on the rail. A tender stands behind its engine on a straight
  line, its front coupler at the engine's rear one. A station stands at its
  footprint's centre, turned as the footprint is, on the ground at its centre,
  as in the original ([gpu3d-v1.md](gpu3d-v1.md#the-ground-under-buildings), 2026-12-28;
  before that on the lowest ground under it). Nothing is scaled.
- **A tender is found by its name** (`…L` → `…T`): the executable's own
  pairing was not read.
- **A building's model and texture are its record's `names[2]` and
  `names[4]`**: a rule of the data, total over the 190 types; the
  executable's building loader was not located.
- **A train whose names no record answers to keeps the declared geometry**,
  boxes of 24 with a gap of 4.

## Checks

```sh
cargo test -p rt3-kit vehicle              # the rules, on names alone
cargo test -p client-core --lib scene      # coupled lengths, a pose behind the front
cargo test -p raster3d --lib               # the textured triangle
cargo test -p raster3d --test models       # a committed synthetic model: two golden frames
cargo test -p rt3play --lib assets         # the conversion and the lengths
cargo test -p rt3ctl --test model_vehicles # the executable's rules over the catalogue
cargo test -p rt3ctl --test model_scale    # the model unit against the world unit
cargo test -p rt3play --test session_models  # the models on the fixture's map
cargo test -p rt3play --test world_buildings # known, unknown and station; the town marker
cargo test -p rt3play --test go_west_towns   # Boston and Buffalo, the port, built stations
make evidence-check                        # includes three-dp-corpus-v1.json
```

- `raster3d`'s unit tests: each sample takes the texel under it; a face is
  shaded and a texel under the alpha cut is left out and keeps no depth; a
  coordinate past the image wraps onto it; a textured face obeys the winding
  and the depth rules against flat faces both ways; a clipped face keeps its
  coordinates; the image chosen is the largest whose texels are still a
  pixel wide.
- `raster3d/tests/models.rs` (no fixture; cannot skip): a committed cube in
  the decoded layout beside a station's footprint and a train pins two
  frame hashes (`138f4e06…` at the preset, `9ddbfcc0…` from the south at 45
  degrees); the model is on more than 300 pixels of each of its four
  colours; the boxes it stands beside are there without it and gone with
  it; the 2D frame is the same with and without it; a transparent texel
  shows the ground behind.
- `rt3play/tests/session_models.rs` (install-backed): the fixture's session
  is played twice from a fresh pair, once with the installation's models
  and once without, to the same state digest, buying a `Planet Loco` with a
  `Boxcar`; at the train more than 200 pixels differ and the declared boxes'
  pixels fall to under a tenth; at a station more than 500 differ, and the
  declared roof is there without the models and gone with them.

- `rt3play/tests/world_buildings.rs` (no fixture; cannot skip): two known
  types, an unknown one and a station of an unknown type each have their own
  silhouette, by colour and by size, and the unknown one is never the
  station; the marker's houses keep off water, footprints and track.
- `rt3play/tests/go_west_towns.rs` (install-backed): Boston and Buffalo have
  at least 6 houses each, the port has its own model with its foot under the
  water, a station built beside each town has the station's model on the
  axis it was built with, and drawing changes neither the digest nor the
  track site.

**Made to fail first.** With the default station's model given to every type
without one, as the loader had it for stations, `world_buildings` fails on
the unknown type ("drawn as the station: true"). With a transparent texel drawn, two tests fail; with
the two texture coordinates swapped, three fail in `models.rs`, the golden
frame among them. The mip choice was first written inverted and its own test
caught it; the scale comparison first divided the models' positions by 32
and its test caught it.

## Open

- Whether a transform scales a model in the original's draw path (none found
  in the loader) and whether a model unit is exactly a world unit.
- Where the original takes a type's track length from, what the `TrackPoint`
  is used for, and the rods, the drive wheels, the lights and the smoke of a
  steam locomotive. The tender is placed on a straight line behind its
  engine, not on the curve.
- A train's names are free labels in the engine's `BuyTrain`; the train tool
  offers no catalogue names yet, so a player has to know them.
- The cargo icons and cargo models a car type has (32 each at most) are not
  drawn; the special engines without a `LengthPoint`.
- How the original fills a town with buildings when a game starts, so what
  the marker stands in for.
- The face's last word, a light's six floats and the `*_anim.3dp` container
  are read and not used ([three-dp-v1.md](three-dp-v1.md)). Shading is flat
  per face; the models' own corner normals are not used.

## Dependencies

`rt3play` gains `rt3-kit` as a dependency (it had it for tests only): to
read the archives, the models, the textures and the catalogue. `rt3-kit` has
no dependency of its own (`cargo tree -p rt3-kit --edges normal` prints the
crate alone); `engine` and `rt3-kit` are untouched by any graphics
dependency — the one new graphics code is in `raster3d`, which depends on
nothing outside the workspace. (Since 2026-12-24 `rt3-kit` has one, `sha2`:
[decision 0009](../decisions/0009-sha2-in-rt3-kit.md).)

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
make evidence-check                 # includes three-dp-corpus-v1.json
cargo test -p raster3d
cargo test -p rt3play --test session_models
cargo run -q -p rt3ctl -- models corpus --path "$RT3_HOME" | grep -E '^(buildings|vehicles)'
```

— Implementer (zai-coding-plan/glm-5.4)
