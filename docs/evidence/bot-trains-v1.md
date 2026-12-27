# What the scripted player's trains bring, and what it takes them to bring

The controllers `scripted` and `objective` buy trains by a forecast and give up those that
bring too little. This page has what was measured of both, and the rules that were tried.

## Measured before any change

`objective`, `rivals` 11, the 32 named maps, seed 7: 2,616 trains. The engine's own account of a
train, which the window shows (revenue, fuel, upkeep), beside what the script reckons with.

| Dollars in thousands a train | The script | The account |
| --- | ---: | ---: |
| Forecast for a year, before upkeep | 199 | |
| Came in the first year | 129 | 171, after fuel and upkeep |
| Second and third year, trains that lived three | | 106 and 80 |
| Left in the last year by the 1,194 given up as poor | −26 | +23 |

1. **It cannot see what its trains earn.** It adds up receipts, and a receipt comes with the end
   of a round. The company is paid at every stop. On long lines a round takes more than a year:
   833 trains were given up as having brought nothing, and 337 of them had earned more than they
   cost.
2. **It takes what lies at a station for what comes in a year**, half of it for every trip.

## Declared before the plays

Two rules, `A` and `B`, in a game where locomotives differ in pull:

- **A.** What a train brought is read from its account: revenue in place of the receipts' sum,
  and what it left is that less the fuel and upkeep it really had.
- **B.** A line's first year has what lies there and what comes in a year; every later one has
  what comes in a year. The forecast is the mean over the ten years a locomotive is kept. What
  comes in a year, of a pile that nobody fetches, is what is lost of it: passengers wait 72
  weeks, mail 62, troops 102, of 48 in a year; goods spoil at 0.3 a year. None of these numbers
  is chosen here (`express-v1.md`, `income-of-a-line-v1.md`). What lies at a station that is
  served is what its trains leave, so a further train gets only that; trains of the last year
  are counted as taking theirs first. The half for each trip, and 0.6 for each train beside,
  fall away.

Plays: `objective`, 32 maps, seeds 7 to 10, main with `rivals` 11 against A, B, and both: pairs of
the same map and seed. Looked at: companies lost; the player's fortune by the sign test; points
for medals (3, 2, 1); maps with a gold. A form can be chosen if it loses no more companies, has
no fewer points and no fewer maps with a gold, and more fortunes higher than lower. Of several,
the one with the most fortunes higher. That one is played once against main on seeds 25 to 28,
and goes in only if the same holds there and the sign test has p below 0.05. If none does, both
are written down here as tried and left out.

Added while the plays ran, before any was judged: on the fresh seeds all three are shown by the
sign test, companies saved against lost anew, medals better against worse, and fortunes.

## Seeds 7 to 10

128 games each, `objective`, the 32 maps. Better and worse are against main, game by game, with
p of the sign test.

| | Main | A | B | A and B |
| --- | ---: | ---: | ---: | ---: |
| Gold, silver, bronze | 36, 16, 17 | 40, 20, 22 | 33, 22, 26 | **44, 24, 27** |
| Points | 157 | 182 | 169 | **207** |
| Maps with a gold | 15 | 14 | 14 | **19** |
| Companies lost | 29 | 18 | 13 | **9** |
| Companies saved, lost anew | | 12, 1 (0.003) | 23, 7 (0.005) | 25, 5 (< 0.001) |
| Medals better, worse | | 22, 7 (0.008) | 29, 24 (0.58) | 41, 19 (0.006) |
| Fortunes higher, lower | | 78, 40 (0.001) | 63, 65 (0.93) | 82, 46 (0.002) |

Only both together meet what was declared: A has one map with a gold less, B three golds fewer
and no more fortunes higher. So **A and B** is played on the fresh seeds.

Declared before that: `objective` decides, as above. `scripted` is played on the same seeds for
the same tables; the rules go into it too unless there it loses more companies or has fewer
points.

## Seeds 25 to 28: the last test

A harder bar was set for these seeds than the one declared above, also before any of their games
was looked at: medals better in more games than worse, and companies lost fewer, each one-sided
below 0.05; fortunes and maps with a gold not lower.

128 games each, main with `rivals` 11 against A and B. The p here is one-sided; in the table of
seeds 7 to 10 it is two-sided.

| | `objective`, main | A and B | `scripted`, main | A and B |
| --- | ---: | ---: | ---: | ---: |
| Gold, silver, bronze | 41, 12, 13 | 45, 20, 18 | 38, 17, 14 | 42, 26, 18 |
| Points | 160 | 193 | 162 | 196 |
| Maps with a gold | 14 | 16 | 14 | 16 |
| Companies lost | 24 | 15 | 25 | 15 |
| Companies saved, lost anew | | 16, 7 (0.047) | | 17, 7 (0.032) |
| Medals better, worse | | **33, 21 (0.067)** | | 37, 23 (0.046) |
| Fortunes higher, lower | | 82, 45 (0.001) | | 86, 41 (< 0.001) |

