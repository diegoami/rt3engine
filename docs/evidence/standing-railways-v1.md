# The railways maps start with (v1)

2026-12-23 · [#420](https://github.com/diegoami/rt3engine/issues/420). Implemented as
`rt3_kit::standing` (the records), `engine::standing` (what the engine takes over) and
`engine::session` (`standing.rs`: how it is seated in a game).

Claim levels: **corroborated** where two independent records agree, **inferred** where the
code reads so and nothing contradicts it, **unknown** where neither helps. Addresses are of the
executable, base `0x00400000`. **No original game was run.** What the engine does instead is
under [*Declared*](#declared).

## What stands on which map

All 41 shipped maps of version 9701 were read. On nine something stands. **Nobody owns
an industry on any map**, and no company with a railway has bonds.

| Map, start | Company | Track: pieces | Off the ground | Stations, other buildings | Trains | Cash |
| --- | --- | --- | --- | --- | --- | ---: |
| *Japan Trembles*, 1964 | **the player's**, Honshu Fire | 1,296, all electric; 138 double | 158 steel bridge, 155 tunnel | 7, 10 | 2 electric | $3.34M |
| | Niigata Blue | 237, all double and electric | 21 tunnel | 3, 3 | 2 | |
| *Poland*, 1993 | **the player's**, Polish National Railway | 1,666; 204 double | 22 steel, 47 wood | 6, 8 | 3 steam, of 1973 | $0.47M |
| *War Effort*, 1941 | **the player's**, Gateway Eastern | 6,269, all electric; 965 double | 100 steel, 31 stone, 79 wood, 394 tunnel, 3 overpass | 26, 37 | 2, without stops | $59.7M |
| | USRA Depot Yards | none | | none | 3 | |
| *Eastern Canada*, 1893 | **the player's**, Northernlights Railroad | 36, all double | | 1, 0 | none | $0.90M |
| *Rhodes Unfinished*, 1902 | **the player's**, Trans-African Railway | 75 | | 1, 0 | none | $0.70M |
| *Greenland Growing*, 2050, not offered | **the player's** | 5,626 | 539 steel, 88 suspension, 14 overpass | 15, 39 | 1, without cars | $161M |
| *Southern Pacific*, 1862, not judged | **the player's** | 5 | | 1, 0 | none | |
| | five others | 223 to 640 each | | | none | |
| *East Coast, USA*, 1830 | Atlantic & Southern | 312 | 20 wood | 3, 1 | 2 | |
| | Roanoke Railroad | 243 | 11 wood | 3, 1 | 2 | |
| *Dutchlantis*, 2025 | two that were wound up | 22 and 28 | all tunnel | none | none | |

The two of *Dutchlantis* are wound up, and what they built stands. Two of *War Effort* are too, and nothing of theirs does. Other maps
have companies with money alone, and *State of Germany* three of them to choose from.

**Who owns what** is **corroborated**: the merger of two companies (`0x00427e20`) moves the
word `+0x22e` of a piece of track, `+0x276` of a building and `+0x51` of a train to the other
company, and the pieces of each owner are as many as its own record says ([speeds-and-lines-v1.md](speeds-and-lines-v1.md)). What
the trains of a company cost adds up to the ledger's line for them, to the dollar.

## What the original does with it as a game begins

| What | Level | Where |
| --- | --- | --- |
| **The player takes the company over as it is.** The first player's record names it (`+0x1dd`), and the game's own (`+0x21`) is set to that. Without one the player founds a company. There is no question and nothing is wound up | inferred | `0x00437220`, `0x004377a0` |
| A sandbox keeps the map's company where there is one | inferred | `0x0047d440` |
| The ledger's sums since the founding start at nothing; its yearly columns stay | inferred | `0x00438080`, `0x004241c0` |
| A year of founding after the start is set to the start | inferred | `0x004268e0` |
| The editor has a command that clears a ledger. Some maps were saved without it | inferred | `0x00424180`, called at `0x00466b34` |
| A stop holds a choice for each of eight cars, the least and the most cars, one choice for all, and whether it is a point on the way alone | inferred | `0x004ac6d0`, `0x0041e260` |
| Double track has its own rails for each direction | inferred | `0x0048a620`, `0x0048a660`, `0x004afeb0` |
| A double piece counts twice for miles, one in between once | inferred | `0x0042a250` |
| The track of a company that was wound up can be bought, for two thirds of what its track and stations stand at (this said half, and industry, before #433) | inferred; built since #433 ([mergers-v1.md](mergers-v1.md)) | `0x004ec640`, `0x00424200` |
| What a rival without a chairman does with its trains: it runs them like one with a chairman ([rivals-v1.md](rivals-v1.md), #429) | inferred | `0x00406c10` |

**Overhead** ([money-and-shares-v1.md](money-and-shares-v1.md)) is **corroborated** by *Poland*'s own ledger of three
years: $1.060M, $0.943M and $0.817M by the formula, where the ledger has $1.062M, $0.944M and $0.819M.

## In the engine

New games of maps judged by their own rules have `boot.standing: 1`. A game without that field, *Go West!* and
every map where nothing stands keep their digests.

- **Lines.** Pieces are joined by the links in their records. Where three meet, the two that run straightest are one line and
  the third branches off it, as if the player had laid it so. Every point is where the map has it, to the bit, but for what is under [*sizes*](#what-is-not-taken-over).
- **Structures** stand whether or not the player can build them (all but electric track since #427): steel and stone bridges, tunnels, overpasses, double and electric track. Trains
  slow on them by the original's factors. No station and no branch goes on a ramp, bridge or tunnel; a building may stand over a tunnel.
- **Double track:** trains that meet on it pass each other.
- **Electric track:** electric locomotives are sold to a company that has a wire, and go only where it runs all the way
  (`NoElectricTrack`). Track the player lays has one since 2026-12-28 ([electric-track-v1.md](electric-track-v1.md)).
- **Stations** have their size, serve towns, and hold goods from the first day. Towers and sheds fill up trains that pass.
- **Trains** stand where they stood, with their age and what is left of water, sand and oil, their stops and what each is told to take on.
- **Books:** cash, shares, balances, finished years, salary and overhead are the map's. Track, stations and trains are worth what the map says, and cost upkeep.
- **Undo** never reaches it: `RemoveLastBuild` ends at the first thing built in the game. Since #425 it can be [taken down](taking-down-v1.md). All else is as with what the player builds: join, branch,
  build a station on it, send trains elsewhere, retire them.
- **Counting:** miles, pieces by kind and territory, joined towns and joined territories include it.
- **Other companies' railways** are kept and drawn. Since #429 their companies run them in new games with costs ([rivals-v1.md](rivals-v1.md)), and since #431 they extend them ([rivals-building-v1.md](rivals-building-v1.md)); in older games and sandboxes they do nothing. The player's track may cross one, and neither join it nor run along it
  within 12 units (`OthersTrack`); no station goes on it (`OverlapsOthersTrack`). Nothing of theirs is counted.

**In the window** the first card says what is taken over and what stands beside it. The pointer on track says what it is and
whose. Others' track is brown, on the map of the routes too. Bridges of steel and stone have the original's
models. A tunnel is two plain portals, with dashes over the hill between them.

## What is not taken over

The session counts it (`Session::not_taken_over`), the command line reports it as `not_as_on_the_map`, and the first card says what of it a player would miss.

| What | How much |
| --- | --- |
| A place where two lines lie over each other without a link, moved so that they stay apart | 10 in *Japan Trembles*, by 1/32 of a unit. By links that do not quite meet, the furthest is 0.49 units in *War Effort* and 0.28 in *Greenland Growing*; nothing moves on the other maps |
| Trains without stops: taken over, with four cars, and wait | 2 in *War Effort* |
| Stations that serve no town | 5 of 26 in *War Effort*: three depots, Harrisburg and Richmond. Taken over; not in the session's count |
| Other companies' trains: read, and drawn and run since #429 but for the depots' of *War Effort*, which have no track | 2 in *Japan Trembles*, 4 in *East Coast, USA*, 3 in *War Effort* |
| Track of wound-up companies, which the original sells: since #433 it is for sale here too | 50 pieces in *Dutchlantis* |

Choices for each car, stops without a station, unknown locomotives, joints with another's track and stations off the track are counted too. The five
offered or played maps above with a railway for the player have none.

## Its books, against the original's (2026-12-27)

From the original's own saves of the first minute, 1.05, of *Poland*, *Japan Trembles* and *Eastern Canada*:

- **The three years that run before a game turn the books three times.** What the map has of its running year stands three years back, its finished years behind that, and the three years between have the balances and neither income nor cost.
- **The company is founded in the game's first year**, 1993, 1964 and 1893, whatever the map says (1870, 1830, 1830). So its credit is a young company's.
- **The bank agrees.** *Eastern Canada*'s first loan of $500,000, asked for on the first day in the original and here: 11 % in both, due in 1923 in both, $1,395K in cash after it in both, and a credit of CC there and 3 of 10 here, which is CC. Until `money` 4 it was said to fall from 10 to 1. On *Crossing the Alps* a company two years old has BBB and is offered 12 %.
- Salary, overhead, cash and what the board pays are the map's.

So it is since `money` 4, line for line on those two maps with a past. It matters to one map: the overhead of a year is reckoned from the three before, and *Poland* was given $6,000,000 in its last years. It was charged $258,828 for that in 1994. The original charges $1,000, and so does the engine now.

*Poland*'s first year with nobody at the controls, the original once and four seeds here:

| 1993 | The original | Here |
|---|---:|---:|
| Track, stations, overhead | $225,004, $50,417, $190,726 | the same |
| Trains | $290,182 | $252,518 to $256,702 |
| Fuel | $215,587 | $172,863 to $212,156 |
| Fares and freight | $168,668 | $93,229 to $245,137 |
| Cash in January 1994 | $606,996 | $592,863 to $712,611 |

The map is hard, and as hard as here. *Not known:* why its trains cost a seventh more there; in January and February both charge $19,710 a month, so it comes later in the year, as it would where one runs out of oil.

A game that began before keeps its books as they were.

## Declared

- Until `money` 4 the running year of a map's company began at nothing, its finished years stood as last year's and the years before, and its year of founding was the map's. **None of that is the original's**: see below.
- Trains start from rest. One that stood between stops goes on to its next one.
- A station reaches for towns by its size, small, medium or large: 1, 1.6 and 2.4 times as far as one that the player builds.
- Wires and their masts are drawn on the card since 2026-12-28 ([gpu3d-v1.md](gpu3d-v1.md#tunnels-and-electric-track)). Double track is drawn double since #427 ([building-structures-v1.md](building-structures-v1.md)). The start card counts miles of line; a goal counts double track twice, as the original does.
- Portals, dashes, overpasses and the ends of steel and stone bridges are the engine's own simple shapes. The steel bridge's faces are drawn
  from both sides, since its model has them on the outside alone.
- Mean speeds since the founding count from the start of the game.
- The player's railway can be taken down since #425 ([taking-down-v1.md](taking-down-v1.md)); another's cannot.
- The effect *destroy track* is applied to the player's own too since `events` 2; *earthquake* has nothing to apply ([event-property-v1.md](event-property-v1.md)). *Track pieces that may be built* is since #427.

## The goods of *War Effort*

**The map can be won since 2026-12-28.** Before, its factories worked by the market, got no steel and made nothing, so nobody could win it, whoever played. A new game has `first_loads` 1 in its record; an older one goes on as it was. No other game changes.

**Seen in the original on its first day** (1.05, a new game and its save):

- The player can neither lay track nor build a station: *"That action is not allowed in this scenario."* The one train says *No destination - waiting for a route*. So **the whole game is to give orders to one train, and later to more**, on 26 stations that stand. The briefing: *"you'll be hauling only whatever goods are already available for you at each industry. Train routing and management is key."* The clock shows 6 a.m. on December 11th, 1941, and the last hour is 6 a.m. on December 15th; the rules count that as eight years.
- **The goods lie in the cells of 22 buildings, in whole loads, and nowhere else is any:** ammunition 30, weapons 26, diesel 20, cheese 20, meat 18, clothing 16. For each of the 20 factories that is the number in byte 913 of its record in the map (`+0x391`), without exception; for the two warehouses, where it is 1, it is what their type stores. No other map of the 41 has such numbers.
- Gold asks for 15 loads each of ammunition, weapons and diesel, and 10 each of meat, clothing and cheese. So it takes half to three quarters of all there is.

**How it works** (`RT3.lng` 3723: *"Cargo will only do a one-time generation before the game starts. Cargo prices will not show, and cargo will always board a train."*):

| What | How it is known |
|---|---|
| **Before the game** each building does its work as often as byte 913 says, whatever it would need for it. What is made from something counts in loads, and several ways to make things share the number; a warehouse gives what its type stores | read (`0x00410227`, `0x00410bb3`, `0x00410f16`, `0x00411062`); **the first day here is the original's save, station by station and to the load** |
| **After that nothing is made, used, moved or wasted** | read (`0x00410227`, `0x00450051`) |
| **A train takes whatever lies at the stop,** whatever it earns: ammunition, weapons and diesel before the rest, by how much there is of a load. No passengers, mail or troops board | read (`0x0047fb98`; the three are told by name where `+0x4afb` is set). Seen: four loads of ammunition went from *Petersburg* to *Norfolk*, and the map's page counted them |
| **At the two ports, *New York Crossing* and *Norfolk*, a train takes nothing on.** It puts down what it brings, and it stays there | seen: with four cars allowed at *Norfolk* it went back empty. Read (`0x0047fb8a`): the map has byte `+0x5c9` of these two stations set, and of no other on any map. The switch for it is on the station's window in the map's editor (`0x005069b2`, `0x00506140`) |

**For it the player can say how many cars a train takes at the most,** 0 to 8 at each stop, as in the original ([least-cars-v1.md](least-cars-v1.md)). A new stop has 4 there too.

**Played by orders alone it is won for gold with two years to spare** (`crates/rt3ctl/tests/war_effort_gold.rs`). A script sends each empty train to the goods that count most for the way, by the track, and with them to the nearer port. Nothing is built or bought. What it answers to the map's questions decides. Six starts each, with the storms of `weather` 1:

| First locomotive | The second | Then | Medals | Gold, if any |
|---|---|---|---|---|
| **electric** | near *Pittsburgh* | a third locomotive | **6 gold** | July to September **1946**, 42 orders |
| electric | near *Pittsburgh* | faster trains | 6 gold | September to December 1946 |
| steam | near *Pittsburgh* | faster trains | 5 gold, 1 lost | September to November 1947 |
| steam | near *Pittsburgh* | a third locomotive | 5 gold, 1 bronze | November 1947 to February 1948 |
| steam | near *Charlottsville* | faster trains | 5 gold, 1 lost | March to August 1948 |
| steam | near *Charlottsville* | a third locomotive | 4 gold, 1 bronze, 1 lost | July to November 1948 |
| electric | near *Charlottsville* | either | 12 bronze | none |

An earlier script that went by straight lines won just before the end, and found *Pittsburgh* the worse choice.

### A walkthrough

A train goes through its stops from the first to the last and begins again, so one long list is a whole plan. Two of them, a new game from the
start screen (seed 7), each train given its stops on the day it comes, *Takes at most* 8 at every stop, any cargo, and nothing said to a train again:

| Medal | Answers | First train | Second train | Third train |
|---|---|---|---|---|
| **Gold, August 1948** | electric; near *Charlottsville* (August 1943); a new train (May 1945) | *Roanoke*, Norfolk, *Philadelphia*, New York, *Baltimore*, Norfolk, *Petersburg*, Norfolk, *Danville*, *Lynchburg*, Norfolk | *Winchester*, *Washington*, New York, *Lynchburg*, Norfolk, *Salisbury*, New York | *Washington*, Norfolk, *Baltimore*, *Dale City*, New York, *Harrisonburg* |
| Bronze, December 1948 | electric; near *Charlottsville*; faster trains | *Philadelphia*, New York, *Baltimore*, *Philadelphia*, New York, *Dover*, *Salisbury*, New York, *Allentown*, *Lakewood*, New York | *Richmond*, *Petersburg*, Norfolk, *Washington*, *Dale City*, Norfolk, *Harrisonburg*, Norfolk, *Lynchburg*, Norfolk, *Roanoke*, *Danville*, Norfolk | |

The bronze is a plain plan, thought out from what lies where: the first train has the north and the second the south, each to its own port. The gold was
found by a search over some thousands of plans and is not to be seen by eye. It was played by the mouse from the start screen to the medal, and
`window_standing.rs` plays it again; the bronze was played by orders alone. Both hold for this version and seed: with orders given a month later the
trains are elsewhere, which was not tried.

**The pace is the original's.** The same first trip in both, in months of the map's eight years (an hour of its clock is a month):

| | At *Petersburg* | Leaves it | At *Norfolk* |
|---|---|---|---|
| Original | 1.4 | 2.0 | 4.1 |
| Here | 1.3 | 1.9 | 4.0 |

For that a train that stood without stops drives to its first stop from where it stands, as in the original. *Declared:* it does so on this map alone (`first_loads` 1). In all other games such a train begins at its first stop, as before.

**In the window** all of it goes by the mouse: the stops of the train that has none, its cars at each stop and its cargo, tested on this map (`window_standing.rs`). The page of a train's cargo names all cargoes here, in the original only the six that the map has.

*Not here:* the clock with hours, and that the map has nothing to do with money. Its company pays for its trains and track, and has enough to the end: $59.7M at first, and some $1.2M less each year.

## Times

Opening a game took as long as before, the mean of three, before and now: *War Effort* 0.70 and 0.74 s, *Japan Trembles* 0.61 and 0.64,
*Poland* 0.86 and 0.85, *Southern Pacific* 1.72 and 1.84, *Italy* 0.82 and 0.85. A first picture takes up to 32 ms (*War Effort*, whole map), the next ones 2 ms, and the first of a new month up to 28 ms (*Southern Pacific*).

## In the real program

Replayed by `tools/x11-journey.py` with pointer events alone, 2026-12-24, every check passed. *Eastern Canada* begins with the card of what is taken over
and sends its train to the station that stood at Montreal. Nothing ran on Windows.

| Program | Journey | Checks |
| --- | --- | ---: |
| Linux | *Eastern Canada*, 800 × 600 | 69 of 69 |
| `rt3play.exe`, Wine 9 | *Eastern Canada*, 800 × 600 | 69 of 69 |
| Linux | *Go West!* with costs, 800 × 600 | 53 of 53 |
| `rt3play.exe`, Wine 9 | *Go West!* sandbox, 1280 × 960 | 43 of 43 |

Private: the plans, captures and programs are in `rt3drive:rt3engine/evidence/ui-standing-2026-12-24-01/`.

## Checks and commands

`crates/rt3-kit/src/standing.rs` and `crates/engine/src/standing.rs` (the records and the lines), `crates/engine/tests/standing.rs` (a made-up railway for each rule,
with replay), `crates/client-core/tests/session_scene.rs` and `crates/raster3d/tests/track.rs` (drawing), `crates/rt3play/tests/window_standing.rs` (by mouse at
800 × 600), `crates/rt3ctl/tests/standing_railways.rs` (the maps, and a pair saved and resumed), `crates/rt3ctl/tests/playthrough_eastern_canada.rs`
(two games of the version before with their digests). What a script reached is in [scenario-plays-v1.md](scenario-plays-v1.md).

```sh
cargo run --release -p rt3-kit --example standing_railways -- "$RT3_HOME"/maps/*.gmp
cargo run --release -p rt3ctl --example standing_start -- "$RT3_HOME" 3 "Japan Trembles" Poland "War Effort"
```
