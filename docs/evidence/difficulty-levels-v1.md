# The four levels of difficulty (v1)

For [#577](https://github.com/diegoami/rt3engine/issues/577): what *Easy*, *Normal*, *Hard* and *Expert* change in the original. **Claim level: static**, read in the 1.05 program (`accb099b…`), but where a save or the manual says the same.

**In short.** The level is one number, 0 to 3, and it touches **three things: what a delivery pays, what upkeep and fuel cost, and what track costs.** Each has a row of four for a person's company and a row for a computer's. A new game stands on *Normal*, where the costs are even; what a delivery pays is not. Nothing else was found to read it. 1.06 is the same byte for byte.

## What the level changes

| What | Whose | Easy | Normal | Hard | Expert | Row | Used in |
|---|---|---:|---:|---:|---:|---|---|
| **What a delivery pays**, goods, mail and passengers | a person's | 1.37 | 1.13 | 1.03 | 0.93 | `0x005f3c98` | `0x0041be6b` |
| | a computer's | 1.12 | 1.19 | 1.24 | 1.30 | `0x005f3ca8` | `0x0041be81` |
| **Upkeep and fuel:** track, stations, trains, fuel | a person's | 0.90 | 1.00 | 1.05 | 1.10 | `0x005f3cd8` | `0x00424100` |
| | a computer's | 1.00 | 1.00 | 0.95 | 0.90 | `0x005f3ce8` | |
| **What track costs**, last of all factors | a person's | 0.90 | 1.00 | 1.05 | 1.10 | `0x005f3cf8` | `0x00424140` |
| | a computer's | 1.00 | 1.00 | 0.95 | 0.90 | `0x005f3d08` | |

- **Upkeep** is one factor for four charges, each at its place: track (`0x00427815`), stations (`0x00427893`), trains (`0x004ac3a7`), fuel (`0x004ac413`). None is charged in a sandbox (`+0x82` of the settings).
- **Track** (`0x0048b0b7`): laying, and through the same price a second track, wires, and what a line is judged by. **Stations, trains and industry cost the same at every level.**
- **The pay's factor is in a load's value when it is loaded** ([train-cargo-v1.md](train-cargo-v1.md#what-a-delivery-pays)), so it also weighs in what a car takes, by the $1,500 that a load must gain.
- **There is a second pair of rows for the pay,** 1.31, 1.07, 0.97, 0.87 and 1.05, 1.12, 1.17, 1.23 (`0x005f3cb8`, `0x005f3cc8`): for a game of several persons where one of them has a version before 1.03. With one person the program's own version decides (`0x00482e00`), and they are never used.

### Between the two rows

A company is not on one row or the other, but **somewhere between**: factor = person's × (1 − x) + computer's × x, with x at `+0xd31` of its record.

| When | x | Where |
|---|---|---|
| A person runs the company | 0 | `0x0042772e`, `0x00427d3f`, `0x0042850d` |
| A computer founds one | 1 | `0x004284ed` |
| A company that stands on the map as a game begins, and any that gets a new chairman who is no person, or loses its chairman | 0.8 × x + 0.2; from the map's 0, so **0.2** | `0x00427d47` |
| Each month after that, unless a person runs it | 0.92 × x + 0.04 × (2 − shares that persons hold / (all shares + 1)) | `0x00427736` to `0x00427794` |

So a rival **drifts to the computers' row**, and stops half way to it where persons own it all. One that a computer founded is there from its first day; one that stood on the map gets there in some years: 0.68 after eleven months. [rivals-v1.md](rivals-v1.md) says *1.37 at first, 1.12 later*, which is right only for *Easy* and nearly so: it begins at 1.32.

### Who reads the level, all of them

Eleven places read the byte: the four above (two of them in the pay), and

- **a condition of an event** can ask for it (`0x0042ee71`, kind 59 of `rt3_kit::events`). None of the 41 maps in `maps/` does;
- **the end of a won game** hands it to the list of high scores, which shows it (`0x00436476`, `0x00517483`);
- **three windows** show or keep the choice (`0x00502a18`, `0x004ed7a6`, `0x00443f70`), and a campaign's state takes it along (`0x00517bf6`).

**Not by level,** since nothing there reads it: the money a company or a chairman starts with, what shares, bonds and interest cost, the credit rating, breakdowns, growth of towns, prices, industry's earnings, when and where rivals found and build, medals and their dates. The settings hold other choices (weather, breakdowns, dates of locomotives, towns that stand still); they have bytes of their own and are not part of it.

**Limits.** Places were found by the load of the settings' address before the byte, within one function. A read by a pointer that was handed on would be missed; none is known.

## Where the level comes from

- **New scenario:** the setup screen sets *Normal* each time it opens (`0x005040b6`; the settings begin with it too, `0x0047bc09`), whatever the map or the last game had. Four buttons change it (`0x005038f6`). A map does not carry a level into the game.
- **Campaign:** *Easy*, *Normal* or *Hard*, chosen once as it begins (`0x00503b8d`); each case of the museum then has the campaign's (`0x00442613`). The manual says it cannot be changed after.
- **A game of several persons** has a choice in its own window (`0x004f1044`).
- **In a save of 9701, 9801 and 9901:** the byte `+0x7d` after the tag `0x3714`, where the name of the map begins at `+17`. The tag's number occurs elsewhere too, so the name has to be checked. `tools/level-in-saves.py` reads it.

## 1.06

**Nothing differs.** The eight rows and the 18 places named here are the same bytes in the community program (`1993c46d…`), and it loads the settings for a byte at `+0x7d` at the same 23 places and no others.

## What the manual says

*Skill level*: more revenue and lower costs for upkeep, fuel and track at the easier levels, and the reverse for computers. That is what is read. Page by page it is loose: it gives +20 %, −10 % and −20 % for the pay, where the rows give +21 %, −9 % and −18 % against *Normal*; and it says that at the middle level nobody has a bonus, where a computer's deliveries pay 1.19 to a person's 1.13.

## What the engine has

| | Now | On *Normal* |
|---|---|---|
| What a delivery pays | 1.37 for every company, *Easy*'s for a person (`carriage.rs`, `DIFFICULTY`) | 1.13 for the player; for a rival between 1.13 and 1.19 by x |
| What track costs | 0.9 for every company, *Easy*'s for a person (`pieces.rs`, `EASY`) | 1.0 |
| Upkeep and fuel | no factor, which is *Normal*'s 1.0 | 1.0 |
| x, how far a company is on the computers' row | not there | needed for the pay at every level, for the costs at all but *Normal* |
| The event's question for the level | known, no value | 1; no shipped map asks |
| The level in a save | not read by the importer | |

**So the engine mixes levels today:** it pays and lays track on *Easy* and charges upkeep on *Normal*. The start cash of $2,720,000 was taken from a game on *Easy*, but no level changes it.

## Declared before the saves were looked at for it

2026-12-26. The level is a byte at `+0x7d` of the settings, which a save holds behind the tag `0x3714`. A company's record holds at `+0xd31` how far it is on the computers' row: 0 a person's, 1 a computer's.

- **The level is 1, *Normal*,** in every save of a game that this project began itself, since no run ever touched the choice. It is one of 0 to 3 in every save there is.
- **The company of a person has 0 at `+0xd31`**, and any other company **1**, in every save where no person holds shares of it. One of another value refutes the reading of when it moves (`0x0042772e` to `0x00427794`), unless it was taken over by a chairman (`0x00427d47`) or a person held shares before.
- **Upkeep of track and stations** of a rival at *Normal* is 5 % / 12 of what they stand at, by the factor 1.0, to the dollar. If a save of another level turns up, its factors are looked for in the month's books and in its cars' value, and that is said.
- What was known: the level 1 in the saves of the seats, of *British Isles* and of *Germantown*, and the pay's factor 1.13 there ([cargo-trip-v1.md](cargo-trip-v1.md)); the upkeep of `g1`'s four companies at 1.00, by Track A. `+0xd31` was not looked at in any save.

## What came of it

The same day, by `tools/level-in-saves.py`: [level-in-saves-v1.json](level-in-saves-v1.json) for eight sets of runs, and the rest counted by the same tool: 1,217 saves, 1.05 and 1.06.

- **The level is 1 in all of them.** As declared; but it also means that **no save tells anything of *Easy*, *Hard* or *Expert***: those columns are read in the program alone.
- **A person's company has 0** wherever there is one.
- **"Any other company has 1" is refuted.** It holds for each company that a computer founded. The two that stand on *East Coast, USA* have 0.2 as the game begins. The reading had the place that does it (`0x00427d47`) and the declaration missed what it means.
- **Then the months were looked at, and they agree with the program to the last digit kept:** 0.2, 0.264, 0.32288, 0.37705, 0.42689, 0.47273, 0.51492, 0.55372, 0.58942, 0.62227, 0.65249, 0.68029, by x' = 0.92 x + 0.08. Read afterwards, so it is a finding; but nothing in it was free to choose.
- No save has a rival whose shares a person holds, so that term is not seen.
- **Upkeep at *Normal*** is 1.00 to the dollar in `g1`'s four companies (Track A, [rivals-building-v1.md](rivals-building-v1.md)), and the pay's 1.13 is in the known cars of [train-cargo-v1.md](train-cargo-v1.md).

**A run that would settle the other columns:** one new game on *Easy* or *Expert*, with a line laid and one month played: the price of its track, the upkeep of its first month and the value of a loaded car give all three factors. It was not played: no figure is in doubt.