**The harder bar is not met.** `objective` decides, and its medals miss 0.05. The bar first
declared on this page, fewer companies lost, no fewer points or maps with a gold, and the sign
test of fortunes, is met. `scripted` meets both, but it plays the same maps and seeds by much the
same rules, so it is no second, independent test and does not make up for the miss. Every figure
points the same way as on seeds 7 to 10, and most are smaller than there, as is to be expected
where the form was chosen by those seeds.

Two limits of the account: it is the year's "profit" of the window's train list, revenue less
fuel and upkeep, not the revenue alone; and what comes in on the tick that crosses into a new
year is not seen by it (once $105K).

## Seeds 51 to 58: the second and last attempt, declared before it is played

128 pairs were too few for an effect of this size. By the orchestrator's decision there is one
more attempt, with twice the games, on the base that `main` is to have: with the rule that buys a
mine, a well or a farm where it beats the best line. That base against the same with A and B;
`objective`, the 32 maps, seeds 51 to 58, 256 pairs, once. Nothing is pooled with the seeds
before, and neither side is looked at before both are whole.

As it is a second look, medals ask for more. The p are one-sided.

1. Medals better in more games than worse, p below 0.025.
2. Companies lost: not more.
3. Fortunes higher in more games than lower, p below 0.05.
4. Games won with gold, and maps with a gold: not fewer.

If any one is missed, A and B are left out for good. The miss on seeds 25 to 28 stays as written.

Known before it is played, and left as it is: the rule for mines sets 0.6 of a line's forecast
return against a mine's (`LATER` in `player/works.rs`), for a line's later years bring less than
its first. With B the forecast has that in it already, so beside B a line is marked down twice
and mines are bought somewhat sooner. The two rules are played as they merge; no number is
changed for this test.

### Result

Judged once, when both arms were whole, by two sessions apart with the same figures. The plays
are in `bot-trains-v1-seeds-51-58.tsv` (with A and B) and `bot-trains-v1-seeds-51-58-without.tsv`.

| 256 games each | Without | With A and B |
| --- | ---: | ---: |
| Gold, silver, bronze | 82, 40, 38 | **96, 40, 44** |
| Points | 364 | **412** |
| Maps with a gold | 17 | **19** |
| Companies lost | 31 | **23** |
| Companies saved, lost anew | | 19, 11 (0.10) |
| Medals better, worse | | **62, 38 (0.010)** |
| Fortunes higher, lower | | **161, 94 (< 0.001)** |
| The middle fortune | $4.2M | $5.2M |

**All four conditions are met**, and the rules go in as they were played.

Points by map: up most on *New Beginnings* (8 to 20), *Eastern China* (0 to 10, two golds) and
*Mississippi Valley* (9 to 16); down on 8 maps of 32.

**Worse on *Britain*: seven golds in eight games became none**, 22 points to 8. *British Isles*
went from 24 to 19. On *Britain* it is not chance, and the cause is not known yet.

### Where the rules hold

In games whose locomotives differ in pull and whose trains leave a stop at once (`trains` 6), as
the rule for mines does. A game kept from before is played as it was: the first form acted there
too and moved the digest of the play of `session-vanilla-105-no-level`, which holds again. Every
game counted on this page has `trains` 6; twelve of the 256, played again with the program as it
goes in, on `trains` 7, end the same to the dollar.

### Plays on record that moved

All `scripted`, in `crates/rt3play/tests/player.rs` and one in `rt3ctl`; no digest, golden file or
baseline did.

| Play | Before | Now |
| --- | --- | --- |
| *Eastern Canada*, seed 7 | gold in March 1913; 7 second tracks, 28 works | gold in October 1910; 9 and 48 |
| *Central Pacific*, seed 7 | gold in June 1875 | gold in May 1873 |
| *Britain*, seed 7 | gold in June 1844 | **bronze in December 1865**; both others are bought as before. Bronze on each of seeds 7 to 30 |
| *Rhodes Unfinished*, asked whether it buys on after 1928 | seed 10 | seed 16: 29 trains bought in the last five years, 30 there; lost, as before. Seed 10 now has 18 and 15, one train under what the test asks |
| *Ireland*, decisions traced | seed 14 | seed 9: a start on which it both weighs two routes and sells a bond |

## *Britain*, and the speed a goal asks for

**Why it was lost.** Its gold asks for an average of 12 mph. Without the rules the script had, on
seed 51 in 1846, 23 *Firefly* and 17 *Beuth* among 44 trains, 5.0 cars each, 12.8 mph; with them
54 *Adler* and 6 *Beuth*, 7.6 cars, 9.3 mph. Where only so much comes in a year, more trips look
worth nothing, so the cheapest locomotive with the longest train is taken; and what is carried
hardly loses by being late, some 0.1 % of a fare a day. The line was laid and both others were
bought as before. The script had no rule for speed: its golds there came by the way.

