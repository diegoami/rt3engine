# Stations at industry by the bot's own track (v1)

*The owner, 2026-12-30: "connecting industries and bringing wares out where they might be needed, or supplying them with raw materials, especially the ones we own to make them more profitable."* What was counted before, and why it is done so and not otherwise: [bot-works-v1.md](bot-works-v1.md).

## Version 12

Played as `--controller objective-12`; the rule is in `crates/rt3ctl/src/player/stops.rs`. It is version 11 and this:

- Twice a year it looks at every industry within nine cells of its own track that no station of its own reaches. Where a small station fits on that track, it is tried on a copy of the game, as somebody builds one to look and takes it back.
- A train from there to a station of the same railway is reckoned like one between two towns. It has to have what the industry makes to carry to where it is dearer, or what it takes in to fetch from where it is cheaper.
- Less the upkeep of the station it has to bring 12 % a year of what station and train cost, and more for the dollar than the best line there is to lay. Then it comes before industry that is for sale.
- Of two that bring about as much, within a tenth, the bot takes the industry it owns.
- The watcher reads: *a station by our own line, at the cotton farm near Jackson City, $90K with its train*, and *brings cotton from the cotton farm near Jackson City to Tupelo*.

Left out of what was planned: a train that takes the material for our own works alone, for nothing measured speaks for it; and that an industry is bought by what our trains would bring there, which comes with a version of its own.

## The trial

*Written before any game of it was played.* Version 11 by `objective` against version 12 by `objective-12`, the same commit; 34 maps, seeds 447 to 450: 136 pairs ([the list](bot-trials/stops-games.txt)). Seen while it was made: *Ireland*, *Germany*, *South East USA*, *Crossing the Alps* and *Dutchlantis* with seed 441, on version 10; the 34 maps with 441 are looked at for defects before it begins.

**Version 12 comes into use if all of this holds:**

1. **It is to be seen:** over all games at least two such stations a game on the mean.
2. **They pay:** all that have stood for two full years bring in these, by the accounts of their trains, at least 24 % of what station and train cost: 12 % a year.
3. **The guard:** medals worse in no more than two pairs more than better; points (3, 2, 1) no more than 3 % fewer; no more than one company more lost.

Told beside it: how many of the stations brought less than nothing; the loads that trains took from works and brought to some, with and without; the time a game takes; the pairs that end in the same digest.

## What came out: it holds, narrowly

2026-12-30, 272 games at 38dc2c40, with `trains` 10 ([table](bot-trials/2026-12-30-stops-seeds-447-450.tsv)).

| 136 pairs | Version 11 | Version 12 | Condition |
| --- | ---: | ---: | --- |
| Stations at industry, a game | 0 | **3.7**; 501 in 81 of the games | two at least: **holds** |
| What those that stood for two full years brought in these, of what they and their trains cost | – | **118 %**; 456 of them, $81.8M for $69.6M | 24 % at least: **holds** |
| Medals better / worse | – | 7 / 8 | two more worse are allowed: **holds** |
| Points | 187 | 182, 2.7 % fewer | 3 % fewer are allowed: **holds, by a hair** |
| Companies lost | 13 | 14 | one more is allowed: **holds, with none to spare** |

**What it does and does not do:**

- **It is seen, and the stations pay.** The one in the middle has 70 % of its cost back after two years. Textile mills, lumber mills, cotton and corn farms and cattle ranches bring most.
- **It wins no more.** 7 against 8 is nothing, and 85 games have a medal where 90 had. It was to be shown that it does no harm beyond a limit set before, and that was shown; that it does none at all was not.
- **A quarter of the stations is a mistake.** 112 of 456 brought less than nothing in their first two years, and 165 less than the 12 % a year that they were built for. The most frequent of all, 108 at grain farms, have 25 % of their cost back in the middle, which is just what is asked. The bot promises itself more there than comes.
- **Its trains haul no more for industry than before:** ~~103,593 loads from works for 103,026, and 74,085 loads to works for 76,743~~ 141,534 loads from works for 141,686, and 100,627 loads to works for 105,530; together 74.2 a year for 75.5. Of the 81 games with such stations 42 hauled more a year and 39 less. (*Corrected on 2026-12-31:* the first numbers were miscounted, [see there](bot-works-v1.md); all 272 games were played again to the same digests and counted rightly. The sentence stands.) A railway has as many trains as one person looks after, and those that run to the new stations are missing elsewhere. So the wish that wares are brought out and materials brought in is met by lines that one can see, and not by more goods.

Not judged besides: no station was left behind; the bot thinks 6 % longer; 55 pairs end in the same digest, and in every pair whose medal changed there was such a station.

By the condition it comes into use, after the tag of v0.12.0. **Worth doing after it, as versions of their own:** find out why it promises itself too much at grain farms and orchards; and, where all trains are given out, count what the train would have brought elsewhere.

## What the stations promised, and what came

Of the 456 that stood for two full years, by the right count:

| | Stations | Promised a year | Came a year | At a loss |
| --- | ---: | ---: | ---: | ---: |
| all, the one in the middle | 456 | $78,000 | $48,000 | 25 % |
| that sent or got at least two loads of the cargo they were built for | 159 | $62,000 | **$113,000** | **3 %** |
| less than two | 168 | $74,000 | $37,000 | 23 % |
| **none** | 129 | **$115,000** | **−$2,000** | 53 % |

- **Where the industry's cargo is hauled, the station pays.** Where it is not, it does not, and there the bot had promised itself most.
- **So the promise comes from other things** than the industry: from those who should travel there and from what else lies about, which other stations near by take as well.
- **And it reckons the industry's own cargo too low:** 0.47 loads a year in the mean, where 0.99 came. It takes what lies there and lets three tenths of it come in a year, as if nobody made any. But a farm makes it anew all year.
