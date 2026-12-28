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

## What version 6 does

1. **It looks at every town,** as somebody does who sees the houses and the prices there without a right to build. The price of a right counts with the first line to its territory, and it is bought only with a line that is laid: all is tried on a copy of the game first, on which no day passes.
2. **It does what is offered for a line** (`offers.rs`): where the map has told the player that joining two towns brings a right it lacks, or at least as much money as the line costs, that line is laid first. An offer counts from the day on which both towns stood in a text that was shown. On two of the maps there is such an offer: *California Island* from the first day, and *Rhodes Unfinished* later.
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