Five of the 32 maps ask for speed: *Britain* 12 mph, *Germany* 15 and 20 (freight), *Orient
Express* 20 and 30, *Tex-Mex* 40 and 50 (both passengers and mail), *East of Mississippi* 20, 30
and 40 (freight).

**The rule.** While an open goal asks for an average speed, a train is bought, new or for an old
one, only if its forecast speed over the line, times the part of the forecast that the company's
trains reached last year, is what is asked; where none on sale is, only the fastest. In the games
looked at, trains reach about half to two thirds of the forecast. A railway without a train takes
one that pays, fast or not.

**Seeds 7 to 10,** `objective`, the five maps, 20 pairs, on `freight` 3. Asked before: more points
and no more companies lost.

| | Main | S: without the last sentence | T: slow ones too in a month without a fast one | U: as above |
| --- | ---: | ---: | ---: | ---: |
| Points | 12 | 19 | 15 | **20** |
| Medals better, worse | | 5, 0 | 2, 0 | **6, 0** |
| Companies lost | 0 | **1** | 0 | 0 |

S was declared first and misses what was asked: in *Orient Express*, seed 8, no line paid for a fast
train, and the company had none for seven years. T and U were made for that, and declared before they were
played. By form U is chosen by these seeds, so they prove nothing for it.

**The last test, declared before it is played:** `objective`, the five maps, seeds 61 to 68, 40
pairs, `main` at 8cbd1af0 (`freight` 4) against the same with U, once. All four have to hold:

1. Medals better in more games than worse, one-sided p below 0.05.
2. Companies lost: not more.
3. Games won in gold: not fewer.
4. *Britain* has more golds than without.

Fortunes are shown and not asked: fast trains cost more, and these goals are not of money alone. On a
map whose goals name no speed the rule does nothing; six such maps are played both ways to show it.

### Result: missed, by one game

40 pairs, seeds 61 to 68, played once; the plays are in `bot-trains-v1-speed-seeds-61-68.tsv`.

| | Main | With U | Asked | |
| --- | ---: | ---: | --- | --- |
| Medals better, worse | | **8, 2 (0.055)** | below 0.05 | **missed** |
| Companies lost | 0 | 0 | not more | holds |
| Games won in gold | 0 | 4 | not fewer | holds |
| *Britain*'s golds | 0 | 4 of 8 | more | holds |
| Points | 25 | 35 | | |
| Fortunes higher, lower | | 17, 23 | shown only | |

**So the rule is not proved.** By map, points: *Britain* 7 to 15, *Germany* 8 to 12 (four silvers),
*Orient Express* 2 to 0, *Tex-Mex* 8 and 8, *East of Mississippi* none and none. Both games that
got worse are *Orient Express*, where the 30 mph were not reached in any game: 19 at best. There
and on *Tex-Mex* the script pays for speed that does not suffice.

*British Isles*, *Louisiana*, *Italy*, *Texas Tea*, *Germantown* and *Poland*, whose goals name no
speed, end with the same digest and the same number of orders with and without it (seed 61).

The seeds were played on `trains` 7 though the orchestrator had asked to hold them for `trains` 8:
the message lay unread when they were begun. The result stands as it is.

### The second and last attempt, declared before it is played

By the orchestrator's decision, as for the rules above: the same rule, `objective`, the five maps,
seeds 111 to 126, 80 pairs, once, nothing pooled with the seeds before. Both sides on `trains` 8, by
which a train that comes empty does not stand to unload, nor any creep the last half piece to a
tower. *Changed on 2026-12-27 at 12:00 UTC, before any of these games:* it waits for `trains` 8
however long that takes; before, it was to be played on `main` as it was at 13:00.

1. Medals better in more games than worse, one-sided p below 0.025.
2. Companies lost: not more.
3. Games won in gold: not fewer.
4. *Britain* has more golds than without.

If any is missed, the rule is left out for good.

### What keeps *Germany*'s trains slow

Its gold lacks speed alone: 20 mph for freight, and 13 to 16 were reached with the rule. Read
from its trains at each month's end, seeds 7 to 10, with the rule, 48,639 looks; nothing was tried.

- **They seldom come up to speed.** A train that moves could reach 43 mph where it is, by its
  weight, the slope and the bends, and goes 17. In 82 % of the looks it is below 0.8 of what it
  could reach. From rest to that takes 32 days with a *Duke*, *Crampton* or *S3*, 27 with a *Stirling*.
- **Each stop on the way begins that again.** Under way they stand 10 % of the time for another
  train and 13 % for water, sand or oil. A run without a stop is forecast at 31 to 37 mph on lines
  over 6,000 units; with the stops it is 13 to 14, on 12,000 as on 7,000.
