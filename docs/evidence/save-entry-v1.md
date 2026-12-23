# Original-save entry (v1 — declared boot)

Claim level: **declared save entry**. The run starts from an original
version-9701 save's own terrain, city and placed-building collections, track
graph and station records; the economy seed, the companies' cash, the consist,
the station labels and the competitor policy are declared, and every field the
engine cannot read yet is reported. Established 2026-11-29, milestone 8,
claims C1–C4, over the save container in [gmc-save-v1.md](gmc-save-v1.md), the
declared track graph in [rail-v1.md](rail-v1.md), the economy in
[economy-v1.md](economy-v1.md) and the joined session in
[observer-v1.md](observer-v1.md).

## The command

```sh
rt3ctl sim boot --save <file> --months <n> [--seed <n>] \
    [--station <slot>:<label>]... [--path <install-root>] [--calendar] [--saved-consist] [--saved-route] [--saved-position] [--json]
```

The save is read only. Its `source_map` basename must resolve to a readable
version-9701 map under `<install-root>/maps`; the map names the scenario, while
the terrain and the city and building records come from the save. The run is
refused, with a named reason, for a save of another version or with an unproven
section, a source map that is absent from the installation or unreadable, a
save whose track yields no path, a save whose car and train records do not match
the declared consist (one train carrying the declared cars — the consist is
declared, not decoded), and a zero-month horizon.

## Fixture and run

The populated private fixture (`RT3_TRACK_SAVE`, `b1.gms`, British Isles,
SHA-256 `2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a`),
saved after one month with Great Republic and a Bath–Gloucester line:

| Taken from the save | Value |
| --- | ---: |
| Source map | `British Isles.gmp` |
| Terrain | 321 × 513 |
| Cities | 68 |
| Placed buildings | 515 |
| Companies | 3 |
| Players | 3 |
| Station records | 3 |
| Car records | 4 |
| Train records | 1 |
| Track pieces / edges | 61 / 60 |

Declared: station slots 0 and 1 labelled `Bath` and `Gloucester`, the stops at
the path start and end, the typed `PlanetL` locomotive with the first four
catalogue cars, seed 0, 30 ticks per month, 24 months, initial cash 0.0, and
the competitor v0 policy (first trip tick 300, interval 300).

The bounded run starts at digest
`2f496c40f69099f4ce7f38aa00f75c8e3ea5077126eea12e45471133c8d48390` and ends
at **tick 720 / month 24** with digest
`a7d7dbbc4c9284954f11ff63a4dd276bec743e56c7b09fccb08cfd2f9269ab99`.
`docs/evidence/save-entry-v1.json` holds the full report, including each
month's digest; a second run of the same save and seed reproduces the report
byte for byte, and a changed seed changes the run.

## Capability and gaps report

`--json` emits the report with `save` (source map, SHA-256, size), `used` (each
field above), `declared` (every input the command supplied), `missing` (each
field the save carries that the engine cannot read yet), and the start, monthly
and end digests. The gaps are fixed by the report's own list:

