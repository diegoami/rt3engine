# The four levels of difficulty, read a second time (v1)

For [#577](https://github.com/diegoami/rt3engine/issues/577). **The page on what the levels change is Track B's `difficulty-v1.md`** (with [#567](https://github.com/diegoami/rt3engine/issues/567)); this one has what a second reading adds. **Claim level: static**, in the 1.05 program (`accb099b…`), but where a save is named.

**The two readings were made without knowledge of each other, on 2026-12-26, and agree in all they share:** the eight rows of factors and their addresses, the three things they touch (what a delivery pays; upkeep with fuel; the price of track), every place that reads the byte `+0x7d` of the settings, *Normal* as the level of a new scenario, and the byte's place in a save. This page adds:

## A company that stands on the map does not begin at 1

A company's factor lies between a person's row and a computer's, by x at `+0xd31` of its record: 0 is a person's, 1 a computer's.

| When | x | Where |
|---|---|---|
| A person runs the company | 0 | `0x0042772e`, `0x00427d3f`, `0x0042850d` |
| A computer founds one | 1 | `0x004284ed` |
| **A company of the map as a game begins, and any that gets a new chairman who is no person, or loses its own** | 0.8 × x + 0.2; from the map's 0, so **0.2** | `0x00427d47` |
| Each month after that, unless a person runs it | 0.92 × x + 0.04 × (2 − shares that persons hold / (all shares + 1)) | `0x00427736` to `0x00427794` |

So the two companies of *East Coast, USA* are paid nearly as a person is at first: on *Easy* 1.32, on *Normal* 1.14, and come to the computers' row in some years. **Seen in the saves**, [below](#what-came-of-it). For the engine: a rival of `boot.rivals` that the map has begins at 0.2, one that is founded at 1.

## The second pair of rows for the pay

1.31, 1.07, 0.97, 0.87 and 1.05, 1.12, 1.17, 1.23 (`0x005f3cb8`, `0x005f3cc8`) are for versions under 1.03. `0x00482e00` gives the program's own version where one person plays, and asks the session of several persons only where there is one. So **with one person they are never used**, whatever the age of the save.

## A campaign, and several persons

A campaign's level is *Easy*, *Normal* or *Hard*, chosen once as it begins (`0x00503b8d`), and each of its scenarios gets it from the campaign's state (`0x00442613`). A game of several persons has a choice in its own window (`0x004f1044`).

## 1.06

**Nothing differs.** The eight rows and 18 stretches of the program that use, set or keep the level are the same bytes in the community program (`1993c46d…`), and it reads or writes a byte at `+0x7d` after loading the settings at the same 23 places and no others.

**A limit of both readings:** the readers were found by the load of the settings' address before the byte. One that is handed a pointer would be missed; none is known.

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
