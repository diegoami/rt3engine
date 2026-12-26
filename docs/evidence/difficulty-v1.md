# What the four levels of difficulty change in 1.05 (v1)

For [#567](https://github.com/diegoami/rt3engine/issues/567). Read only: **no rule of the engine is changed by this
page.** Whether new games start on *Normal*, with a choice in the setup, is the owner's to say.

**Claim level: static**, from the 1.05 program (base `0x00400000`), except where a line says what a save shows. No original was run for it.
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
`difficulty-levels-v1.md`, which this page had missed). Each month it goes to `0.92 b + 0.08 × (1 − held / (2 × (shares + 1)))`, where `held` is what persons hold of its shares (`0x00426200`).
So one that begins at 1 and of which persons own nothing stays at 1, one of 0.2 nears it over years, and one they own all of goes to a half. In *Germantown* all four have 1.000 in every save looked at, to the tenth year.

## Where the level lies

- **In the original's memory:** one byte at `+0x7d` of the settings, 0 to 3. A new set of settings has **1, Normal** (`0x0047bc09`), and so does the window for a new
  scenario when it opens (`0x005040b6`).
- **In a save:** the same byte, `0x7d` behind the tag `0x3714`; the tag was at `0x73bb` in the nine new games looked at, and the byte was 1 in all.
  `tools/rivals-count.py` reads it (`level`). A shipped map has the tag and no name behind it: the level is the player's, not the map's.
- **In a game of this engine:** nowhere. No member of `boot` has it. Three constants stand for it, and they do not agree with one another:

| In the engine | Value | As on |
| --- | ---: | --- |
| What a load is worth (`DIFFICULTY`, `carriage.rs`), for every company | 1.37 | *Easy*, a human's |
| Track (`EASY`, `pieces.rs`), for every company | 0.90 | *Easy*, a human's |
| Maintenance and fuel (no factor) | 1.00 | *Normal* |

**So other companies are paid 1.37 where the original pays them 1.12 on *Easy* and 1.19 on *Normal***, 22 % and 15 % too much, and pay a tenth less for track. That is
one cause of their growth ([#538](https://github.com/diegoami/rt3engine/issues/538)), and it was compared with games of the original on *Normal*.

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

## If the engine is to have it

A member `level` in `boot`, 0 to 3, whose absence means the three constants above, so that kept games stay as they are. It would be asked in `Carriage::terms` and the express
terms beside it, in `Factors::level`, and in the bills for track, stations, trains and fuel, each by the company's `b`. The boundary tests are the table's rows.
