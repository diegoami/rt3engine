# What the bot's wins owe to what no person sees (v1)

2026-12-27, [#556](https://github.com/diegoami/rt3engine/issues/556). [fair-play-v1.md](fair-play-v1.md) names three things that weigh in the bot's plans and that the window does
not show. This page measures the first two by taking them away. **It is a measurement, there is no bar**, and nothing here goes into the program by itself.

## Declared before any play

`objective`, the 32 maps, seeds 7 to 10, 128 pairs each, a2c775a9 (`trains` 8) as it is against the same with blinkers 1, with 2, and with both. Shown for each: medals better and
worse, golds, silvers, bronzes, maps with a gold, companies lost, fortunes. The games without blinkers are those of the trials of 2026-12-27.

**Blinkers 1: who wants to travel where.** At each station, also at one built to look, the bot reads what the station's sheet in the window gives:

- those whom a line of its own takes where they want to go: town, kind, loads and fare, as now;
- of all others together: the sum of loads, to a tenth, and the names of the three towns most go to, in their order.

In place of what it is not told it reckons that 0.23, 0.11 and 0.07 of that sum go to the three, as passengers, and that nobody goes anywhere else. Those are the means over 1,466 towns on
the first day of the 32 maps with seed 1, which is played in no trial: what somebody knows who has played before, for the window tells it of each line once it is laid. The fare is the way
between the towns times the mean fare for a unit of way of all travellers it is told of at its own stations. Before there are any it is $6.60 a unit, the mean of the same first days,
whatever the year; it runs from $11.40 in the 1820s to $4.90 in the 1980s, so this guess is off by up to a half.

**Blinkers 2: how long a train takes and what fuel.** No line is run in thought any more.

- **Minutes** are the straight way over a speed: that of the window's table for the locomotive, on the level, with so many cars, in whole miles an hour, times a part. The part is what
  its own trains made of that table's speed over their trips of the last year, the time at the first stop taken off: what somebody sees who follows trains with the calendar. It is read at each year's end, and is ½
  before there is a trip. Slopes and age are not looked at.
- **Fuel** is a sum a year for each train, whatever its locomotive: *Running trains* in the ledger of last year over the trains there at its end. Before there is a year with trains it is as much as the locomotive's upkeep.

The third thing, numbers of the program, stays with the bot in all four. So does looking by building.

## The strict set, declared before any play

By the orchestrator's decision, after Track C looked at the original's own windows (`what-the-original-shows-v1.md`): the original tells **nothing of travellers until two places are joined**. A preview of a
station has its reach, buildings and price; a station without a line shows no passengers and no mail, though some waited. With a line it gives a sum of each, and the company's other stations with what a load
brings there and how many would go. Of a locomotive it gives price, upkeep and speed by cars and slope in numbers, and no time or fuel for a route.

**Blinkers 3, with blinkers 2 beside them:** `objective`, the 32 maps, seeds 7 to 10, 128 games against the same base. Begun when the 384 above are through.

- **Those whom a line of its own takes where they want to go** the bot reads as before: by station, loads and fare.
- **Of all others it is told nothing**, no sum and no names. It reckons them from the map: the houses that a station of the size it would build reaches at each of the two towns, which the preview counts, multiplied, times

| Straight way between the towns, in units | Loads for a thousand pairs of houses |
| --- | ---: |
| under 3,000 | 8.6 |
| to 6,000 | 4.8 |
| to 9,000 | 1.6 |
| to 12,000 | 0.85 |
| to 15,000 | 0.48 |
| farther | 0.1 |

  These are means over the first day of the 32 maps with seeds 1 and 2, 3,008 towns, which no trial uses: a player's experience of other games. (Loads and houses of a town go together with a correlation of 0.85 there.)
- **It corrects them by its own stations:** at each year's end the whole table is multiplied by what the sheets of its own stations tell for the pairs it has joined, over what the table would say for them.
- **The fare** is reckoned as with blinkers 1. All reckoned travellers count as passengers.
- **Minutes and fuel** as with blinkers 2.

What stays with the bot, though the original does not give it, are the numbers of the program: patience, spoiling and ageing, which the original has in words alone.

**Goods are fair.** *Added before any game of this set was played:* Track C saw in the running original (*Crossing the Alps*, 1877) that its cargo map gives price and amount in numbers at every place from the first day,
before anything is built, and that a station without a line shows every cargo in its reach with loads and price. For passengers the same map says 0.0. So the bot may read goods at a station that it builds to look.