| Field | Cause | Issue |
| --- | --- | --- |
| `calendar_date` | the save's date fields are not decoded; the run starts at month 0 | — |
| `company_finance` | company records expose only names and founding years; cash, revenue and costs start from the declared rules | — |
| `company_binding` | the save's companies are not bound to the player or competitor | — |
| `cargo_state` | cargo stocks and prices are not decoded; the economy starts from the declared initial stock and seed | — |
| `consist_types` | car and train record fields are not decoded; the consist is declared and matched to the record counts (4 cars, 1 train) | [#62](https://github.com/diegoami/rt3engine/issues/62) |
| `station_identity` | station record names, positions and the station-to-path link are not decoded; slots, labels and stop distances are declared | [#62](https://github.com/diegoami/rt3engine/issues/62) |
| `rail_fields` | piece orientation and endpoint fields remain open; the path comes from the declared track-graph rule | [#62](https://github.com/diegoami/rt3engine/issues/62) |
| `player_state` | player records expose only names; the run's player is the declared player company | — |
| `ai_state` | the save's AI state is not decoded; the competitor runs the declared v0 policy | — |
| `campaign_state` | the save's campaign objectives and progress are not decoded | — |

Since 2026-12-23 the money fields themselves are read
([company-finance-v1.md](company-finance-v1.md)). The boot does not use them yet,
so the gap stands as it is reported.

## Optional report dates

`--calendar` uses the save's validated
[scenario calendar](gmp-format-v1.md#scenario-calendar) to date the run. The
saved current date labels tick 0. Each 30-tick month boundary advances that
date by one month of the game's 28-day-month calendar, preserving the day and
time. For the populated fixture, tick 0 is `1829-02-13 03:00`, tick 30 is
`1829-03-13 03:00`, and tick 330 is `1830-01-13 03:00`.

With both flags, `calendar.scenario_start`, `calendar.saved_current` and
`calendar.stored_minutes` give the saved values, and `start`, each `monthly`
entry and `end` carry a `date`. Text output labels the start and each monthly
digest and displays the three saved values. An invalid calendar or a horizon
past year 65535 stops the opt-in run before it emits a report.

The engine still starts at elapsed month 0, so the `calendar_date` gap stays
with an updated cause in opt-in output. The calendar affects report dates
only. The default report and simulation digests are identical to v1.

## Optional saved consist

`--saved-consist` uses the [saved vehicle chain](rail-v1.md#saved-consists)
to build the session's consist. It matches each saved type key against
the installed `.car` identifiers and resolves the lead locomotive's
`.lco` reference by filename stem. The supported chain has one
locomotive (kind 2), an optional immediately following tender (kind 3),
and ordinary cars (kind 1). The flag requires exactly one train that
accounts for every vehicle record. Unsupported chains and missing or
ambiguous catalogue references are refused before a report is printed.

On the populated fixture, the keys are `PlanetL`, `PlanetT`, `FlatA`
and `BoxA`. The session uses the `PlanetL` locomotive and two ordinary
cars, Flatbed and Boxcar. The existing per-car fare rule uses those two
cars. The locomotive and tender account for the other two vehicle
records. The competitor's declared policy uses the same composition
as the player, as in the v1 run.

The JSON report moves the locomotive and ordinary car names from
`declared` into `consist`, which also reports the saved vehicle type IDs
in order and the optional tender ID. The `consist_types` gap drops from
this opt-in report. Text output gives the same locomotive, ordinary
cars and vehicle order. The flag works alongside `--calendar`.
The engine keeps its declared station placement and movement rules.

## Optional saved route

`--saved-route` starts a run at the first saved station and visits each
station in route order. It requires a single train, with attached stations
at both ends of the route. Each station-to-station leg follows the declared
simple path in travel order. The train can reverse at a station. The
headless run uses attached piece origins, joins the legs at their shared
station endpoints, and dwells for five ticks at each station before the last.
A track waypoint constrains travel order within its leg and adds no dwell.
The flag can be combined with `--saved-consist` and `--calendar`.
Explicit `--station` arguments conflict with the saved route.

`--saved-position` starts the boot trip using the single saved train's
[lead-car coordinates](train-position-capture-v1.md) in terrain cells.
The engine projects them onto the nearest segment of the declared path.
If the linked car or its coordinates are unavailable, it uses the train
record's retained anchor and the nearest path point. Either placement
must be within 0.2 cells of the path. A readable lead-car position outside
that tolerance is refused with its distance. The trip starts at the
projected distance at rest, heading for the next stop beyond it. The
declared movement and schedule still determine speed and direction.
The JSON `start_position` reports `basis` (`lead_car` or `train_anchor`),
saved `x`/`z`, the nearest endpoint's path point and piece, `distance`, and
`gap_cells`. Existing checkpoints with `saved_position` and no
`saved_position_basis` replay using the train anchor. New opt-in
checkpoints record `saved_position_basis: "lead_car"`.

The populated save uses Bath and Gloucester, station slots 1 and 2,
on track slots 3 and 8. Its segment covers 57 pieces and about
1,921.557 track-world units. The JSON `route` object records the saved
station names and slots, attachment slots, current destination index,
and simulated path length and piece count. The path count includes revisited
pieces when a route doubles back. The current index is saved
metadata indexed into the complete destination list. When present,
`track_waypoints` reports each waypoint's zero-based `destination_index`
and `track_slot`. The station arrays list station stops. The simulation
begins at the first listed station. The
`station_identity` gap describes the remaining uncertainty about
native station positions. The movement, dwell and company rules are
the existing declared rules.

A malformed route, missing attachment, unsupported target, consecutive
stations on the same piece, or a reversal within a leg prevents an
opt-in run before it emits a report.

The integration check inserts Bath Service Tower (track slot 23)
between Bath and Gloucester in a scratch copy. It verifies a five-tick
departure delay at that intermediate stop and compares the CLI's final
digest with the exercised engine session. It also checks the reverse
station order.

A second scratch copy inserts a direct track waypoint at slot 23.
Its start, monthly and end digests match the two-station run. The
test also checks a waypoint that requires backtracking and a waypoint
used as the initial target. The original fixture destinations are stations.

The return-leg check builds a Bath–Gloucester–Bath route in a scratch
copy. It verifies the five-tick dwell at Gloucester, a direct track
waypoint on the return leg and completion back at Bath. The joined
path visits 113 pieces and covers twice the outbound distance.

## Divergences from the saved state

- The economy runs on the save's **515 placed buildings**, not the map's zero:
  the British Isles map carries no placed building records, so a map-grounded
  run and this save-grounded run are different economies. That is the point of
  the entry, and it is why the end digest differs from the M7 observer's map-
  grounded run.
- The default run uses declared cash, relative time, cargo state and train
  composition. The optional report dates and saved consist are described
  above.
- The default run declares two station labels and uses the full path
  endpoints. The optional saved route uses saved attachments as described above.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo run -q --release -p rt3ctl -- sim boot --save "$RT3_TRACK_SAVE" \
    --months 24 --station 0:Bath --station 1:Gloucester --json
cargo test -p engine --test session
cargo test -p rt3ctl --test boot
make evidence-check
```

## Open

- Save-specific date, company finance, cargo/economy and campaign fields
  ([gmc-save-v1.md](gmc-save-v1.md), *Open*).
- The rail record fields and the station-to-path link
  ([#62](https://github.com/diegoami/rt3engine/issues/62)).
- Save writing is milestone 13 and is not claimed here.