- Not weight: 4 cars and 8 go alike, 18 and 18 mph with the *S3*, 15 and 15 with the *Duke*. Not
  breakdowns, 1 %. Bends take 18 % of what could be reached, which is seldom reached.
- By locomotive, under way: *Class P8* 15.0 mph, *S3* 14.7, *Stirling* 13.1, *Duke* 11.2,
  *Fairlie* 7.1. **None on sale comes to 20** on the lines as they are; fewer stops would have to.

Track C measured the same day by day in the original since: a stop at a tower takes 9.5 days there too and
begins from rest, and coming up to speed is alike to the day. But a train of ours crept the last half
piece at 1 mph, 2.8 days lost at each tower and 2 to 3 at a station with nothing to do. `trains` 8 mends
that; the figures above are of `trains` 7.

**The mean speed the medals read, measured by Track C** in the original and in the engine with `trains` 8, in mph, as it stands after the first and
the second January:

| Line | Original | Ours |
| --- | --- | --- |
| *Philadelphia* to *New York* | 7.8, 16.8 | 7.8, 16.2 |
| Milk | 25.1, 21.5 | 24.8, 21.2 |
| *Albacete* to *Valencia* | 18.9, 18.3 | 16.6, 18.6 |
| Wool | 18.8, 20.0 | 19.4, 18.2 |

Seven of the eight are within a tenth, one is 12 % low. So the engine's speeds are not what keeps a medal for speed away; the trains
the script buys and the lines it runs them on are. These are four lines of a young company; a railway of sixty trains that wait for each other was not compared.

## A place for a train, declared before any play

The script looks after 60 trains at the most, a number of its own and not of the game
(`MOST_TRAINS`). Of eleven games looked at, eight came to it, after 4 to 23 years. There a new line
takes the place of the train that leaves least, if it is to bring 2.5 times as much; but it is
still chosen by what it returns for a dollar, and a further train on track that is there is never
weighed.

**The rule P:** with all places taken, a plan is worth what it brings in a year less a tenth of all it
costs, as a locomotive is already reckoned. The plan worth most is taken, a further train on track that
is there among them, if that is over 2.5 times what the train leaves whose place it takes. Below
60 trains nothing changes.

`objective`, the 32 maps, seeds 7 to 10, 128 pairs, `main` at 8cbd1af0 against the same with P. It
goes on to fresh seeds (81 to 88) if it has more points, no more companies lost, no fewer maps with
a gold, and more fortunes higher than lower. Else it is left out.

## The double count, declared before any play

**What it does.** The rule for mines sets 0.6 of the best line's return against a mine's, for a line's
later years bring less than its first. The forecast has had that in it since rule B, so a line is
marked down twice. Read on *Texas Tea*, seeds 101 to 103: of $1.1M nearly all goes into two coal mines and one
or two farms by June 1888, and no money is left for a line; two of the three companies never had a train in 15
years. In seed 102 *Dallas* to *Fort Worth* was forecast to return 0.21 of its price a year, 0.13 after the second
mark-down. Companies lost there, 8 games each on different seeds: neither rule 1, mines alone 2, A and B alone
1, all together 6.

**The change D:** the best line's return is compared as it is forecast. The 0.6 falls away; no other
number is touched.

**Choosing:** `objective`, the 32 maps, seeds 7 to 10, 128 pairs, `main` at 8cbd1af0 (`trains` 7) with and
without D. It goes on if it has no fewer points, no more companies lost and no fewer maps with a gold.

**Last word:** seeds 71 to 78, 256 pairs, once, on `trains` 8, p one-sided. All have to hold: medals
better in more games than worse, below 0.05; companies lost not more; fortunes higher in more games than lower, below
0.05; games won in gold and maps with a gold not fewer. *Texas Tea*, *California Island*, *South East USA* and
*Pacific NW* are shown by themselves beside the sum.

## Result for the place of a train: left out

Seeds 7 to 10, 128 pairs, 65 of them the same game to the last digest.

| | Main | With P | Asked | |
| --- | ---: | ---: | --- | --- |
| Points | 207 | 205 | more | **missed** |
| Companies lost | 11 | 11 | not more | holds |
| Maps with a gold | 18 | 17 | not fewer | **missed** |
| Fortunes higher, lower | | 30, 33 | more higher | **missed** |

Medals better in 1 game and worse in 4; the middle fortune $5.41M and $5.45M. **Left out; no fresh seeds
are spent on it.** To choose by what a place brings and not by the return for a dollar makes no difference
that shows. Whether 60 is the right number of trains is another question, and still open.

## *Poland*, for later

