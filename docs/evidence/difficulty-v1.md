# What the four levels of difficulty change in 1.05 (v1)

For [#567](https://github.com/diegoami/rt3engine/issues/567) and [#577](https://github.com/diegoami/rt3engine/issues/577): what the levels change in the original, and
[what the engine has of it](#in-the-engine). Track C read it a second time ([difficulty-second-reading-v1.md](difficulty-second-reading-v1.md)) and played *Expert* and *Easy*
([difficulty-played-v1.md](difficulty-played-v1.md)): the factors hold there.

**Claim level of the reading: static**, from the 1.05 program (base `0x00400000`), except where a line says what a save shows. No original was run for it.
The manual (*Skill level*) says the same in words: at the easier levels more revenue from trains and less for maintenance, fuel and track,
and the reverse for computer opponents.

## The factors

Each is `computer × b + human × (1 − b)`. `b` belongs to the company (`+0xd31`), [below](#whose-factor).

| What | Whose | Easy | Normal | Hard | Expert | Table | Read at |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| **What a load is worth**, goods and express alike | human | 1.37 | 1.13 | 1.03 | 0.93 | `0x005f3c98` | `0x0041bb40` |
| | computer | 1.12 | 1.19 | 1.24 | 1.30 | `0x005f3ca8` | |
| **Maintenance** of track, stations and trains, **and fuel** | human | 0.90 | 1.00 | 1.05 | 1.10 | `0x005f3cd8` | `0x00424100`, from `0x004276d0` (twice), `0x004ac250`, `0x004ac3f0` |
| | computer | 1.00 | 1.00 | 0.95 | 0.90 | `0x005f3ce8` | |
| **What track costs** to lay | human | 0.90 | 1.00 | 1.05 | 1.10 | `0x005f3cf8` | `0x00424140` |
| | computer | 1.00 | 1.00 | 0.95 | 0.90 | `0x005f3d08` | |

- A second pair of tables for a load's worth (`0x005f3cb8`: 1.31, 1.07, 0.97, 0.87; `0x005f3cc8`: 1.05, 1.12, 1.17, 1.23) is used where
  `0x00482e00` gives less than 103. That looks like the program's version, 1.03, for older games or other players' programs: **inferred**.
- **Corroborated on *Normal*:** a car's worth × 1.13 for a human ([cargo-trip-v1.md](cargo-trip-v1.md)). Maintenance × 1.00 for four computer
  companies of *Germantown*, in 1851, 1852 and 1854, to the dollar ([below](#what-the-other-companies-of-germantown-pay)).
  No save of another level is at hand, so **the other three columns are read alone**.

**Nothing else asks for the level.** Every place that reads the byte `+0x7d` through the settings (`0x006cec7c`) was looked at: the five above; the
condition of events numbered 59, which gives it as 0 to 3 (`0x0042ee77`); the table of high scores (`0x00436476`, `0x00517483`); the windows
that show and set it; and saving and loading. So it does not change the start's cash, overhead, salaries, interest, prices of stations, trains or industry, what
towns make, or how a computer player decides, but by its cash. No shipped map of 1.05 has a condition of kind 59.
A place that copies the byte (`0x00517bf6`, to `+0x66f1` of the scenario) has no other user in the program.

## Whose factor

`b` is 0 for a company whose chairman is a person, set at each month's turn and at the founding (`0x004276d0`, `0x00428420`). For one that a computer
founds it begins at 1 (`0x004284ed`); **a company that stands on the map as the game begins has 0.2** (`0x00427d47`; found by Track C and in the saves of *East Coast, USA*:
[second reading](difficulty-second-reading-v1.md), which this page had missed). Each month it goes to `0.92 b + 0.08 × (1 − held / (2 × (shares + 1)))`, where `held` is what persons hold of its shares (`0x00426200`).
So one that begins at 1 and of which persons own nothing stays at 1, one of 0.2 nears it over years, and one they own all of goes to a half. In *Germantown* all four have 1.000 in every save looked at, to the tenth year.

## Where the level lies

- **In the original's memory:** one byte at `+0x7d` of the settings, 0 to 3. A new set of settings has **1, Normal** (`0x0047bc09`), and so does the window for a new
  scenario when it opens (`0x005040b6`).
- **In a save:** the same byte, `0x7d` behind the tag `0x3714`; the tag was at `0x73bb` in the nine new games looked at, and the byte was 1 in all.
  `tools/rivals-count.py` reads it (`level`). A shipped map has the tag and no name behind it: the level is the player's, not the map's.
- **In a game of this engine:** `boot.level`, by the same numbers ([below](#in-the-engine)).

## What the other companies of *Germantown* pay

The question was whether amounts agree, since four of ours paid $157K a year for stations, track and trains where the original's paid $291K
([#538](https://github.com/diegoami/rt3engine/issues/538)). **The amounts agree. What they own does not.** From the original's save of January 1852, over 1851:

| Company | Track in the books | 5 % | Charged | Stations | 5 % | Charged | Two *Planets*, a year old, × 1.04² | Charged |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | $771,934 | 38,597 | 38,597 | $280,000 | 14,000 | 14,000 | 10,816 | 10,816 |
| 3 | $914,635 | 45,732 | 45,732 | $330,000 | 16,500 | 16,500 | 10,816 | 10,816 |
| 4 | $876,193 | 43,810 | 43,810 | $280,000 | 14,000 | 14,000 | 10,816 | 10,816 |
| 5 | $1,148,538 | 57,427 | 57,427 | $360,000 | 18,000 | 18,000 | 10,816 | 10,816 |

In the engine (seeds 100 to 103, after a year) a rival has $100,000 of stations, two small ones, and $197,000 to $750,000 of track. The original's has:

- **a medium station at most ends** ($100,000; six of the eight, the other two small at $50,000);
- **a maintenance shed** ($100,000) on its line, each of the four;
- **one service tower or two** ($30,000 each).

Each company therefore puts $180,000 to $260,000 more into its first line, and keeps it for $9,000 to $13,000 more a year. The engine's build none of that. Building it is no part of this change.

## In the engine

Since [#577](https://github.com/diegoami/rt3engine/issues/577) a new game with costs has `boot.level`, 0 to 3: **1, *Normal*, unless another was chosen**, by the button beside *Computer
Players* on the first screen or by `rt3ctl sim session init --costs --level easy|normal|hard|expert`. The rules are in `crates/engine/src/level.rs`.

| What | Goes by the level | Since when it is not said by a boot |
| --- | --- | --- |
| What a load is worth, goods and express, and so what a train takes on | yes, by the company | 1.37, for every company |
| What track costs, a second track and an overpass too | yes, by the company | 0.90, for every company |
| Maintenance of track, stations and trains, and fuel | yes, by the company | 1.00 |
| Where another company stands between the rows (`b`) | yes: 0.2 for one of the map, 1 for one that is founded, moved each month before its charges, by the shares the player holds | not there |
| An event's question for the level (kind 59) | answered | not answered; no shipped map asks |

- **A game without the member** goes on by the last column, to the same digests: `tools/fixtures/session-vanilla-105-no-level`, four other companies on *Germantown*, and the frozen baseline with
  `--begun-by`. The start cash of $2,720,000 was taken from a game on *Easy*; no level changes it.
- **A sandbox has no level**, since nothing costs or pays there. What a train takes on goes by 1.37, as it did. The first screen's choice is for the game with costs alone. ***Go West!*** has fares of its own and no level either.
- **A game begun from a save's state** has the save's level, and each company its own `b` from the save (`+0xd31`).
- **Not built:** the campaign's own levels ([#529](https://github.com/diegoami/rt3engine/issues/529)), the table of high scores, the second pair of rows for versions below 1.03, which one person's game never uses.
- **Declared:** where the original's single precision would cut a sum otherwise than the engine's double, the last digit can differ.

Tests: `crates/engine/tests/level.rs` holds each row for the player's company and for another through a running game's books; `level.rs` itself has the months of *East Coast, USA* from the saves. The paired
cargo trip has the load at $12,457.526 for the original's $12,457.527, and is paid $12,211.140 for $12,211.141 ([cargo-trip-engine-v1.md](cargo-trip-engine-v1.md#on-normal)).

**The scripted player** reckons what a line will bring by `Session::freight_pays` since [#594](https://github.com/diegoami/rt3engine/issues/594), the player's own factor. Until then it had 1.37 as a number of its own, and
took freight on *Normal* for a fifth better than it is; what passengers and mail bring came out right, since the session tells their fares by the level. In a game without a level it gives the same orders as before.
