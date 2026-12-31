# What industry gives a train, and the bot that reckons with it (v1)

*The owner, 2026-12-30: "bringing wares out where they might be needed, or supplying them with raw materials".* Version 12 put stations at industry by the bot's own track, and its trains hauled no more for industry than before ([bot-stops-v1.md](bot-stops-v1.md)). This is why, and what is done about it.

## What was measured

Every station of version 11 on 34 maps, seed 441, year by year, for each cargo that an industry in its reach makes (`crates/rt3ctl/examples/works_yield.rs`): 11,380 lines in which a train called there.

| The loads that left by train in a year | In all | How far off for one line, in the mean | How well it goes along (1 is perfect) |
| --- | ---: | ---: | ---: |
| counted | **27,698** | | |
| as the bot reckons till now: three tenths of what lies there | 6,331 | 2.34 | 0.26 |
| **what lies there each time a train calls, and no more than the industry makes in the year** | **31,045** | **1.98** | **0.57** |

- **The bot expected less than a quarter of what came.** It took what lies at a farm on the day it looks, and let three tenths of it come anew in a year, which is right for a pile that nobody adds to. But a farm makes its goods all year, and they move on by themselves if no train is there.
- Nothing in the new rule is fitted. It is still some 12 % too much, and one line can be far off.
- What an industry makes is on its card: what it sold for last year, by the price of a load.

## Version 13

Played as `--controller objective-13`: version 12, and

1. **What industry in reach of a station makes in a year is reckoned so,** at every station, that of a town as well (`crates/rt3ctl/src/player/makers.rs`). That weighs in every line, every further train and every station at an industry.
2. **At a station by an industry nobody who travels is counted** as it is weighed. They came from there in few cases, for stations near by take them too, and of the stations that never hauled their own cargo it was that which had been promised.

**Not done, and why:** a rule of its own for the case that all trains are given out. A new station has to be worth more for the dollar than another train on any line there is, and, where all trains are given out, two and a half times what the least one brings. With what the trains really find this compares rightly.

## The trial

*Written before any game was looked at but* Ireland, Germany *and* Crossing the Alps *with seed 441.* Version 11 by `objective`, which is in use, against version 13 by `objective-13`, the same commit; 34 maps, seeds 457 to 460: 136 pairs ([the list](bot-trials/yield-games.txt)). The 34 maps with seeds 441 and 442 are looked at for defects before it begins.

**Version 13 comes into use, and version 12 in it, if all of this holds:**

1. **More goods:** the loads that its trains take from industry and bring to it, together and for a year of play, over all games, rise by a tenth at least.
2. **The stations pay:** those at industry that have stood for two full years bring in these at least 24 % of what they and their trains cost.
3. **The guard:** medals worse in no more than two pairs more than better; points (3, 2, 1) no more than 3 % fewer; no more than one company more lost.

Told beside it: loads from industry and to it each for itself; how many of the stations lose money, and how many hauled none of the cargo they were built for; how many such stations a game gets; the time a game takes.

## What came out: missed

2026-12-31, 272 games at 92f905b6 ([table](bot-trials/2026-12-31-yield-seeds-457-460.tsv)).

| 136 pairs | Version 11 | Version 13 | Condition |
| --- | ---: | ---: | --- |
| Loads from industry and to it, a year of play | 77.0 | **101.7** | a tenth more at least: **holds**, 32 % |
| What the stations at industry brought in two years, of what they and their trains cost | – | 124 % | 24 % at least: **holds** |
| Medals better / worse | – | 23 / 30 | two more worse are allowed: **missed** |
| Points | 194 | 182, 6.2 % fewer | 3 % fewer are allowed: **missed** |
| Companies lost | 9 | 9 | one more is allowed: **holds** |

**So it stays out, and version 12 with it.** 23 against 30 comes by chance in four such trials of ten; that it does no harm was to be shown, and was not.

Told beside it: 5.2 stations at industry a game; 4 % of those with two full years lost money, 11 % hauled none of the cargo they were built for (25 % and 28 % with version 12); $89,000 a year promised and $78,000 come; games with a medal 87 and 86; the bot thinks 15 % longer.

**Where the points went,** as far as it was looked into, afterwards and so no proof. The bot promises itself more of freight now, and lays a line on the first day where it bought farms before: the first train runs in the first year in **114 of the 136 games, where it did in 25**. In *Louisiana* 457 that line cost $732,000 of the $1,100,000 that the company begins with, towers and a shed took $285,000 more, the line did not carry that, and nothing was ever built again. In 15 of the 114 the company had less than $100,000 and fewer than six trains after four years; these have 4 points where version 11 has 20 in the same games, and that is more than all that is missing. That the bot thought too little of freight had kept its money together at the start, by accident.

**What that says for the next:** the reckoning with what is made is right, and a railway from the first year on is what one likes to watch. But the first line must not be a throw of all there is.

# Version 14: the second year

**The first guess was wrong.** After version 13 missed, 15 games were seen in which nearly all the money had gone into the first line, and it was to be a reserve that keeps the company alive. That was measured before it was built (34 maps, seeds 441 and 442, version 13), and it is not so: the first line brought in its first year 1.9 times what was promised, in no case less than half, and those that went broke had the largest reserves left after it. There is no such reserve in version 14.