The map gives the player a railway that loses: $467K, three trains bought in 1973, some $940K a year of costs
for $172K taken in. Track C read the original's own books of January and February 1993: train maintenance is
$236K a year there and $257K here, so **the engine is right in the main**, against what was
suspected here from the map's books of the years before ($85K to $105K). The railway has to be saved, and the
script cannot: it spends $150K on five towers in the first month, keeps the trains that lose, and finds no line
over its threshold among 997.

## Result for the double count: left as it is

Seeds 7 to 10, 128 pairs, 21 of them the same game.

| | Main | With D | Asked | |
| --- | ---: | ---: | --- | --- |
| Points | 207 | 205 | no fewer | **missed** |
| Companies lost | 11 | 11 | not more | holds |
| Maps with a gold | 18 | 17 | no fewer | **missed** |

Medals better in 16 games and worse in 17, fortunes higher in 54 and lower in 53. **It goes no further**; seeds
71 to 78 are not played. To mark a line down twice is wrong as a sum and does no harm on the whole: a mine
first and a line first come out even. By map, points: *Texas Tea* 0 to 5 (lost 3 to 1), *Chicago to New York* 6 to
11, *East of Mississippi* 0 to 4; *Argentina Opens Up* 8 to 2, *Japan Trembles* 4 to 0, *Mississippi Valley* 11 to 8.
*California Island* 3 and 3; *South East USA* 11 and 12; *Pacific NW* none and none, lost 2 to 0. Four games a map
are few, and none of these is proved.

**Found beside it: price and receipts of a line can belong to stations of two sizes.** *Corrected the same day; the
first writing here had it the wrong way round.* To see what a town has, the script builds the largest station that it should
have and the cash pays for, reads the lists there, and takes it back. The lists are kept; the price goes by the
cash of the day. On *Texas Tea*, seed 102, *Dallas* to *Fort Worth* costs $595K and returns 0.21 a year in January 1888,
with $1.1M in hand: that is the price and the receipts of the larger stations, and right as far as it goes. In July, with $68K, it
says $295K and 0.47, for the same $172K: the price of small stations with the receipts of larger ones. **So a
poor company sees its lines too good.** What small stations would bring is never asked.

## The size of a station in the plan, declared before any play

**The rule Z.** Where a town has no station yet, the survey reads the lists of each size, from a small one up to the
one a town of so many houses should have, as far as the cash pays for it. A new line is reckoned for each pair of
sizes that was read and can still be paid for, each with the price and the lists of its own; the pair that returns most for
a dollar is the plan, and the line is laid with those sizes, or smaller ones where the money falls short.
Stations that stand are left as they are.

It may well lose: with small stations alone the script won 29 of 64 games in gold and with larger ones 61
([station-sizes-v1.md](station-sizes-v1.md)), and what a larger station brings to later lines is in no plan.

**Choosing:** `objective`, the 32 maps, seeds 7 to 10, 128 pairs, `main` at a2c775a9 (`trains` 8) with and without
Z. It goes on if it has no fewer points, no more companies lost and no fewer maps with a gold. **Last word:** seeds
71 to 78, 256 pairs, once, by the four conditions that were set for the double count. *Texas Tea* and *California
Island* are shown by themselves.

## The speed a goal asks for, last word: left out

Seeds 111 to 126, 80 pairs, both sides on `trains` 8, judged once.

| | Main | With U | Asked | |
| --- | ---: | ---: | --- | --- |
| Medals better, worse | | 18, 6 (0.011) | below 0.025 | holds |
| Companies lost | 1 | **2** | not more | **missed** |
| Games won in gold | 0 | 7 | not fewer | holds |
| *Britain*'s golds | 0 | 7 of 16 | more | holds |
| Silver, bronze, points | 0, 53, 53 | 10, 31, 72 | | |
| Fortunes higher, lower | | 23, 56 | shown only | |

**One company more was lost, and none was allowed. So the rule is left out for good,** as was declared; it is out of the
program, and kept as `bot-trials/speed.patch`. One company saved and two lost anew say little by themselves, and that
condition was as strict as it was because it was written so before play.

By map, points: *Britain* 15 to 28, *Germany* 16 to 26 (15 mph and silver, never the 20 of its gold), *Orient Express* 5 to
2, *Tex-Mex* 16 to 15, *East of Mississippi* 1 and 1. It pays where the speed asked is within reach and costs where
it is not: 30 mph on *Orient Express*, 18 at best; 50 on *Tex-Mex*, 31 at best.

## A speed within reach, declared before any play

A different rule, by the orchestrator's decision. Its reason stands without the games above: a speed that nothing on
sale reaches is not worth paying for. Those games suggested it, so they prove nothing for it.

**The rule V.** For each line, of the average speeds that the medals still open ask for, each medal by itself, the highest
is taken that some train on sale reaches: its forecast speed over the line times the part of the forecast that the
company's trains reached last year, 1 before a year is over. Only trains that reach it are then bought, new or for an old one.
Where none on sale reaches the speed of any open medal, the train is chosen as without the rule. A railway without a train takes one that
pays, fast or not, as before. Express and freight are not told apart, and no number is chosen by hand.

