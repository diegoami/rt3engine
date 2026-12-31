# Tries at the claims of v0.12.0 (v1)

2026-12-30. The claims C1, C2, C4, C5, C6, C7 and C12 of milestone 10b ([milestones.md](../milestones.md)), tried on c96c9ff9 by one who had built parts of what is tested (the undo, trains, seats, the camera). It is no review. The whole suite there: 2,238 passed, 0 failed, 3 ignored; the engine's 725 with debug assertions too.

## C6: saves of the original

203 different saves, a twelfth and at least two from each of 80 folders of our experiments (1,414 files). Each was taken over with `sim session init --import-state` and run for 60 ticks, and its bytes and time were looked at before and after.

| | Saves |
|---|---|
| begun and gone on | 192 |
| refused, for the player has no company in it | 7 |
| refused, for it is of 1.06 | 4 |
| anything else, or a file that changed | 0 |

| Map | Begun | First date | Last date |
|---|---|---|---|
| *British Isles* | 138 | January 1829 | February 1830 |
| *Italy* | 2 | January 1946 | January 1946 |
| *Chicago to New York* | 1 | January 1905 | January 1905 |
| *Coast to Coast* | 1 | January 1895 | January 1895 |
| *Crossing the Alps* | 1 | January 1880 | January 1880 |
| *East Coast, USA* | 1 | January 1830 | January 1830 |
| *Eastern China* | 1 | February 1953 | February 1953 |
| *France* | 1 | January 1950 | January 1950 |
| *Germany* | 1 | January 1877 | January 1877 |
| *Orient Express* | 1 | January 1880 | January 1880 |
| *South East USA* | 1 | January 1835 | January 1835 |
| copies of 8 kinds that our experiments made of maps | 43 | January 1850 | August 1910 |

*Not covered:* that what is taken over is right (that is `state_of_saves`), maps that are not listed, and saves of real play over decades: ours come from short experiments, most of the first two years of a game.

## C4: games kept by older versions

- All 53 recordings of rt3engine-lab resume to their digest: 30 of `trains` 9, 12 of 7, 8 of 6 and 3 of 5.
- 24 games begun with the program of the tag **v0.11.0**, twelve maps, each with costs and as a sandbox: resumed to its digest, and 700 ticks later the digest was the same in the old program and the new. 22 had two stations, a line and a running train; the two of *Argentina Opens Up* one station alone.
- One of **v0.10.0**, from a save with track: resumed to its digest.
- Spoiled copies are refused with the reason: another digest, a moved station, another number of rules.
- `kept_rules` is about the four newest rules. Old games are held by the kept pairs in `tools/fixtures`.

## C5: Windows

`rt3ctl.exe` for 64-bit Windows (`x86_64-pc-windows-gnu`) under Wine 9.0. The 30 recordings of version 10 of the bot (16 gold, 7 silver, 7 bronze) resume to their digest. A new game of the bot, *Italy* with seed 5 over 20 years, has the same digest at each point as on Linux. *Not covered:* Windows itself. **And this could not have shown the fault that was found there** ([same-on-every-machine-v1.md](same-on-every-machine-v1.md)): the `gnu` target brings its own sines and angles, and those of MSVC, which the released program is built with, differ from them in a last digit now and then.

## C1 and C2

- 41 scenarios start, as a sandbox and with costs ([scenario-starts-v1.md](scenario-starts-v1.md)). Date, level, the company's cash, and the player's purse, worth, shares and their price equal those of the original's own first saves on the eight maps of which we have one.
- The goal of *Alternate USA* is told too shortly: loads count for each year anew. Open.
- *Go West!* keeps the rules of v0.11.0: no freight, industry, shares, rivals or level.
- **Mended:** ten maps never said in which year they are lost.
- All 53 medals of the lab lie in the years that their maps' events name, read from the map files.
- **One loss is ours:** who loses their company has lost ([mergers-v1.md](mergers-v1.md)). *Poland* with seed 5 ended so in January 2001; the map's own loss is 2019.

## C7

A game of 1.05 is refused under 1.06 and the other way round, with and without the option; an installation of 1.06 is not played unasked, by `--path` or by `RT3_HOME`.

## C12

- 6,275 new versions of files since v0.11.0: none of a format of the game, no zero byte outside our own pictures, no long run of base64 or hex. The five new pictures are of a made-up map without the game's art.
- **Mended:** `sim run --dump` and `experiment pack` wrote into the installation when told to; `render --png`, `mirror --memory` and `--answers`, and the film and picture of `rt3play` had no guard. Three sentences of the original stood in the program.
- The rules' numbers and tables, read out of the original's program, stand in the source with their addresses: about 25 lists beside many single numbers. Pages quote sentences and name maps, towns, cargoes and locomotives.