**What it is.** Every new line of versions 11 and 13 in these games, 1,878 of them, what a train on it was to take in and what it took in, a year, the one in the middle:

| | Reckoned, first year | Came | Reckoned, every later year | Came in the 2nd, 3rd, 4th |
| --- | ---: | ---: | ---: | ---: |
| Version 11 | $384K | $358K | $153K | $177K, $134K, $122K |
| Version 13 | $322K | $324K | **$198K** | $153K, $140K, $128K |
| Version 13, lines of the first day (67) | $480K | $242K | **$287K** | $104K, $98K, $115K |

**Version 11 had two faults that made up for each other:** it reckoned with too few loads, and with too much for each of them later. Version 13 mended the one.

**The other, measured by itself** (`crates/rt3ctl/examples/price_gap.rs`, seed 441): for 4,341 goods that were worth more at the other end on the day the first train ran, the gain of a load was 51 % of that after a year, 33 % after two and 27 % after three, while the loads that were taken stayed nearly the same, 3.3, 2.9 and 2.6 a year. It is so whether many are hauled or few. Prices at two places come together, and those that lay furthest apart on the day somebody looked are the first to do so.

**Version 14** (`--controller objective-14`) is version 13, and reckons that a load of goods gains half as much from the second year on. It is a half and not a third since other goods come to gain meanwhile. The half is measured on seed 441, and the idea is from games that were played before: only new ones can judge it.

## The trial of version 14

*Written before any game of version 14 was played, not even one to look at.* Version 11 by `objective` against `objective-14`, the same commit, 34 maps, seeds 461 to 464: 136 pairs ([the list](bot-trials/later-games.txt)). The maps with seeds 441 and 442 are looked at for defects before it begins.

**It comes into use, with versions 12 and 13 in it, if all of this holds,** as for version 13: loads from and to industry for a year of play up by a tenth at least; the stations at industry bring 24 % of their cost in two years at least; medals worse in no more than two pairs more than better, points no more than 3 % fewer, no more than one company more lost.

Told beside it: **in how many games a train runs in the first two years,** for the owner wants a railway to look at; how many such stations a game gets and how many lose; what lines were to bring and what came.

**If it misses, no version 15 follows without a word of the orchestrator.**

## What came out: it holds

2026-12-31, 272 games at 632b9a5d ([table](bot-trials/2026-12-31-later-seeds-461-464.tsv)). Nothing was looked at before all of them were played.

| 136 pairs | Version 11 | Version 14 | Condition |
| --- | ---: | ---: | --- |
| Loads from industry and to it, a year of play | 73.0 | **96.3** | a tenth more at least: **holds**, 32 % |
| What the stations at industry brought in two years, of what they and their trains cost | – | 165 % | 24 % at least: **holds** |
| Medals better / worse | – | 25 / 24 | two more worse are allowed: **holds** |
| Points | 199 | 200 | 3 % fewer are allowed: **holds** |
| Companies lost | 10 | 7 | one more is allowed: **holds** |

**It is no better at winning, and that is not claimed.** 25 against 24 is chance. What is shown is that a third more is hauled for industry, and that the guard finds no harm.

Told beside it:

- **A train runs in the first two years in 71 of the 136 games, where it did in 31;** in the first year in 68, where it did in 25.
- 2.7 stations at industry a game. Of the 356 with two full years 1 % lost money, 7 % hauled none of the cargo they were built for. $60,000 a year were promised and $102,000 came. Of the cargo itself less came than was promised, 1.8 loads a year for 3.0.
- 1,817 new lines: $149,000 a train were reckoned for every later year, and $182,000, $147,000 and $147,000 came in the second, third and fourth.
- **The first line still starves some companies:** by the same count as above, 10 games with less than $100,000 and fewer than six trains after four years, 15 with version 13. They have 9 points, version 11 has 18 in the same games.
- Games with a medal 88 and 92. Stations without a line at the end 3 and 5, in all games together. The bot thinks 23 % longer.

It was the third version tried for the same wish, each on new games. That one of several holds by luck is more likely than for one alone; of the loads, 32 % more in both trials, it cannot be said, of the medals it can.

## In use

**Since 2026-12-31** `objective`, the window's bot, a game that is handed over and the mirror's turn play version 14; `objective-11` is the one before it, and plays its recorded games to the same digest as before. Nothing in the original was tried with version 14.

Three recorded games of the bot in use changed their meaning by it, and were looked at one by one:

- ***Chicago to New York* 7**, which showed that the bot hangs a wire, hangs none now, and no start from 7 to 18 does as far as it was played (four of them were stopped after 1918 to 1927). It weighs that by the same rule: its railway there is longer, the wire costs $412,000 to $559,000 where it was $126,000 to $279,000, and what it would bring is less than its upkeep. On *Italy* it hangs one in five of six starts; the test plays 321.
- ***Rhodes Unfinished* 8**, which showed that the bot plays on once a medal can be won, is lost. Of the starts 7 to 18 one comes to a medal, a gold, where three did with version 11; of the four starts of the trial three do, where one did. The test plays 462, a silver in June 1929.
- **A line of a person's from Dublin to Dundalk** that is handed over still gets its train at once, but not between its two stations: the bot puts a station at the meat packing plant on that line and hauls meat to Dundalk. The test asks for a train on that line now, from one of its stations.