**Choosing:** `objective`, the five maps, seeds 7 to 10, 20 pairs, on `main` as it is then. It goes on if it has more points and
at most one company more lost.

**The last word:** seeds 141 to 160, 100 pairs, once, nothing pooled; the third look at speed, so the bar is harder. All
have to hold:

1. Medals better in more games than worse, one-sided p below 0.01.
2. Companies lost: at most one more than without. (*Not more*, on a base of one in eighty, was a coin's toss, and a badly
   made condition of the last test; its verdict stands.)
3. Games won in gold: not fewer.
4. *Britain* has more golds than without.

If it misses, speed is closed until the owner opens it.

## Result for the size of a station: left out

Seeds 7 to 10, 128 pairs, on `trains` 8.

| | Main | With Z | Asked | |
| --- | ---: | ---: | --- | --- |
| Points | 203 | 192 | no fewer | **missed** |
| Companies lost | 13 | 10 | not more | holds |
| Maps with a gold | 20 | 15 | no fewer | **missed** |
| Gold, silver, bronze | 48, 23, 13 | 37, 31, 19 | | |

Medals better in 12 games and worse in 23, fortunes higher in 50 and lower in 73. **Left out; seeds 71 to 78 are not played.**
What pays most for a dollar on the first line is a small station, and the town is served by half from then on.
*Texas Tea* 3 points and 3, lost 3 to 1; *California Island* 3 to 0.

## The first line's money, declared before any play

On `main` *Texas Tea* still loses 3 companies in 4: they buy mines with all they have, and nothing is left when a line would pay.

**The rule K.** While the railway has no train, the price of its first line stays in hand: of the lines that the money pays for and
that bring anything, the one that returns most for a dollar, whether or not it is good enough to be laid today. Works that
stand, mines or others, are bought only with what is over that. With the first train the rule ends. No number is chosen.

**Choosing:** `objective`, the 32 maps, seeds 7 to 10, 128 pairs, `main` at a2c775a9 with and without K. It goes on if it has
no fewer points, no more companies lost and no fewer maps with a gold. **The last word:** seeds 71 to 78, 256 pairs, once:
medals better in more games than worse, one-sided p below 0.05; companies lost not more; fortunes higher in more games than
lower, below 0.05; games won in gold and maps with a gold not fewer. *Texas Tea*, *California Island* and *Pacific NW* are shown by
themselves.

### If both V and K pass, declared before either is judged

Each has its last word on `main` alone: V on seeds 141 to 160, K on 71 to 78. As they may work against each other, both
together are then played once against `main` before both go in: `objective`, the 32 maps, seeds 7 to 10, 128 pairs. Medals have
to be better in more games than worse, and companies lost and games won in gold no worse than with the better of the two
alone on the same seeds. V is without effect on the 27 maps whose medals ask for no speed, so there V alone is `main`.

Another track tries a rule of its own in the same script (`claude/track-b-date`). Whichever passes first is merged first; the
other merges `main` and repeats its choosing round before its pull request.

## Result for a speed within reach: left out, and speed is closed

Seeds 7 to 10, the five maps, 20 pairs, `trains` 8: 12 points and 12, no company lost with or without, **no medal better and
none worse**. More points were asked, so it goes no further, seeds 141 to 160 are not played, and by what was declared
speed is closed until the owner opens it. The round for two rules together falls away with it.

It stops short: *Britain* comes to 10 and 11 mph from 8 and 9, of 12 asked; *Germany* to 12 to 14 from 9 to 11, of 15. *Tex-Mex* falls
in two games, 24 to 17 and 21 to 18 mph, with a fortune of $2.7M for $21.9M and $3.9M for $12.6M. Why it falls short is not
measured. One thing that would do it: only trains bought where the speed is in reach are fast ones, the others are chosen as
before, and the medal asks for the average of all.

## Result for the first line's money: left out

Seeds 7 to 10, 128 pairs, `trains` 8, 43 of them the same game.

| | Main | With K | Asked | |
| --- | ---: | ---: | --- | --- |
| Points | 203 | 207 | no fewer | holds |
| Companies lost | 13 | 10 | not more | holds |
| Maps with a gold | 20 | 18 | no fewer | **missed** |
| Gold, silver, bronze | 48, 23, 13 | 49, 20, 20 | | |

Medals better in 12 games and worse in 13, fortunes higher in 44 and lower in 41. **Left out; seeds 71 to 78 are not played.** It
mends what it was made for, *Texas Tea* 3 points to 9 and 3 companies lost to none, and *Pacific NW* loses 1 for 3; *California Island* goes 3 to 0,
*Argentina Opens Up* 8 to 2, *South East Australia* 8 to 5. Three rules now have tried a line before a mine (D, Z and K) and none was
better on the whole: which of the two is right first is a matter of the map, and what tells them apart is not found.

