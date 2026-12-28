# How a train moves: pull, slopes, water, breakdowns and fuel (v1)

2026-12-23 · [#413](https://github.com/diegoami/rt3engine/issues/413) · step 10b-3 of the
[capability matrix](../scenario-capability-matrix.md). The rules are `engine::pull`, the game's part `engine::session`
(`pull.rs`, `fleet.rs`), the window's `rt3play::host`, `rt3play::words` and `rt3play::chrome` (`routes.rs`).

Claim levels, given for each rule:

- **corroborated**: read in the original 1.05 program by static analysis *and* found in saves of the original;
- **inferred**: read in the program alone. That it does in play what it says there was not seen;
- **unknown**: not found.

No original game was run and no number was fitted. Addresses are the image's (base `0x00400000`). Saves are private.

## In short

A locomotive pulls so many tons of cars for nothing, and each few tons more take a fiftieth of its speed. A slope makes each vehicle on it
heavier, a bend and a bridge take a part of the speed. From rest a train gathers what it can reach in 12 to 57 days, whatever that is, so on most
lines it is still gathering when it arrives. It uses up water, sand and oil by the piece of track, breaks down now and then, and costs more to keep
each year. Before, every train here gathered speed alike and nothing slowed it.

## What it can reach

| Rule | Level | Where |
| --- | --- | --- |
| `speed = top × 0.98 ^ (over / fiftieth)`, at least 1 mph. `over` is what the train drags beyond the locomotive's own weight, its tender's and its free tons | **corroborated**: 22 trains in saves, [below](#against-the-saves) | `0x004a7c10` |
| Top speed, free tons, tons for a fiftieth: the `.lco` words at 34, 38 and 42. A *Planet* 25, 10.1 and 1.7; a *Consolidation* 60, 91 and 5 | corroborated | `0x00461f10` |
| Weights: the last word of each `.car`, for the locomotive, its tender and every car. Goods 5 t to 1849, then 10, 20 from 1900, 40 from 1950; passengers and mail 3, 7, 13, 27. **A full car weighs no more than an empty one**: the loaded weight is read from the `.cgo` and not used | corroborated by the sums of every train there | `0x0041cd60` |
| Age: half a percent more drag a year | corroborated by trains of 3 to 8 years | `0x004a7c10` |
| **Slope**: each vehicle counts by where it stands. `a` is 0.18 of its angle in radians; up, its weight × `(24.5 × a / 90° + 1)²`; down × `12 a + 1`, at least 0.2. The original's *displayed* grade is that 0.18, so its 2 % is a true 11 % | **corroborated**: a train on a true 9 % is held to 41.5 mph of 75, the rule says 41.3 | `0x004aaee0`, `0x004a6f20`, `0x0041ab80` |
| **Bend**: the angles of each vehicle's piece with the pieces before and after it. 0.65 of their mean and 0.35 of the largest, at least 0.6 of that; × 0.4 to 1.5 by the train's speed, × 1.46; at most 80 % | corroborated once: 18.6 mph in a bend, the rule 18.7; the parts by speed inferred | `0x004b0310` |
| **Bridge**: wood leaves half, steel 0.75, suspension 0.9, stone all; the mean over the vehicles | inferred | `0x005f3a50` |
| **No water** (steam): half. **No sand**: a climb counts twice | inferred | `0x004b0310`, `0x004aaee0` |
| **Bad weather**: 0.8 | read, and what makes the weather is held against saves: [weather-v1.md](weather-v1.md) | `0x00435460`, `0x004b0929` |

Text of the original agrees: speed is told to hang on the number of cars, the grade, bends, bridges, *especially wooden ones*, and bad weather
(`RT3.lng` 2172). Its purchase window has a chart of just these speeds by cars and grade (`0x0050fff0`).

## Gathering and losing speed, and stops

| Rule | Level | Where |
| --- | --- | --- |
| **Gathering**: each day a part of what it can reach: all of it in 57, 52 … 12 days by the locomotive's class 0 to 9 (`.lco` at 51) | **corroborated** by four saves of one trip, [below](#against-the-saves) | `0x004b0310`, `0x005f345c` |
| Down a slope the days are fewer: × `30 a + 1`, at least 0.1, with the mean of `a` by weight | corroborated in part: the last of the three stretches falls, and is 16 % quicker | `0x004b0310` |
| **Losing**: what is over goes with a time of 2,257 minutes to 1859, 2,052 from 1860, less later to 1,026 from 1950 | inferred | `0x004b0310` |
| **A stop**: over the last three pieces the speed falls with the way that is left, to 1 mph; at the station it is 0 at once. *Corrected 2026-12-26* ([one-way-timed-v1.md](one-way-timed-v1.md)): this said five, which is how far the train looks for its stop | **corroborated**: 101.0 units in two runs of the original | `0x004aa590`, `0x004ae250` |
| **Standing**: `(3 + 4 × loads) × 1,152` minutes to unload, varied by a quarter, for a train that came in; 8,064 for the first car loaded and 3,456 for each more. All × 1 in 1850, falling to 0.33 in 2000 | inferred | `0x004adf30`, `0x004ac6d0`, `0x00434130` |
| Speed to way: `mph / 24,000` of a terrain cell (92 units) a minute | corroborated within 1 % ([train-cargo-v1.md](train-cargo-v1.md)) | `0x004b0310` |

## Water, sand and oil

| Rule | Level | Where |
| --- | --- | --- |
| A piece of track takes 0.0022 of the water (steam alone) and 0.00082 of the oil; and 0.0123 of the sand for each radian it climbs or falls | **corroborated: exact** after 34 pieces: 0.9252 and 0.9721 left; the sand fits the line | `0x004afa10` |
| Below 0.6 a train stops at the next tower (water and sand) or shed (oil), 4,320 minutes before and after at a tower, *corrected 2026-12-26:* 7,200 before and none after at a shed, and is filled in up to 14,400 and 18,720 minutes, with the factor above | inferred; the stops counted in a save agree ([service-buildings-v1.md](service-buildings-v1.md)) | `0x004b10d0`, `0x004acf90`, `0x004a7a30` |
| The computer's companies use less, and gather speed 1.3 times as fast | inferred. A human's does not | `0x004afa10`, `0x004b0310` |

## Breakdowns

`0x004ac460`, `0x004afa10`, `0x004af8a0`, `0x004b10d0`; inferred, but for the number.

- **The chance on a piece of track** is `0.000238 × (30 + age) / 30 × (150 + tons of cars) / 200 × make`. `make` goes by the reliability of the
  `.lco` (at 59), from 4.5 for 0 over 1 for 5 to 0.075 for 10. It is × (2 − oil), × 3 without oil, × 1.2 without water, × 0.6 in the second year; none in
  the first and to the middle of the second. A caboose halves it ([caboose-v1.md](caboose-v1.md)). It is drawn every 40 pieces.
- **What happens:** the train runs out and stands, 13 days and 16. Others do not get past it. Then it goes on.
- **A crash:** of a locomotive over three years old 14 % of the breakdowns to 1919, 11.9 % to 1969 and 9.8 % later, less with more than 20 trains. The train is then gone.
- **Number: corroborated in size.** *Tutorial 2*'s ledgers have 10 in eight years for two companies, the rule gives 13 on their own lines.

## What it costs

| Rule | Level | Where |
| --- | --- | --- |
| **Upkeep** × `(1 + 0.04 × age)²`, a 48th each week; three times that without oil | **corroborated: exact to the dollar** in 52 of 53 whole years of eleven trains | `0x004aead0`, `0x004ac250` |
| **Fuel**, each week: `pieces run × tons, all of it × price × 0.031 × (1 + 0.01 × age)²`. Prices are the `.lco` words at 71, from 1 to 10 | **corroborated**: exact for one train of known way ($239), and within a tenth over eight years | `0x004aead0`, `0x004a6e70` |

Steepness costs no fuel. **Correction to [money-and-shares-v1.md](money-and-shares-v1.md):** what it called *cells moved* are pieces of track.

## Against the saves

`train_motion_against_saves` puts the rules on the track each saved train stands on, each vehicle on its own piece. *Reach* is what the save's train could reach where it was
asked last, up to ten units back.

| | Reach in the save | The rule |
| --- | ---: | ---: |
| *Planet*, 2 cars, up 1 %, four places | 24.436, 24.522, 24.727, 24.999 | 24.436, 24.482, 24.727, 24.999 |
| the same in a bend, up 1.5 % | 18.607 | 18.733 |
| *Stirling*, 4 cars, 7 years old, up 9 % | 41.485 | 41.300 |
| *Stirling*, 5 cars, 47 t, 7 years old | 73.471 | 73.462 |
| *Duke Class*, 4 cars, up 1.4 % | 49.997 | 49.871 |
| twelve others, 25 to 100 mph | | within 0.01 |
| *DD080-X* of 790 t in a bend | 117.299 | 109.939 |

**21 of 22 are within 0.7 %.** The last stands at the start of a bend, where ten units back are another piece.

**Gathering speed**, from three pairs of saves of one trip of that *Planet*, whose lead car says how far it came:

| From to | Way, in cells | The rule | The save |
| --- | ---: | ---: | ---: |
| 13.79 mph on | 0.397 | +0.247 | +0.248 |
| 14.04 mph on | 2.625 | +1.546 | +1.544 |
| 15.58 mph on, the end falls | 3.120 | +1.67 on the level | +1.93 |

### Years of a railway

`express_railway_against_save --moved` lets *Tutorial 2*'s twelve trains run over the save's own pieces by these rules, stop at its towers, and carry what the freight model
has. Means of 24 seeds beside the ledgers of the original:

| | Company 1, 1871 to 1878 | Company 2, 1872 to 1878 |
| --- | ---: | ---: |
| Mean speed, mph: ledger / rules, first three years | 25.5 / 28.4 | 27.4 / 28.4 |
| the same, later years | 20.4 / 24.8 | 18.1 / 27.5 |
| Fuel, $K a year | 85.5 / 79.0, −8 % | 76.6 / 83.9, +10 % |
| Breakdowns in all | 7 and a crash / 6.6 | 2 / 6.1 |
| Express, $K a year | 574 / 582, +1 % | 239 / 240, 0 % |
| Freight, $K a year | 155 / 164, +6 % | 145 / 156, +8 % |

With the ledger's own speeds the last two lines were +20 and +21 %, +4 and +6 % ([express-v1.md](express-v1.md)). **Speeds agree within a few percent while the lines
are empty, and the rules are a fifth to a half too fast later.** What the example leaves out fits that: trains that wait for each other on one track, and those of company 2 that were sent
elsewhere. Which of the two it is was not shown. Nothing was changed for it.

## In this engine

- **New games beside *Go West!*** have it: the checkpoint has `pull: 1`. Games without the field run and end as they did; two of the version before are pinned in
  `playthrough_eastern_canada.rs`. `pull`, the locomotives and cars of the installation, is in the boot digest; what each train takes along is in the state's.
- **Applied, all together**: weight, slopes, bends, bridges, age, gathering and losing speed, the approach, the time at stations, water, sand and oil, breakdowns and
  crashes, upkeep by age, fuel. The engine's own cost of a trip is gone.
- **Slope and bend of a line.** Our track is a line of points. Rails are laid over each path as for its price ([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md#what-track-costs-here)), from where
  older track ends. A train's way is cut into equal pieces of at most 33.3 units; the slope of one is the angle between the rails at its ends, its bend the angles of the straight lines between those ends. Steepness comes out as the original's: in *Japan Trembles* half of the
  original's pieces are under 3.5 % and one in twenty over 28 %, of ours 4.1 and 28.5 %.
- **A tick is a day less an hour**; within it speed is worked out in 16 steps. Powers and angles use square roots alone.
- **A train too heavy for a slope never stands**: it creeps at 1 mph, 5 units a day, as in the original.
- **Meetings, waits, builds and Undo** work as before. Nobody gets past a train that has broken down.
- **Events** act on power, speed, acceleration, reliability, water, sand, oil and time at stations. **Two slips of the original are kept:** an event that adds 1 to a kind's *acceleration* makes it 1 % quicker,
  not a class; and one on *fuel* does nothing, for the sum for all kinds is multiplied by that for the one kind, and no shipped map has both (inferred).

### In the window

- **Before the purchase**, for the locomotive that is chosen: miles an hour with 2, 4, 6 and 8 cars of goods of the year, level and 2, 4 and 6 % uphill (as the original shows grades and as the track tool does; true percents until 2026-12-28), that its keep grows, and how often
  it breaks down.
- **Two buttons give the train 1 to 8 cars**, the original's largest number. The original has that choice for each stop.
- **A train's pane** says *22 of 60 miles an hour: it gathers speed, and it climbs*, or what else holds it: its cars, a bend, a bridge, no water, a stop for water, a breakdown. A banner tells of breakdowns and crashes.
- **The track tool** says what the steepest part of a draft means for the train the player would buy now.

## Declared

- **Every station does a tower's and a shed's work**, in games made before 2026-12-26: new ones have towers and sheds to build, and stations that give nothing ([service-buildings-v1.md](service-buildings-v1.md)). There the player builds neither; those a map starts with do their own since #420. A train low on anything stops at the next station of the company's on its way, for the original's times; at its own stops it is filled while it
  stands. That costs nothing, where the original's cost money.
- 28 units of line for the locomotive with its tender and for each car. The tender stands with it.
- Unloading takes the mean time. The schedule's own time at a stop is the least; since `trains` 6 the usual five ticks no longer are, and a train leaves when its work is done, less half a tick for the one it came in ([income-of-a-line-v1.md](income-of-a-line-v1.md#standing-at-a-stop)).
- A breakdown is drawn from a stream of random numbers of its own.
- The weather (but in games with `weather` 1), and what the computer's companies have easier are left out.
- A crashed train is written off as a retired one is. The original's options against crashes and breakdowns are not offered.

## How fast the program is

The same orders played again without costs, by the rules before and by these, twice each and in turn; release build, a shared cloud machine of 4 virtual cores. Opening a saved game is this.

| Orders of a script's play | Before | Now |
| --- | ---: | ---: |
| *Eastern Canada*, 3.5 years, 62 trains | 1.6, 1.7 s | 1.8, 1.5 s |
| *Germany*, 26 years, 60 trains | 22.9, 23.1 s | 22.6, 26.0 s |

So a long game is as quick as before, within what the machine varies by, or up to an eighth slower. Eleven of *Germany*'s trains had crashed by the end, which takes work off. A line is measured when it is laid, and a train's way again only where it changed.

## Checks and commands

`crates/engine/tests/pull.rs` (each rule with made-up numbers; a hill; save, build, Undo and replay with trains on a slope; a train too heavy; breakdowns), `crates/rt3play/tests/window_pull.rs` (by clicks at 800 × 600, and
*Crossing the Alps* with its art), `playthrough_eastern_canada.rs` (the versions before).

```sh
export RT3_HOME=...           # the installation
cargo test -p engine --test pull
cargo test -p rt3play --test window_pull
cargo run --release -p rt3ctl --example train_motion_against_saves -- "$RT3_HOME" <save>...
cargo run --release -p rt3ctl --example express_railway_against_save -- \
  "$RT3_HOME" "$RT3_HOME/Data/Tutorial/Tutorial_2.gmp" 24 --moved
```
