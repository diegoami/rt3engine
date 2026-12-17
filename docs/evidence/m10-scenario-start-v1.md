# Starting a session from a shipped map (v1)

Claim level: the **year words** are **measured on the installation** and the
reading of them as a start year is **declared** on that measurement and on a
fresh native game; the starting cash, the month and the empty start are
**declared**. Established 2026-12-17, milestone 10 claim C4, issue
[#281](https://github.com/diegoami/rt3engine/issues/281). Implemented in
`GmpMap::year_words` and `GmpMap::start_year`
(`crates/rt3-kit/src/map.rs`), `Session::from_map`
(`crates/engine/src/session.rs`), `start_map_session`
(`crates/rt3ctl/src/boot_cmd.rs`) and `rt3ctl sim session init --map`
(`crates/rt3ctl/src/session_cmd.rs`). The checks are
`crates/engine/tests/map_start.rs`, `crates/rt3ctl/tests/scenario_start.rs`
and `crates/rt3play/tests/map_start_3d.rs`. Nothing here claims that the
original starts a scenario this way.

## The year words

The map record's extent words 2, 3 and 4 (record offsets `+0x10`, `+0x14` and
`+0x18`; file offsets `0x14`, `0x18` and `0x1c`, after the version word) hold
three years. Over the 40 version-9701 maps of the installation:

- the first is never above the third and the third is never above the
  second; the three are equal in 28 maps (*Go West!* 1840, *British Isles*
  1829, *Britain* 1840, *Germantown* 1850) and differ in the other 12
  (*Chicago to New York* 1900, 1910, 1905; *Tex-Mex* 1950, 2000, 1993;
  *South East USA* 1830, 1845, 1835);
- the tagged calendar's own start year is a template (1830 in 29 maps, 1870
  in 9, and 1867 and 1941 in one each), not the year the maps name: it is 1830
  for both *Go West!* and *British Isles*.

**Declared reading.** The three words are the earliest, the latest and the
default start year, and the session starts in the third. Where all three are
equal the reading is the only one the words allow, and it matches the one
fresh start recorded: a native *British Isles* game began in January 1829
([gmc-save-v1.md](gmc-save-v1.md), [controlled-save-diff-v1.md](controlled-save-diff-v1.md)).
Where they differ, the choice of the third is an assumption (open: no
original game started from one of those maps has been recorded; the
executable's reader of the record can settle it). The month is January and
the day the first, as in the recorded fresh start.

## What a map start is

`Session::from_map(world, start_year, rules)` is a session with:

- **the world and the economy as the map gives them**: the terrain, the city
  and building counts, the cargo catalogue from the installation, and the
  economy of the M5 kernel on them. The track site holds the map's
  buildings as obstacles.
- **the calendar at the start year**: `ScenarioStart { year }`, in the boot
  digest as `scenario-start <year>`. A date is the start year's January
  plus the session's months (the client shows it in claim C7).
- **the player's company with the declared cash**: 250,000
  (`SCENARIO_START_CASH`), the private capital the scenario guide gives
  *Go West!*. The map does not decode a starting cash; building costs
  nothing in this release, so the cash does not block play. No investor
  capital is modelled.
- **no track, station, train or consist**: the player has no route and no
  consist until a `BuyTrain`, and `AssignSchedule` is refused as
  `UnknownTrain` until one is bought and as `StopNotOnChain` until stations
  exist (claim C5). **No competitor runs**, since the competitor v0 policy
  runs a boot path and a map start has none.

The boot digest covers the world, the terrain, the year and the rules
(cash included), and says `route none` for the missing route, so a map start
differs from any save-backed start. `SESSION_VERSION` stays 5: the digests of
every save-backed session are unchanged, byte for byte. A replay from an
empty log reproduces the start, the first order lands at tick 0, and
`reset` returns to the start.

The accessors `path`, `schedule`, `consist` and `player_consist` are
`Option`: they are `None` for a map start.

## The command and the pair

```
rt3ctl sim session init --map "Go West!" --months N [--seed N]
      --checkpoint C --log L [--path ROOT]
```

`--map` names a file of the installation's `maps` directory, with or without
`.gmp`; a path, a name with a separator or a control character, or `--save`,
`--station` or a `--saved-*` option with it is refused, as is a missing
`--months`. The checkpoint's `boot` object holds `map` (the name) and
`map_sha256` in place of `save` and `save_sha256`, and nothing a save start
alone takes (`stations` empty, `saved_consist` and `saved_route` false); a
checkpoint names exactly one of a save and a map, and resume refuses the
installation's map if its SHA-256 differs (`MapMismatch`). The pair is the
M9 pair in every other way: the log, the order lines, `recover` and `resume`
work unchanged ([session-checkpoint-v1.md](session-checkpoint-v1.md)). The
window host opens it: it has no saved track to draw, the map's own station
buildings, and the 2D and 3D views over the same session.

## *Go West!*, read

| What | Value |
|---|---|
| year words | 1840, 1840, 1840 |
| tagged calendar | 1830 (a template) |
| city records | 59: 24 region markers (slots 1 to 24) and 35 cities |
| Boston | slot 25, column 340.4, row 99.0 |
| Buffalo | slot 60, column 6.3, row 148.9 |
| company records | 0 |
| player records | 4 |

## Gap: the region markers

Every city collection holds 24 **region markers** among its records: in
*Go West!* the slots 1 to 24, all at column 4 of the map and the odd rows 1
to 47, labelled `Water`, `NW - Fruit` ... `Mountains` ... `Region 15` to
`Region 23` (the editor's region names, [gmp-cities-v1.md](gmp-cities-v1.md)).
They are not cities, in every one of the 40 version-9701 maps: the first 24 records, and the only ones at column 4. The session's world counts them in `city_records`
(59 for *Go West!*, 35 cities) and the economy takes them as cities. What a
region is for (the industry weights it holds) is open; a client or a rule
that needs the cities of a map filters the slots whose column is 4.0, as the
test does, until the records are told apart by a field. The effect on the
economy of counting them is not measured.