## Ninety trains for sixty, declared before any play

`MOST_TRAINS`, 60, is the script's own number: *the most trains one person looks after*. Nothing measured speaks for it.
**The change M:** 90, the one other number that was named before; no third is tried on these seeds. What hangs on it goes with
it: a train for the goal may still go a third over it, and the look round at a year's end stops when it is reached.

**Choosing:** `objective`, the 32 maps, seeds 7 to 10, 128 pairs, a2c775a9 with 60 and with `--trains 90`. It goes on if it has no
fewer points, no more companies lost, no fewer maps with a gold, and more fortunes higher than lower. **The last word**
is on seeds 71 to 78, 256 pairs, once, on `main` as it is then: medals better in more games than worse, one-sided p below 0.05;
companies lost not more by over one in a hundred games; fortunes higher in more games than lower, below 0.05; games won
in gold and maps with a gold not fewer.

## A line or a mine first: looking for a sign

Read, not played for: what the script sees in the first month of each of the 128 starts of seeds 7 to 10, beside how D, Z and K
came out there. Nineteen signs were tried (the line's return, cost, length, share of passengers, the mine's yield and price, cash, debt,
the years left, what the goal asks, and their ratios) by the rank correlation with the medals that K moved, 82 games.

- **The best mine's yield is the only one that stands out:** −0.32 with K, −0.22 with D, −0.21 with Z. The poorer the mines, the
  better a line first. It fits the five maps that were named: *Texas Tea* 12.5 % and *Pacific NW* 14.5 % gain by a line first,
  *California Island* 15.5 %, *South East Australia* 15.8 % and *Argentina* 15.9 % lose. It does not fit *Russia* (12.7 %, worse),
  nor *Mississippi Valley* and *Central Pacific* (15.7 and 15.3 %, better with K and worse with D).
- **It is weak.** Of nineteen signs with no meaning the best reaches 0.32 once in twenty times. The three trials have their
  seeds in common, so they are not three witnesses. And a rule from it needs a number between 14.5 and 15.5 %, read off these same games.
- **The line's return against the mine's does not tell them apart:** 0.14 and 0.13 on *Texas Tea*, 0.18 and 0.16 on *Argentina*.
- **How long the mines take to pay for the first line** looked like the reason and is not. In one game each, *Argentina*'s mines bring
  $341K in the first year, and the railway begins in the fourth year with 15 trains; *Texas Tea*'s bring $132K against a line of $595K, and the first train comes in the
  twelfth. But over all games the years to wait say nothing (0.13; by chance in one of four), and *South East Australia*
  waits as long as *Texas Tea*.

**So there is no sign good enough for a rule.** If one is wanted all the same it is the mine's yield, with its number declared as read off here,
and it has to be chosen and proved on seeds none of these games had.

## The maps without a gold, and what stops them

Read, nothing played for it but single games for their diaries. `main` at a2c775a9 (`trains` 8), `objective`, seeds 7 to 10, and
111 to 126 (at 064e4a50) for the five maps with a speed: 4 or 20 games a map. *California Island*, never gold in the campaigns, has one here. Shares are the median
of what is reached of what the **gold** asks; what is met in nearly every game is left out. Nearest first.

| Map | Now | What the gold lacks | By | What stops it |
| --- | --- | --- | --- | --- |
| *Russia* | 3 silver, 1 none | troops 75 % of 175; weapons in 2 of 4 | 1878 | **late**: the goal's lines begin in 1870 |
| *Britain* | 19 bronze, 1 none | speed 71 % of 12 mph | 1865 | speed, closed |
| *South East Australia* | 4 silver | book value 88 %, wool 92 %, own fortune 32 % of $5M | 1975 | money: 4 trains in 1958, the ninth year |
| *Germany* | 20 bronze | speed 50 % of 20 mph, nothing else | none named, silver 1902 | speed, closed |
| *Tex-Mex* | 20 bronze | speed 50 % of 50 mph; own fortune in 12 of 20 | 2018 | speed, closed |
| *Dutchlantis* | 4 silver | uranium 10 % of 10 loads, nothing else | 2050 | **late**: the line is begun in 2042, with $14.8M a year coming in |
| *Japan Trembles* | 1 silver, 3 none | meat 16 % of 100 loads, clothing 80 % of 50 | 1985 | **late**: the last line in February 1978 |
| *Orient Express* | 5 bronze, 15 none | the line in 5 of 20; speed 37 % of 30 mph; own fortune 66 % of $15M | 1913 | **late, and the price of a right is forgotten** (below) |
| *Coast to Coast* | none | both lines in no game; book value and profit 47 %, met in 1 of 4 | none named, bronze 1915 | **a wrong last date**: it sees 13 years left in 1913, and is lost in January 1916 |
| *East of Mississippi* | 1 bronze, 19 none | loads 8 % of 20,000; speed 74 % of 40 mph; book value 77 % | none named, bronze 2015 | no train for some 18 years of 26, in the game read |
| *Pacific NW* | none, 3 of 4 lost | furniture, meat and livestock, all 0 % | none named, bronze 1956 | no train at all in the game read |
| *Poland* | none, all lost | everything | 2018 | a railway that loses from the start |

