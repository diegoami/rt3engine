# The bot where houses stand in the way of track (v1)

2026-12-28, #554. In the original no track and no station lies on a building (Track C, `obstacles` 1). The bot took the nearest free place at each town and then asked
for the way between the two. Houses shut such a place in, or let the line out only by a long way round.

## What it does since (its version 5)

- **It compares places.** Up to six at a town that has no station yet, the nearest first, if they keep three quarters of the houses the nearest one reaches. A quick look
  gives each way's price, and the cheapest pair is laid by the exact search. If a station is refused there after all, the next pair is tried, three in all.
- **From a line of its own** track may leave further out, where houses shut in the ends of the station.
- **It buys houses only for a station at a town that is full,** at most four, and as the last thing: all is tried on a copy of the game on which no day passes, and only kept if the line is laid.
  Works are never taken down for it. In eight games that were counted on an earlier state of the rule one map alone had such a town: *Louisiana*, with St. Louis, which its goal asks for.
- **It does not think longer than it must.** The quick look runs on all cores. The whole map is searched in vain once a month at most, and for the same two towns once a year. A line that is far too dear in the quick look is not searched for exactly.

All numbers here are *declared*, and none was changed after a game.

**What comparing places saves,** 40 nearest pairs of towns on the first day, the nearest places against the cheapest (Track C's 300033b0, before the last change of the rule):

| | Laid | Price of those both lay |
| --- | --- | --- |
| *Ireland* | 38, 40 | $15.41M, $14.80M |
| *Britain* | 39, 40 | $18.31M, $17.01M |
| *Italy* | 39, 40 | $24.26M, $23.08M |
| *Louisiana* | 40, 40 | $19.35M, $18.56M |
| *Crossing the Alps* | 11, 14 | $9.05M, $7.97M |
| *Eastern Canada* | 33, 36 | $20.94M, $19.91M |

**How long it thinks.** Whole games, seed 7, four cores with nothing else on them. The bot plays ahead of the window on a thread of its own, so a watcher waits only if the clock catches up with it:

| | Whole game | Longest month | Waiting at 2, 5, 10 months a second |
| --- | ---: | ---: | --- |
| *Crossing the Alps* | 28 s | 3.8 s | none, none, none |
| *Ireland* | 28 s | 2.6 s | none, none, none |
| *Eastern Canada* | 45 s | 8.5 s | none, none, 14 s in all |
| *Italy* | 72 s | 8.4 s | none, 13 s, 43 s in all |

"Fast" is about two months a second, and "very fast" at most eight. The old script, which nobody watches, can think much longer: 6 minutes in one game of *Eastern Canada*.

## The maps are harder with it

Twelve starts each, seeds 7 to 18, on the program of b0d3e9a0 ([table](bot-trials/2026-12-28-houses-starts-seeds-7-18.tsv)), beside those that are on record from before houses stood in the way ([bot-joined-v1.md](bot-joined-v1.md)):

| | Gold | Silver | Bronze | None |
| --- | ---: | ---: | ---: | ---: |
| *Central Pacific*, `scripted`, before | 1 | 7 | 0 | 4 |
| *Central Pacific*, `scripted`, now | 3 | 2 | 0 | 7 |
| *Rhodes Unfinished*, `scripted`, before | 0 | 0 | 1 | 11 |
| *Rhodes Unfinished*, `scripted`, now | 0 | 0 | 0 | 12 |
| *Rhodes Unfinished*, `objective`, now | 0 | 2 | 1 | 9 |
| *Eastern Canada*, `scripted`, now | 7 | 4 | 0 | 1 |

**Recorded plays that end otherwise since** (`crates/rt3play/tests/player.rs`): *Eastern Canada* is shown by seed 11, a gold, for seed 7 comes to silver alone; *Central Pacific* seed 7 is lost for silver; and the medal that is given from a year on is shown by the bot that counts with seed 13, a silver of April 1932,
for the script loses that map on all twelve starts.

## The round

*Written before it was played.* It takes the place of the games of [bot-joined-v1.md](bot-joined-v1.md), which were stopped a second time when this rule came: 23 games on Track C's 2ceb902c, all of the bot on maps that bind track
together, decide nothing. They were looked at: 16 points against 13 of the bot before in 21 pairs, one company lost on each side. No game of the other maps had been played there.

[`tools/bot-round.sh`](../../tools/bot-round.sh) plays it, in three parts on three machines, with [the switches](bot-trials/houses-round.patch). Each part prints its build, and first plays a game that must end in the same state everywhere.

1. **`joined`, 248 games, seeds 7 to 10.** 40 on the ten maps that bind track together: a measurement. 208 on 26 other maps, in pairs: as it is, and with every line begun at its own track as on those ten.
   **The condition is the one that was declared there:** the new way is used on all maps if by medals (gold 3, silver 2, bronze 1) it is worse in no more games than it is better in, and no more than one company more is lost. Otherwise on the maps with the rule alone.
2. **`mine`, 512 games, seeds 71 to 78,** which nothing was played on. The last word on a mine before a line, by the three conditions of [bot-rules-again-v1.md](bot-rules-again-v1.md), once, on the state that the first round leaves.

**Seen before this was written,** while the bot was made, of the games of the first round, always the side *as it is*: seed 7 of *Crossing the Alps*, *Eastern Canada*, *Ireland*, *Italy*, *Britain*, *Germantown* and *Texas Tea*, all four seeds of *Louisiana*, seed 8 of
*Rhodes Unfinished* and *Italy*, seed 9 of *Britain* and seed 7 of *Germany*, some of them on earlier states of the rule. No game of the other side was.

## What came of the first round

248 games, 2026-12-28 ([table](bot-trials/2026-12-28-houses-joined-seeds-7-10.tsv)), all of b0d3e9a0 with the switches. Parts 1 and 3 were built with rustc 1.100.1 and part 2 with 1.97.0. The check game ended alike in all three, and so did three games of part 3 that were played again with 1.97.0: *Britain* and *Coast to Coast* with seed 9, both long, and *Japan Trembles*.

| 26 maps, 104 pairs | Gold, silver, bronze | Points | Maps with a gold | Lost | Median fortune |
| --- | ---: | ---: | ---: | ---: | ---: |
| As it is | 28, 24, 17 | **149** | 14 | 10 | $5.57M |
| Every line begun at its own track | 16, 17, 25 | 107 | 8 | 9 | $5.19M |

**The condition is missed by far:** with the new way medals are better in 9 games and worse in 30 (two-sided p 0.001). It stays on the ten maps that ask for it, and the bot is as it was.

**Before and after the houses,** a measurement: the same maps and seeds, before by the tables that are on record.

| | Before: points, companies lost | Now | Better, worse |
| --- | --- | --- | --- |
| The 26 maps (`rules-again-seeds-7-10`) | 146, 10 | 149, 10 | 16, 17 |
| The ten that bind track together (the bot of `main` at 5369a82e, before that rule too) | 26, 4 | 17, 1 | 2, 6 |

So houses cost it nothing where it builds freely, and the ten maps are harder for it. There the two rules are not told apart. *Alternate USA* ends without a verdict with three seeds: *pending*, counted as no medal.
