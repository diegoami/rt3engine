# The bot and the rights it lacks (v1)

2026-12-28, #554. On the ten maps that bind track together the bot lost 27 of 40 games ([bot-houses-v1.md](bot-houses-v1.md)). In 15 of them it never bought a train. This page says why, and what its version 6 does about it.

## What loses those games

Read from the kept results of the round, all as the bot played it with version 5.

| Map | Lost of 4 | Trains | Why |
| --- | ---: | --- | --- |
| *California Island* | 4 | none, ever | It left every town out where the company lacks the right: 23 of 25. The map opens two and says: "Connect the city of Santa Rosa to Winnefred and they will give you immediate access rights to the rest of California." The bot did not read that; bought, the right costs $100M |
| *State of Germany* | 4 | none, ever | All 122 towns are closed. Its goal counts joined states, which the bot does not work on. The best line of the first day costs $1.7M with its right, where there are $1.1M, and brings 3 % a year |
| *Southern Pacific* | 4 | none, ever | In the game that was read (seed 7) the bot took down the only station the company begins with as idle in 1862. All track has to join one's own there, so no line could begin again |
| *Central Pacific* | 4 | none in 3 | It sees all its towns and has a line that brings 18 % a year. It buys farms first, by the rule of a mine before a line. That rule stays ([bot-rules-again-v1.md](bot-rules-again-v1.md)): on this map it was 14 points without it and 12 with it, in eight games each |
| *War Effort* | 4 | the one it begins with | Nobody can win it in this engine yet: the map bars track, stations and trains, and its first loads of ammunition and weapons are missing. **It is left out of points and trials** |
| *Rhodes Unfinished* | 3 | yes | The line was not there in time |
| *Chicago to New York* | 2 | yes | the same |
| *Crossing the Alps* | 1 | yes | the same |
| *Alternate USA* | 1, and 3 without a verdict | 80 | Its goals are loads into regions, all at 0. Only gold can be had there, from the end of 1950 on; silver, bronze and the loss ask for the year the game begins and never come. That is the map's own mistake, in the original too. **A game without gold counts as no verdict** |

None of this comes from the houses in the way: the bot before bought no train in any of the 15 either.

## What version 6 was to do

*The three rules as they were first tried. Only the second is left; see the end of this page.*

1. **It looks at every town,** as somebody does who sees the houses and the prices there without a right to build. The price of a right counts with the first line to its territory, and it is bought only with a line that is laid: all is tried on a copy of the game first, on which no day passes.
2. **It does what is offered for a line** (`offers.rs`): where the map has told the player that joining two towns brings a right it lacks, or at least as much money as the line costs, that line is laid first. An offer counts from the day on which both towns stood in a text that was shown. *California Island* alone has such an offer, from the first day. (*Rhodes Unfinished* promises $2M for a line too, but on a further condition that is not told, and the bot leaves it alone.)
3. **Where all track has to join one's own, it keeps the last station,** though no train uses it.

**Tried and left out: work on joined territories.** *State of Germany* alone counts them. Begun early, or when the date was near, it won no medal in seeds 7 to 9, and lost at least one company in each of its forms, where none was lost before. The forms:

- the cheapest line to a new state as soon as nothing else pays, with a third in reserve, and the same with a tenth: a line of $1.4M that no train ran on;
- the same, but only a line whose plan brings more than it costs to keep: no money was left for the train;
- line and train laid together or not at all, and near the date the cheapest: that one could not complete the goal and ruined the company in two of three games.

## How it is judged

*Written before any of the games compared here was played.* Version 5 against version 6, vanilla 1.05, *Normal*, seeds 211 to 218, which nothing was played on before. `tools/bot-versions.sh` plays them, each version from its own commit, by [the list of games](bot-trials/rights-games.txt).

- **On *California Island*, *State of Germany* and *Southern Pacific*,** 24 pairs: medals better in more games than worse.
- **On ten other maps with rights to buy,** *Argentina Opens Up*, *Germany*, *Italy*, *New Beginnings*, *Orient Express*, *Pacific NW*, *Poland*, *Spanish Mainline*, *Tex-Mex* and *Third Republic*, 80 pairs: nothing worse. That is: points not fewer (gold 3, silver 2, bronze 1), medals not worse in more games than better, and no more than one company more lost.

If the first holds and the second does not, rule 1 is taken out for the lines that pay for themselves, and stays for those of the goal; that is another version, and is measured again on other seeds.

**Seen before this was written,** while it was made: seeds 7 to 10 of *California Island* (bronze, silver, silver, silver with the three rules), 7 to 9 of *State of Germany*, 7 to 9 of *Southern Pacific* and two of *Central Pacific*, some on forms that were left out. Of the ten other maps one game was played with it, to try the runner: *Italy* seed 8, silver with both versions. Four games of the test, seeds 211 and 212 of *California Island*, were begun too early and stopped after seconds; what they had written was deleted unread.

## What came of it

208 games, 2026-12-28 ([table](bot-trials/2026-12-28-rights-seeds-211-218.tsv)), version 5 of b0d3e9a0 and version 6 of ab494610, one machine.