**Speed stops three, no railway or a poor one for years three, a goal begun late four, the wrong last date one, Poland is by itself.**

**Late.** Lines for the goal wait until they can be paid three times over or until nine years are left (`left < 9.0`, four places in
`player.rs`), whatever is to be done by them. The diaries show it on all four maps, one game each: 1870 for 1878, 2042 for 2050, 1978 for 1985, 1906 for
1913. A line that has only to be there by the date loses nothing by that; **one that has to carry loads by the date loses the years they need**.

**The right that is forgotten.** `rights_cost` counts the rights of the town a hop goes to, and none for the town the line begins at. *Orient Express*, seed 7:
in January 1910 it has $7.1M for a line reckoned at $6.3M, buys the right in the Ottoman Empire for $6.5M that was in no reckoning,
has $0.6M left, saves again for three years and is not done by the date. The line really costs $12.8M. *Crossing the Alps*, *New Beginnings* and *Coast to
Coast* begin a line in a closed territory too. In the last the right cannot be had at first, and the line is reckoned as if it could.

**What was tried of this before** ([experiments-tried.md](../experiments-tried.md)): laying the goal's line hop by hop sooner, for all goals alike, came out
even in its last word (7 better, 7 worse; 21 and 12 over all its 256 pairs, p 0.16). To reckon the beginning back from the date for the goods a goal asks was named there and never measured.

## Result for ninety trains: sixty stays

Seeds 7 to 10, 128 pairs, `trains` 8, 60 of them the same game.

| | 60 | 90 | Asked | |
| --- | ---: | ---: | --- | --- |
| Points | 203 | 207 | no fewer | holds |
| Companies lost | 13 | 13 | not more | holds |
| Maps with a gold | 20 | 20 | no fewer | holds |
| Fortunes higher, lower | | 30, 37 | more higher | **missed** |

Medals better in 3 games and worse in 3: the points are *Chicago to New York* alone, 5 to 11. **Left out; seeds 71 to 78 are not
played.** The number of trains does not hold the script back.

## The rights where a line begins: a fault mended, declared before any play

The rights of the town where a line for the goal begins are in its price now (`rest_of`), and a line whose first rights nobody
sells is not saved for. Its test: `the_rights_where_a_line_begins_are_in_its_price`.

**The bar, as for a mended fault:** `objective`, on `main` with money 4, freight 5 and the verdict on Track B's date in it, with
and without the change. *Orient Express*, *Crossing the Alps*, *New Beginnings* and *Coast to Coast*, seeds 7 to 10, 16 pairs: medals worse
in at most two games more than better, and at most one company more lost. The other 28 maps are played both ways with seed 7 and have to
end with the same digest. No fresh seeds.

## A line that loads have to go over, declared before any play

On top of the mended rights. What waits for the last nine years is not the train for a cargo, which is sent from the fourth year on, but
the **line** it has to go over.

**The rule F.** While a medal that is played for asks both for a line between places and for loads of a named cargo, and those loads are not
all there, its line is begun from the fourth year on as soon as the money in hand pays for all that is left of it 1.1 times, as in
the last nine years, and not 3 times. Until the last nine years no money is put by for it, as now. 1.1 and the fourth year are the
script's own; nothing else changes. A line asked for without loads waits as before: laying those sooner came out even.

**The maps:** nine of the 32, by what their medals ask: *Central Pacific*, *Chicago to New York*, *Crossing the Alps*, *Dutchlantis*, *Eastern
China*, *Japan Trembles*, *Louisiana*, *Russia*, *South East USA*. The other 23 are played both ways with seed 7 and have to end with the same digest.

**With Track B's rule M,** by which money put by for the goal may go into what brings it back before the date: F puts nothing by, so M finds
no more to spend by it. They meet only in the last nine years, on what F has not laid by then, and there both work as each does alone. If M is
in `main`, both sides have it.

**Choosing:** `objective`, the nine maps, seeds 7 to 10, 36 pairs, on `main` with money 4, freight 5 and the verdict on Track B's date in it, and with the
mended rights on both sides. It goes on if it has more points, no fewer maps with a gold and at most one company more lost. **The last word:** seeds
141 to 156, 144 pairs, once: medals better in more games than worse, one-sided p below 0.05; companies lost at most one more (one in a
hundred games); games won in gold and maps with a gold not fewer.
