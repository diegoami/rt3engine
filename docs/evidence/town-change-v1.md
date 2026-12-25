# How towns gain and lose buildings in the original (v1)

2026-12-24 · [#494](https://github.com/diegoami/rt3engine/issues/494), in two steps: what the original does, and since 2026-12-25 [what the engine has of it](#what-the-engine-has-of-it). 1.05 alone.

**Claim levels.** *Static*: read in the original program (`RT3.exe` `accb099b…`), by address, image base `0x00400000`. *Observed*: found in saves
that the original wrote as it ran. Every statement below is static unless it says otherwise.

## In short

- As each month begins, every town and every region looks at three classes of building in turn: **industry, municipal, houses**. For each it works out how many
  it **wants** and how many it **has**, both counted by the size of the building, takes some down and puts some up.
- **It is slow.** A month closes a hundred-and-eighth of what is lacking, and besides replaces 0.7 % of a town a year. *British Isles*, with 68 towns and regions
  and some 530 buildings, comes to 0.3 that go and at most 1.0 that come in a month.
- **What a town wants grows by itself:** the scenario has a rate for each decade, 1.5 % a year in most maps and up to 6 %, and as a year ends a town's own size
  changes by up to 7 % with what its industry earned and what trains brought and took.
- **Which industry goes** hangs on its last three years: one that loses money is the likelier to go. What a company owns never goes.
- **Eleven long runs of the original refuted nothing**, of the reading or of the engine: 101 buildings that came and 31 that went, in 112 month's beginnings. They would show a rate half or twice as large over all classes, and not a smaller fault.
- Six month's beginnings were held against it first. **Every building that came or went was allowed by the rules, and their number fits.** One declared rule was refuted, and the
  reading was wrong there: the three years before a game opens raise the want too.

## Declared before the saves were compared

What was known then: the reading of the program below, and from [#437](original-baseline-v1.md#unstable) the names and the number of the buildings that came and
went in the three runs: nine and one. Not looked at: in which towns, how many the rules would give, and whether each was allowed.

The runs are `RT3_BASELINE_RUNS` `a`, `b` and `c`: the start, 1 February and 1 March 1829, so six month's beginnings. `W` and `H` are worked
out from the save **before** the boundary.

| Rule | Says | Refuted by |
| --- | --- | --- |
| **came** | each building that came is a house, an industry or a municipal one; a municipal one is not in a region; an industry is in its town's own list, the scenario has it, its first year has come, and its town had fewer than the most of it; its look is one of the town's style; it stands in a cell of its own town | one that is not |
| **went** | each that went belonged to no company, was not put there in the editor, and was a house, an industry or a municipal one | one that did not |
| **record** | each that came has the year 1829 as its year, no owner, and is the first in its town's chain if none came there after it | one that is not |
| **gone** | the number that went in the six is inside the middle 99 % of a Poisson number with the mean the rules give | one outside |
| **new** | the number that came is not above the 99.5 % point of a Poisson number with the mean the rules give. A place is not always found, so fewer is no refutation | more |
| **size** | no town's size and not the scenario's density change over the two months | a change |
| **density** | in every save at hand that is years into its game, the density now is the map's at its start, times 1 + the growth of its decade once for each new year | one that is off by more than single precision leaves |

## What came of them

`town_change_against_saves` over the three runs:

| Rule | Tried | Found |
| --- | --- | --- |
| **came** | 9 buildings | none refuted: a church, a shop, a brewery, a dairy farm in a region, five houses |
| **went** | 1 | not refuted: a house built in 1826 |
| **record** | 9 | none refuted |
| **gone** | 1, where the rules give 2.02 | not refuted; as few or fewer in 40 % of cases |
| **new** | 9, where the rules give 6.08 at the most | not refuted; as many or more in 16 % |
| **size** | 6 boundaries, 68 towns and regions | no change |
| **density** | 7 different saves of 1.05, of *British Isles* and *Go West!*, all in their first year | **refuted in every one** |

**density** as declared says the map's 0.9 and 1; the saves hold 0.93833 and 1.04568. That is 0.9 × 1.014³ and 1.015³, the maps' own rates for three years: the game runs three years alone
before it opens (`0x00437b20`), and its years end there too. **That was seen after the refutation and is no rule that these saves tested.** None at hand is years into its game, so the growth *in* a game is static alone.

**What this is worth.** Ten buildings are few. The checks of **came** and **went** could have failed on each of them, and would have for a building of another town's list, a
style that is not the town's, or one a company owns. **gone** and **new** are weak: they would have passed for rates half or twice as large. How often each class comes is not tested at all.

## Declared before the long runs were read

2026-12-25. Track C runs the original for longer, left alone: seven years from `RT3_CONTROL_SAVE_105`, five at speed 3 and two at speed 1, with a save at each of 12 month's
beginnings, and if time allows a 13th, two years from `RT3_TRACK_SAVE`, and one long run. Known when this was written: that these runs were under way, how many and from which
save. Not known: anything of what they hold. Track C declared figures of its own (`fe52778` on its branch); they were not read either.

What comes and goes is found by comparing each save with the one before it. A building that comes and goes within a month is not seen.

**The reading, held against the original**

| Rule | Says | Refuted by |
| --- | --- | --- |
| **came**, **went**, **record** | as above, with the year of the save | one building |
| **clear** | in the runs with track, the middle of no building that came is within a terrain cell (92 units) of a point of the track | one that is |
| **gone, by class** | the number that went, over all runs of the quiet save together, for each of industry, municipal and houses, lies in the middle 99 % of a Poisson number whose mean is the sum of what the rules give for each month from the save before it | one class outside |
| **new, by class** | the same for the number that came, above alone: not over the 99.5 % point | one class over |
| **size** | no town's size changes but as a year begins. Then no town or region without an industry has shrunk, and none has changed by more than the limits: +7 % and −4.9 % for a town, +5 % and −3.5 % for a region | one that did |
| **density** | the scenario's density changes as a year begins and at no other time, and then to itself × (1 + the rate of the decade since the first year), within 1 part in 100,000 | one save |

**The engine, held against the original**

The engine's step starts from the buildings, the towns' sizes and the density of the quiet runs' own `start` save and runs as many months, with 400 seeds. For each of the three classes, and for
those that come and those that go, the original's number over all of its quiet runs is held against the engine's: 10,000 times as many seeds as there are runs are drawn and added up.
**The engine is refuted in a class and direction if the original's number is outside the middle 99 % of those sums.** Six comparisons at 99 % each: with an engine that is right, one or more fails by
chance in some 6 % of cases. A failure is not explained away by that. It is looked into, and if a rate is wrong the rate is changed, not this rule.

The runs at speed 1 are added to the others. If the two of them together lie outside what the engine gives for two runs, by the same rule, that is said on its own.

**A limit, said on 2026-12-25 before any figure of the long runs was seen.** The engine's games keep the economic state of the start save through all their months. The original's may move as February and
August end, and a step moves what a town wants by 5 %. The means of **gone** and **new** take the state from each save.

**What these can tell.** The rules give some 28 that go and at most 85 that come in seven runs of a year. Over all classes a rate that is half or double of the true one would be seen. For municipal buildings
that go, some 2 or 3, it would not.

## What came of the long runs

2026-12-25. Track C played them and ran `town_change_against_saves` at `0cece03`, unchanged, on all eleven. The whole output, with the SHA-256 of every save, is `town-change-long-runs-105-v1.txt`, and Track C's own count is
`town-change-observed-v1.md` ([#513](https://github.com/diegoami/rt3engine/pull/513)). Neither the rules nor the engine's step were touched between the declaration and the figures.

**The reading.** Seven quiet years, two months after a year's turn, and two runs of 13 months with a railway:

| Rule | Tried | Refuted |
| --- | ---: | ---: |
| **came**, **record**, **clear** | 101 buildings | 0 |
| **went** | 31 | 0 |
| **size** | 7,616: 68 towns and regions at 112 month's beginnings | 0 |
| **density** | 112 | 0 |

**The numbers of the seven quiet years,** by class. The rules' chance is that of as few or as many as the original had, whichever is the smaller:

| | The original | The rules | Chance | The engine, middle 99 % |
| --- | ---: | ---: | ---: | --- |
| Industry went | 6 | 5.98 | 0.55 | 6.3, 1 to 14 |
| Industry came | 18 | at most 25.52 | 0.08 | 26.8, 15 to 41 |
| Municipal went | 3 | 2.61 | 0.48 | 2.9, 0 to 9 |
| Municipal came | 13 | at most 16.47 | 0.24 | 16.3, 7 to 27 |
| Houses went | 17 | 20.10 | 0.29 | 20.2, 9 to 33 |
| Houses came | 44 | at most 42.27 | 0.42 | 43.4, 27 to 61 |

- **The engine is not refuted in any of the six,** nor in the two years at speed 1 alone. There one house went, where the engine has 5.8 and 1 to 13: at the very edge, and inside.
- **Industry is the one to watch.** Fewer came than the engine puts up, by a third, and that is inside the rule. The rules count what is to come, and a place is not always found for it. If the original finds none more often than the engine does, as
  by the ground that a building keeps, it would look like this. These runs do not tell it from chance.
- The runs with a railway had 7 industries, 2 municipal buildings and 12 houses come where the rules give at most 8.66, 4.68 and 12.91, and 0, 0 and 5 go where they give 1.86, 1.04 and 7.01. They were not held against the engine.

**The density as a year begins** went from 0.938332 to 0.951468, × 1.014, in all nine runs that saw it. So the growth in a game is observed now, once, for the first decade. `--density` on single saves still names the rule as it was
declared in step 1, without the three years before a game opens, and refutes it again, as it must: with them it gives 0.9 × 1.014⁴ = 0.951468, which is what the saves hold.

**The sizes of towns** change as the year begins and at no other time, within the limits read. By which rule each changes was not tried.

## Declared before the turns of the year were held against the rule

2026-12-25. By [the rule read in step 1](#the-year-static), which is not changed, each town's new size follows from its record. `town_turn_against_saves` works it out anew, and `turn` is the pair of saves about a year's beginning.

**What was known.** The growth of each town in the nine turns is in the output of the long runs, and was seen. Not seen: the sums it comes from, in any of them. The tool was made on the saves of a game's first months, which hold what the last of the three years
alone left: in seven saves of two maps, 467 towns and regions, every step held but one. That was *Brighton* in a save of February, whose port came in 1829, after the year had ended. No train ran in those years, so **the trains' half has not been tried at all.**

| Rule | Says | Refuted by |
| --- | --- | --- |
| **result**, **off**, **bound**, **growth** | the four numbers in the record of each town and region follow from the six sums of all of its sort, its size and the number of its industries before the turn, to 1 part in 100,000 of 1 | one that does not |
| **size** | the size after the turn is that before × (1 + the growth worked out), to 2 parts in 100,000 | one that is not |
| **took**, **earned** | the first two sums are those of last year in the books of its industries that make a cargo, to $2 or 1 part in 100,000 of what they took in. Towns that lost an industry in the run are left out: its books are gone | one town |
| **field** | a farm with a crop came where a field of some shape is on land and level to 150 | one farm. It is the only one in all runs |

If trains ran at all, the runs with a railway must have towns whose sums of trains are not nothing; the tool names them. If it names none there, the trains' half is still untried, and that is to be said.

### What came of the turns

2026-12-25. Track C ran `town_turn_against_saves` at `a0fd4ff`, unchanged, on the nine turns: seven quiet years and two with a railway.

| Rule | Tried | Refuted |
| --- | ---: | ---: |
| **result**, **off**, **bound**, **growth**, **size**: 68 towns and regions in 9 turns | 612 each | 0 |
| **took**, **earned** | 606 each | 0 |
| **field** | 1 | 0 |

**Every town's new size is the one worked out from its sums.** The trains' half was tried on one town only: *Bath*, in the two runs with a railway, which have one train. It held there too. The rule is good enough to build. How the four sums of trains are counted was not tried: the tool takes them as the record has them.

## Declared before the ground was held against the long runs

2026-12-25. For the eleven long runs, with `building_ground_against_saves`. **Known:** the numbers by class and kind, and the towns, of all that came in them. So nothing here can confirm why few industries came. **Not looked at:** the place and the heading of any of them. The six months of the three first
runs were tried as the tool was made: 9 buildings, none refuted; their tries were not looked at.

| Rule | Says | Refuted by |
| --- | --- | --- |
| **apart** | what came lies on no other building | more than 3 of the 101. The two openings give 0.5 %, and buildings moved aside 10 % |
| **streets** | nor on a street of any town | more than 3 |
| **level** | in a town, the corners under it differ by at most 100 | more than 3. In *British Isles* this sees little: moved aside, 1.6 % would fail |
| **tries of houses** | the mean of their tries in towns is 6.11, within the middle 99 % for so many (2.576 × 2.71 / √n) | one outside |
| **tries of municipal ones** | the same with 7.20 and 3.10 | one outside |

The two means are those of the engine's copy with bodies, streets and level. Without streets they would be 2.77 and 2.93, so the streets stand or fall by them. The long runs overlap in their starts, and `slow1` and `slow2` are among the seven: each run is given once.

## The month (static)

### When

`0x0040a590` works off a month. After the date has moved, the month's charges and the events of its beginning, it calls `0x00421c20` with a twelfth of a year (`0x0040a7f8`). That
goes through the towns and regions in the order of their list and calls `0x004235c0` for each. It does nothing

- while the game runs alone before it opens (scenario `+0x46c38`): the buildings of the opening are drawn once, three years before it, and stay;
- in the editor (`[0x006cec74] + 0x68`);
- where the scenario has *Use Slow Date* (`+0x4aeb`, `RT3.lng` 2562). Two of 41 shipped maps have it: *Greenland Growing* and *War Effort*;
- for a region without a cell of land.

### How much a town wants

`0x004234e0`. `size` is the town's (`+0x25e`), `d` the scenario's density **now** (`+0xbde`, not the map's `+0xbe2`), `E` the factor of the economic state, all as
in [freight-model-v1.md](freight-model-v1.md#where-the-buildings-come-from), which has the tables. The opening and the month use the one function.

It has what `0x00422900` counts: the sizes of the buildings of its class in its chain, **but none that a company built** (`+0x29e`). One that a company bought counts.

### How many go, and how many come

`W` wanted, `H` had, `m` = 1/12:

| | |
| --- | --- |
| goes, on average | `H × (m / 9 × over + m × 0.007)`, with `over` = `1 − W / H` where it has too many, else 0 |
| comes, on average | `m / 9 × (W − H)` where it lacks, × 0.65; and `W × m × 0.007` |
| within 2.1 of what it wants | `over` × 0.2. The 0.65 holds here alone; above 2.5 it would be 0.5 and above 4 0.2, which no month reaches so near |

The whole part is certain and the rest is a chance: a draw of 0 to 30,000 for those that go, of 0 to 10,000 for those that come. First go those that go, and `H` is less by their sizes. Then come the others, and
each takes its own size off the number that is to come, and at least 1, also where no place was found for it.

At the opening the same function is called with a whole year and a flag, and then takes and gives all at once (`m / 9` is 1, no share for renewal).

**A town without an industry that can be built now** passes over that class: none comes and none goes.

### Which one goes

`0x00422be0` gives each building of the class a number, and the highest goes. **Left out are those a company owns (`+0x276`) and those that were put there in the editor (`+0x390`).**

| | Its number |
| --- | --- |
| a house, a municipal building | 1 to 1,000, drawn |
| an industry in its first two years | 1 to 20, drawn |
| an industry since | `(1.01 − margin) × ` 300 to 1,000, drawn; under 1 it is 1 to 5, drawn. `margin` is what it earned over what it took in, the last three years weighed 4, 3, 2 (the last first), and at least −3 |
| an industry none of whose recipes makes a cargo | with a chance of one in the number of the town's industries and one more, nearly the highest number there is; else 1 to 4, drawn |

The number of a recipe-less one is drawn after the other, whose draw is thrown away.

### Which one comes

- **An industry** is drawn from the town's own list, each as likely, and then kept with its own chance if more than one can be built (`0x0041fac0`).
- **A municipal one** by its weight for the town's size (`0x00412ca0`). **A house** is a house.
- It is drawn again, up to 250 times, if its first year has not come, the scenario does not have it, the town has the most of it, or, in the first 50 draws of an industry and 4 of a municipal one, the town has one of it at all.
  A region asks neither of the last two.
- The first of its type in the game is told in the news (`0x00423c43`), but for ports and warehouses.

### Where

`0x00422ee0`: ten draws of a look (fifteen at the opening) of the town's style and near the size that fits the town; for each, 35 draws of a place (350 for a port, 700 at the opening), nearer to the middle at first. The place must
be the town's own cell (`0x0044a800`), and `0x004197e0` must allow it: inside the map, not over another building's own ground, dry, and **no track in the cells it covers or one cell around them** (`0x00494240`). In the month a **tunnel** under it is
no hindrance; for a company it is. One more table by cells (`0x0062b300`) also refuses: it holds [the fields of farms](#the-fields-of-farms).

### The fields of farms

Read on 2026-12-25. `0x0062b300` has a word for each terrain cell: the farm whose field lies there, or nothing. The program's own words for it are `RT3.lng` 185 to 187. A type with a crop has fields, which are eight of the eleven farms; dairy, sheep
and cattle have none (`+0x123` of the type).

- **Another building** may stand on no cell of a field (`0x00416778`, 187).
- **A farm with a crop** needs a field, of 8 × 8 cells from three before its own (`0x00415570`, `0x004153f0`). There are twelve shapes (`0x005edd30`, 18 to 47 of the 64 cells). One is drawn, and if it does not fit, all are tried in turn. A shape
  fits where each of its cells is on the map, has no building and no other field, and is no water (`0x00448af0`, `0x004499c0`), and where the heights of all 64 cells differ by at most 150; by 750 when it is not the towns' month that builds.
- The engine has no fields: a farm stands like any other building there.

**It does not explain why fewer industries came** in the long runs than in the engine. Looked at after the figures were known, so this tests nothing: in open country the original had 8 new industries, and 400 games of the engine give 8.4 for as many years. In towns it had 10
where the engine gives 18.4: one bakery for 4.4, and no textile mill, paper mill or meat packing plant, for 2.4, 1.4 and 1.2. Those are large works. The engine lets two buildings stand half a cell apart, whatever they are, and the original keeps each off the other's own ground and wants
level ground under it. That looked like the reason. **It is not:** see [below](#the-ground-of-a-building).

### The ground of a building

Read on 2026-12-25 in `0x004197e0`, `0x00415020` and `0x0041fb00`, on top of [bty-loader-v1.md](bty-loader-v1.md). Ground is kept in quarters of a terrain cell. A building takes the quarters that its type's body (the 1s of its `.bty` grid) covers, turned as it stands:

- **The turn** goes by the try: a quarter from none to three to begin with, and one more for each try. From the 26th try on it is any angle. The saved heading is not wrapped, so **it says how many tries a building took** in the look that found its place.
- **No quarter** may be another building's, off the map or water; a port stands by its own rule.
- **In the month, none may be a street.** A town has a cross of four arms from its marker, 10½ cells long and three or four quarters wide, with a wider square at each end and two strips beside the middle. At the opening a town's buildings may stand on it.
- **In a town, in the month,** the corners of all cells of its rectangle may differ by at most 100 in height, and those that another building has levelled by at most 4 from their mean. In a region the first does not hold and the second is 40. Whether the first holds at the opening was not settled:
  the word that switches it off (`+0x4fd` of `[0x006cec74]`) is written as a map is loaded.

**It does not make fewer buildings.** A copy of the engine was given all of this but the levelled corners and the fields of farms, and run as in [the comparison](#what-came-of-the-long-runs), 400 games from the same start. For seven years:

| | Original | Engine as it is | With bodies apart | And streets | And level |
| --- | ---: | ---: | ---: | ---: | ---: |
| Industry in towns | 10 | 18.4 | 17.7 | 17.3 | 17.4 |
| Industry in regions | 8 | 8.4 | 7.8 | 8.5 | 8.7 |
| Municipal | 13 | 16.3 | 16.7 | 17.1 | 17.0 |
| Houses | 44 | 43.4 | 43.4 | 44.1 | 43.9 |

Ten looks of 35 tries nearly always find a place. Ground decides where a building stands, and hardly whether it comes. **So why the original had 10 in towns is open, and it may be nothing:** as few or fewer come in 2.5 % of cases if 18.4 are right. But that number was picked out after it was seen, among several, so the 2.5 % says less than it seems.
Over all industry the declared rule was not refuted.

**Held against two openings of the original** (`building_ground_against_saves --opening`), which were in hand as the tool was made: of 940 buildings in *British Isles* and *Go West!*, 5 lie on another by this reading. Moved two cells aside, 364 of 3,760 do. So the bodies and the turn are read right, but for something at the edges.

### What a building is as it comes, and what goes with it

- **It comes** with empty books, the year, no owner, and the capacities of its type (`0x0040f6d0`). It is first in its town's chain (observed, 9 of 9) and joins the stations that reach it (`0x0040db30`). Nothing is put in the cell.
- **It goes** out of its town's chain and the stations' lists (`0x00413550`, `0x0040e080`). **It holds no goods:** what it made lies in the cell, which nothing here touches, and it stays there.
- **Nothing is special about a town's last house.** The town then lacks all it wants, and houses come at the ordinary rate.

## The year (static)

As a year ends, `0x0040a160` calls `0x00422320` and then raises the density.

**The density** (`0x0040a350`): × `1 + rate`, with the rate of the decade since the game's first year, the fifth for all later ones (`+0xbe6`, five of them). In the 41 shipped maps of version 9701:

| Rates, % a year | Maps |
| --- | --- |
| 1.5, 1.5, 1.5, 1.5, 0.5 | 29 |
| 1.4, 1.4, 1.4, 1.4, 0.4 | *British Isles* |
| 3, 2.5, 2, 2, 0.5 | *Germantown*, *Mississippi Valley* |
| 5, 2.6, 1.8, 1.1, 0.9 | *Tex-Mex*, *Texas Tea* |
| 6, 3, 2.5, 1.5, 0 | *Louisiana* |
| others | *Dutchlantis*, *Eastern Canada*, *Italy*, *New Beginnings*, *Pacific NW*, *Southern Pacific* |

**A town's size** (`0x00422320`), but in the three years alone and where the scenario has *Completely Disable Money-Related Things* (`+0x4aef`, 2563). Towns are held against towns and regions against regions:

1. `A` and `P` are what its industries took in and earned in the year (only those with a recipe that makes a cargo), `T` = `3.5 × (6,000 × loads + 0.5 × dollars)` of what trains took from it and brought to it.
2. `r` = `(k × T + P) / (T + A)`, at least −1, with `k` the same margin of all of them together, `P / A + 0.5`, at least 0.7.
3. Its growth is `2.5 × (r − r of all)`, held between −0.7 and 1, × 7 % for a town and 5 % for a region.
4. A town over 100 grows by 0.3 of that and 0.7 of it over its size in hundreds; one under 100 shrinks by 0.3 and 0.7 × its size in hundreds.
5. Without an industry it does not shrink; with one alone it is × 0.7 if it grows and × 0.5 if it shrinks.

The program keeps the year's sums in the town's record, and each step of this too, and so does a save: the six sums of the year that ended (`+0x2ca` to `+0x2de`), the result, how far it is from that of all, that in bounds, and the growth (`+0x2e2` to `+0x2ee`).

So a town grows for doing better than the others, not for doing well: where all do equally well none changes its size.

## What the engine has of it

**The month's step, the growth of the density and, from version 2 on, the sizes**, in every new game whose map has freight, a sandbox too; *Go West!* has none. It is a boot input, `boot.towns`: new games have 2, and those begun with 1 keep the sizes of their opening and their digests
(`crates/engine/src/freight/change.rs`, `crates/engine/src/session/towns.rs`). A game without the field keeps the buildings of its opening, and its digests.

**A building that goes is marked, and its place in the list stays,** because orders name an industry by its number. Nothing counts it any more, and each of these has a test that fails if it does:

| What passes it over | Test in `crates/engine/tests/towns.rs` |
| --- | --- |
| its work, and what it asks for | `a_mine_that_went_makes_nothing_and_asks_for_nothing` |
| ports, and what a cell makes and takes | `a_port_that_went_lands_nothing` |
| passengers, mail and troops, from it and to it; the post office of a station | `nobody_sets_out_from_a_house_that_went_nor_to_one`, `a_post_office_that_went_keeps_no_mail` |
| the loads about a place, by which rivals choose towns | `what_went_is_no_load_for_a_station_and_no_reason_to_choose_a_town` |
| the list of industries, buying one, the ground of a new one | `an_industry_that_went_is_not_for_sale_nor_in_the_way_and_an_owned_one_stays` |
| the ground of what an event puts up | `an_event_builds_where_a_building_went` |
| the factories that upgraded themselves | `an_upgraded_factory_that_went_is_no_upgrade` |
| the town's own counts, and the ground of its newcomers | `a_town_goes_a_ninth_of_the_way_to_what_it_wants_in_a_year`, `nothing_new_stands_on_a_line_or_within_a_cell_of_it` |

That they fail was tried: each line that passes a gone building over was taken out in turn, and the test named beside it failed. Objectives and events count industries a company *owns*, and those do not go.

**Chosen here, or other than in the original:**

- **What a load was paid** counts for a town in full; the original takes off what the owners of others' track get.
- **On a campaign map** too the sizes start by the span of a single scenario ([#529](https://github.com/diegoami/rt3engine/issues/529)).
- The draws are the engine's own, from the game's seed and apart from the opening's.
- A newcomer stands at least half a terrain cell from any other building, as at the opening, in place of the original's grounds, and farms have no fields. As at the opening and as after an event, no new track is refused for it; only what a company built is in the way.
- It stands clear of track, stations and service buildings of every company by its own ground and one cell (92 units). Tunnels are no hindrance.
- The original starts its random numbers anew before the eighth look of a building. That is not copied.
- The first of a type is not told in the news.
- Who is on the way to a building that went goes on to its cell.
- The order is that of the original: the month's charges, the events of its beginning, then the towns.

**In the window** an industry that goes leaves the picture, the list and the radar of what is for sale, and the note at the pointer in the same tick, and its sheet closes. Where a station of the player's reaches it, the news has a line, in the corner and stopping nothing:
"The pit near Westville has closed." The wording and the line are ours; no such news was found in the original. It is told and not counted: no digest has it. The houses of the window's towns are its own and do not follow the game's.

**What a game is like with it,** without a player, seed 7: buildings that stand, industries and others, and the density.

| Map | At the start | After 5 years | 10 | 15 |
| --- | --- | --- | --- | --- |
| *Germantown* | 418 + 626, 1.093 | 476 + 695, 1.267 | 531 + 796, 1.461 | 602 + 903, 1.653 |
| *Ireland* | 155 + 519, 1.046 | 165 + 550, 1.126 | 182 + 586, 1.214 | 200 + 643, 1.307 |
| *Britain* | 130 + 404, 1.046 | 149 + 438, 1.126 | 161 + 467, 1.214 | 174 + 503, 1.307 |
| *East Coast, USA* | 70 + 326, 1.046 | 72 + 355, 1.126 | 77 + 380, 1.214 | 81 + 413, 1.307 |

**Other companies grow faster.** They choose towns by the loads about them, and more stands there. The trains of each after twelve years in which the player does nothing:

| Map | Seed | Before | Now |
| --- | --- | --- | --- |
| *Germantown* | 7 | 11, 15, 6, 17 | 13, 55, 14, 34 |
| | 8 | 11, 9, 10, 44 | 37, 27, 51, 75 |
| | 9 | 3, 14, 14, 46 | 4, 48, 75, 45 |
| | 10 | 23, 9, 12, 40 | 44, 15, 27, 49 |
| *Britain* | 7 to 10 | 24, 26; 21, 32; 17, 23; 26, 31 | 26, 27; 35, 33; 33, 34; 36, 40 |
| *East Coast, USA* | 7 to 10 | 21, 22, 20 and 31 in all | 31, 32, 19 and 34 in all |

**Speed.** Fourteen idle years of *Germantown* in a sandbox take as long as before (5.0 s and 5.0 s, three tries each). With the other companies they take a third longer, for their longer railways. Of the long games
that the scripted player makes of *Germantown*, those begun now open in 12 to 13.5 s for 926 to 1,025 orders, those begun before in 13 to 15 s for 1,119 to 1,216: 12 to 13 ms an order in both. Those kept from before
have their digests and take what they took.

## How trains are counted for a town

Read on 2026-12-25 in `0x004abf00`, the one place in a game that adds to the four sums; its only caller is `0x0041cbc0`, as a train unloads.

| Sum | What |
| --- | --- |
| `+0x2ba`, `+0x2c2` | loads and dollars, for the town of the station where the load arrives (`+0xa0` of the train) |
| `+0x2be`, `+0x2c6` | the same loads and dollars, for the town of the station the train stopped at before (`+0x9c`) |

- **All four at one moment, as the load is paid.** What is taken on and never delivered counts for no town.
- **Both towns get the whole.** A load that is carried on from a stop on the way counts from that stop, as for the territories ([company-finance-v1.md](company-finance-v1.md#territory-accounts)).
- **Every cargo, passengers and mail too,** and every company's trains.
- **The dollars** are what is left for the train's company once the owners of others' track have their share, never under nothing.
- **The town** is the one the station's building belongs to (`+0x26e`), a town or a region; the first of all where it has none.

**Declared before any save was asked:** the scenario adds the same loads and dollars up for the year (`+0xbce`, `+0xbd6`). So in a save, over all towns and regions, each sum of loads must be the scenario's loads and each sum of dollars its dollars, to one in a thousand for single precision. The side *taken from* may fall short by what
was paid to a train without a stop before. **A sum over the scenario's, or an arrival side that falls short, refutes the reading.** `town_turn_against_saves` asks it of every month as *counted to* and *counted from*.

**What came of it,** 2026-12-25, by Track C with the tool unchanged at `cf45753`: tried 22 times each, refuted never. The three sums of loads are one number in every save, digit for digit, and so are those of dollars. Twenty of the saves have deliveries to *Bath* from *Bath* alone, up to three a run. In the other two, of
[cargo-trip-v1.md](cargo-trip-v1.md), a load of clothing went from *Bath* to *Gloucester*. Which town got which is not in the tool's output, only that the whole was counted at both ends. Loads carried on from a stop on the way, and pay shared with the owners of others' track, were not tried.

## The sizes in the engine

`boot.towns: 2` (`crates/engine/src/freight/grow.rs`), built 2026-12-25.

- **State:** the size of each town and region, and the loads and dollars that trains moved for it in the running year. Industries need none: one that goes keeps its books, so the year's sums are read from the books as the year ends.
- **As a year ends**, before the density grows: the rule for towns, then for regions, and the trains' sums go back to nothing. No size changes in a sandbox, nor where the scenario disables money (`+0x4aef`: *Greenland Growing* and *War Effort*).
- **What reads a size:** what a town wants and builds in its month. Rivals follow by the loads.
- **Held against the original:** the engine's own rule gives the growth of all 68 towns and regions of a new game of *British Isles* (rule *engine* of `town_turn_against_saves`, and seven of them in a test).
- **Left out:** the ground of buildings and the fields of farms.

**What it does,** seed 7, no player, size to that of the opening:

| Map | Years | Mean | Least | Most |
| --- | ---: | ---: | ---: | ---: |
| *Germantown* | 10 | 0.98 | 0.73 | 1.36 |
| | 20 | 0.97 | 0.56 | 1.54 |
| *East of Mississippi* | 10 | 0.92 | 0.62 | 1.43 |
| *Germany* | 10 | 0.96 | 0.64 | 1.59 |

**Time:** the rule takes 0.2 to 1.2 ms at a year's end on these maps and *Mississippi Valley*, with up to 146 towns and regions and 2,547 buildings.

**The scripted player** (seeds 7 to 12, [scenario-plays-v1.md](scenario-plays-v1.md)) wins *Britain*, *East Coast, USA* and *Eastern Canada* in gold as before, each within two years of its old date. ***Central Pacific* it won in gold with all six seeds, and now two in gold, two in silver and two not at all.** With `towns: 1` this same program gives the old results, so the
sizes are the cause. In the lost game of seed 7 the company earned about as much and had $26M left; the line between Sacramento and Salt Lake City was never laid. That looks like the script's choice of lines and not like a map that cannot be won; it was not shown.

## Not known

- Other maps, other years and later decades: all runs are of *British Isles* in 1829.
- How often no place is found, and on whose ground.
- Two settings of the program beside the scenario (`[0x006cec74] + 0x168`, which makes a month close all of what is lacking, and `+0x90`, which stops the step). Neither was named.
- A game over a network takes the step otherwise (`0x00434050`); that was left out.

## Repeat

```sh
. .cache/env.sh
cargo run --release -p engine --example building_ground_against_saves -- "$RT3_HOME" <run>...      # what came, on its ground
cargo run --release -p engine --example town_turn_against_saves -- "$RT3_HOME" <run>...            # runs over a year's beginning
cargo run --release -p engine --example town_turn_against_saves -- "$RT3_HOME" --opening "$RT3_CONTROL_SAVE_105"
cargo run --release -p engine --example town_change_against_saves -- "$RT3_HOME" --engine "$RT3_BASELINE_RUNS"/{a,b,c}/vanilla-105/saves \
    --density "$RT3_CONTROL_SAVE_105" ".cache/saves/Central west Pacific 1.gmc"      # reads saves alone; the density is refuted
sh tools/ghidra/headless.sh Decomp.java 0x004235c0 0x00422be0 0x00422ee0 0x00422320 0x0040a160
```

The saves are private. The decompiler leaves out what is passed in registers, the ends of the draws among it; those were read in the instructions.