| | Gold, silver, bronze | Points | Lost | Better, worse |
| --- | ---: | ---: | ---: | --- |
| Three maps, 24 pairs: version 5 | 0, 1, 1 | 3 | 0 | |
| version 6 | 0, 2, 6 | **10** | 0 | 6, 1 |
| Ten maps, 80 pairs: version 5 | 18, 14, 17 | 99 | 10 | |
| version 6 | 19, 11, 19 | **98** | 10 | 2, 3 |

**The first condition holds.** All of it is *California Island*: a medal in all eight games, against two. *State of Germany* and *Southern Pacific* are lost in every game with both.
**The second is missed,** by one point and by one game: "nothing worse" was asked. Medals changed on *Italy* and *New Beginnings* alone. As small as that is, it is what was written down.

## The second form

As said above for this case: **a line that has only to pay for itself buys no right any more; a line of the goal's does.** The other two rules stay, and it still looks at every town.

*Written before any of its games was played:* the same two conditions, the same 13 maps, against version 5 again, seeds 221 to 228, which nothing was played on. If one of the two is missed again, rule 1 goes altogether, and what is offered for a line and the last station are put to a test without it.

### What came of it

208 games ([table](bot-trials/2026-12-28-rights-seeds-221-228.tsv)), version 5 of b0d3e9a0 and the second form of 58211f84.

| | Gold, silver, bronze | Points | Lost | Better, worse |
| --- | ---: | ---: | ---: | --- |
| Three maps, 24 pairs: version 5 | 0, 1, 0 | 2 | 0 | |
| the second form | 0, 4, 4 | **12** | 0 | 7, 0 |
| Ten maps, 80 pairs: version 5 | 17, 11, 19 | 92 | 10 | |
| the second form | 17, 11, 18 | **91** | 10 | 0, 1 |

The first condition holds, again by *California Island* alone. **The second is missed again,** by one game: *New Beginnings* seed 226, a bronze that was not won. So rule 1 goes altogether, as was said. The bot looks at no town where it lacks the right, and buys one only as version 5 did.

## The third form: what is offered, and the last station

*Written before any of its games was played.* Version 5 against rules 2 and 3 alone, seeds 231 to 238, which nothing was played on:

- **On *California Island*, *State of Germany* and *Southern Pacific*,** 24 pairs: medals better in more games than worse.
- **On the five other maps where one of the two rules can do anything,** those that bind track together, with a verdict that can be had: *Central Pacific*, *Chicago to New York*, *Crossing the Alps*, *Dutchlantis* and *Rhodes Unfinished*, 40 pairs: nothing worse, as above.
- **On the ten maps of the first two trials,** one pair each with seed 231: the same digest at the end, for nothing is offered there and no station has to be begun at.

If the second is missed, neither rule comes in without a decision of the orchestrator's.

### What came of it

148 games ([table](bot-trials/2026-12-28-rights-seeds-231-238.tsv)), version 5 of b0d3e9a0 and the third form of b557d32f.

| | Gold, silver, bronze | Points | Lost | Better, worse |
| --- | ---: | ---: | ---: | --- |
| Three maps, 24 pairs: version 5 | 0, 0, 1 | 1 | 0 | |
| the third form | 1, 1, 4 | **9** | 1 | 6, 1 |
| Five maps, 40 pairs: version 5 | 4, 15, 10 | 52 | 0 | |
| the third form | 4, 15, 8 | **50** | 0 | 1, 3 |

The first condition holds, and so does the third: ten of ten pairs end with the same digest. **The second is missed.** Medals changed on *Rhodes Unfinished* alone; the four others end with the same digest in every pair.

**The two rules never act on the same map.** The kept station acts on *Rhodes Unfinished* and *Southern Pacific*: it lost points on the first and won nothing on the second. What is offered acts on *California Island*. Shown without another trial, by playing seeds 231 to 238 of the three maps with rule 2 alone: *Rhodes Unfinished* and *Southern Pacific* end with version 5's digest in all 16 games, and *California Island* with the third form's in all eight.

So **rule 2 alone is version 5 on every map but *California Island***, and there it is what was measured: over the three trials, whose forms differ, 22 medals in 24 games against 4, better in 19 pairs and worse in 2. One company was lost there for none. That rule 1 or 3 had a part in the first two trials there is not ruled out; the third had rule 2 to act there alone.

## The choice, and its test

**By the orchestrator's decision of 2026-12-28 rule 2 is to come in alone and the kept station goes,** if it holds in one more trial. For this form was chosen after the results of the third trial were seen, whose second condition was missed.

*Conditions written before any of the games was played,* seeds that nothing was played on, version 5 of b0d3e9a0 against rule 2 alone:

1. *California Island*, eight pairs, seeds 251 to 258: medals better in more games than worse, and at most one company more lost.
2. One pair of each of the 35 other maps, seed 251: the same digest in each. Where one is another, the map and the offer that was taken are named, and the form waits.

### What came of it

86 games ([table](bot-trials/2026-12-28-rights-seeds-251-258.tsv)), rule 2 alone at fbc25d94.

1. *California Island*: medals in eight games of eight, five silver and three bronze, against none of eight. Better in 8, worse in 0; no company lost on either side. **It holds.**
2. The 35 other maps: 35 of 35 pairs end with the same digest. **It holds.**

**So version 6 is version 5 and one rule more:** it lays the line for which the map has told the player of a right it lacks, or of as much money as the line costs. What it is worth is one map. *State of Germany* and *Southern Pacific* are lost as before.

