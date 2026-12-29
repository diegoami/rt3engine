# Whether our bot does there what it does here (v1)

2026-12-28, [#737](https://github.com/diegoami/rt3engine/issues/737). **Written before any game of it was played.** The owner, on what the mirror is for: *"the main purpose of that is to double check that the AI that we run on RT3engine works similarly in openrt3_lab, so that we do not make wrong claims."*

So this is a test of our claims. *There* is the other game: the original 1.05 first, since the way across is tried on it, and OpenRT3_Lab after it. *Here* is this engine, from the `main` that has `opening` 2 on: since then a fresh game here begins building for building as one of the original, and every medal rate measured before is of another opening. The way across is [the mirror](../mirror-protocol.md).

**What it cannot do:** the Lab is not the original either. Where ours and the Lab's differ, one of the two may be right, or none. A claim about *Railroad Tycoon 3* is checked in the original; a claim about how the bot does in the Lab, in the Lab. The table at the end keeps the two apart.

## Level 1: the same orders in both

**The question:** if the same things are built, does the same come of it?

*Laid out anew on the same day, before any game of it:* the first plan had ten seeds from one save on each side. [The first ten years](mirror-ten-years-v1.md) showed that seeds change little in the first months from one save, so ten of them are nearly one draw, while one house more or less in the start itself decided everything. **A draw is another start.**

- **Ten starts of a map,** made in the other game with its chance begun at the numbers 1 to 10: a save each from the first minute with a company, taken over here.
- **A list of orders for each start,** given once and never changed: what the bot (version 8) does in its first three years from that save, played here with seed 0. It crosses by the protocol. In both games it is carried out at its dates, by its places, **with no help on either side:** what is refused is refused, no other spot is looked for, no line is tried beforehand. A start whose list has no line is played like the others and counted by itself.
- **Five years,** the last two with no orders at all.
- **Three maps:** *South East USA*, *Germantown* (with other companies) and *Ireland*.

**How far one game is from itself.** Track E had the original play the same orders twice from the same start with the same chance: equal for ten months, $21 apart in the eleventh, and some $40,000 to $140,000 apart in years three to five, either way. So two books that differ by that much on a company of this size say nothing, and one start decides nothing.

**What is read** from one save at the end, and from the same books here (`mirror table`), year by year: the company's cash, revenue of passengers, mail and troops, revenue of freight, loads, the profit of industry, costs (track, stations, trains, fuel, overhead) and book value.

**Judged by four of them,** over the five years, each as the ratio of theirs to ours for the same start: **revenue of travellers and freight together, loads, the profit of industry, and book value.** The others are shown and explain; they judge nothing.

| Of the ten ratios | |
| --- | --- |
| the median is 0.8 to 1.25 | **alike** |
| it is not, and nine or ten lie on the same side of 1 | **differs** |
| it is not, and fewer do | cannot be told |

- Nine or ten of ten on one side come by luck in 2 of 100 tries.
- Twelve verdicts come of it, four on each of three maps. *The engine does the same as the other game with the same orders* is said if at least nine are *alike* and none *differs*. If one figure differs on two maps in the same direction, that is a fault to be found, whatever the others say.
- A figure that is 0 on one side alone is counted as the far end of that side; where both have 0 the start says nothing of it. With fewer than eight starts left a figure is not judged.

## Level 2: the bot plays both

**The question:** does it win there what it wins here?

- **Here:** the bot from the other game's save to the end. **There:** the bot thinks here and acts there, a month at a time, from the same save.
- **Read:** the medal and its date, the fortune, whether the company was lost, trains at each year's end, what was refused and why.

**How many games it takes,** if a claim is a part of games won and is to be told from another with 95 % and found four times in five:

| A difference of | from 60 % won | Games on each side |
| --- | --- | ---: |
| 40 points | 20 % | 22 |
| 30 points | 30 % | 42 |
| 20 points | 40 % | 97 |
| 15 points | 45 % | 173 |

One game there is some 240 to 360 turns, each with a save, a taking over, orders by remote control and a month that runs. [The first ten years](mirror-ten-years-v1.md) took some six seconds a turn, so a game is half an hour or an hour, and ninety are some days of one machine. That can be done later, if few games leave a question. Level 2 is laid out for what few games can say:

- **Stage A, ten games there:** five maps, two games each, each beside ten games here from the same saves. The maps are those the bot wins most surely here, by the last measurement: *Ireland*, *South East USA*, *Louisiana*, *Third Republic* and *Argentina Opens Up*; 19 of their 20 games had a medal, and 17 were gold.
- **A claim that the bot wins a map surely is refuted** if it has no medal there in both games of the map. Two of ten games without a medal, on different maps, refute nothing.
- **Alike** is said of stage A if at least eight of the ten have a medal, and the median year of the medal on at least four of the five maps lies within the years our ten games have. **Not alike** if five or fewer have one. Between them it cannot be told, and stage B follows: twenty more, on the same maps.
- **What ten games can say at the best:** if all ten won, the bot wins there in at least three of four games on these maps (95 %). They cannot say that it wins as *often* as here, nor anything of the maps it wins half of the time, nor that one version of the bot is better there than another. **The rounds between versions rest on 150 pairs each, and that cannot be repeated there.**

### Our side of it, played

2026-12-28, version 8 on `main` 9e8d0caa, whose fresh games begin as the original's do; seeds 341 to 350, ten games a map, played by Track D and looked at when all fifty were whole. On Drive under `experiments/trials/2026-12-28-level2-ours/`. **47 of 50 have a medal, 44 gold; no company was lost.** In this engine alone.

| Map | Gold / silver / bronze / none | The medal's year: first, middle, last | Median fortune |
| --- | ---: | --- | ---: |
| *Argentina Opens Up* | 10 / 0 / 0 / 0 | 1900, 1902, 1907 | $24.5M |
| *Ireland* | 10 / 0 / 0 / 0 | 1890 in all | $5.2M |
| *Louisiana* | 10 / 0 / 0 / 0 | 1894, 1896, 1898 | $9.4M |
| *Third Republic* | 10 / 0 / 0 / 0 | 1884, 1887, 1891 | $4.0M |
| *South East USA* | 4 / 2 / 1 / 3 | 1846, 1849, 1850 | $1.8M |

*South East USA* is no sure map: three of ten have none, and in six the first train came only after seven years or more. It stays among the five, for it was named before; a game without a medal there says less than on the other four.

## 1.05 and 1.06

The first plan held the Lab beside our games by the rules of the community patch 1.06, and asked for a round of ours under them. **That is taken out, before any game of it.** By Track E, who can look into the fork: the program OpenRT3 was rebuilt from is the one we call 1.05, by its build date, and most of the fork's own tests agree with it; the 1.06 that players use was patched later, in 936 places. So all sides play by 1.05. `mirror next` can take saves of 1.06, should it be wanted.

The fork built here still fails some of its own tests, so **the original 1.05 stands in for it, and is the better witness anyway.**

## What the bot reckoned, and what came

The bot tries lines and trains in its head by **our** rules. That is the bot and no cheat: but where the other game answers otherwise, that is the most valuable thing this gives. Kept for every order that was done there, a line each:

- **the cost** it had here, and what it was there;
- **the yearly gain** the bot reckoned with as it chose it (it says so of every line, train and industry), and what came in the first full year there, by the account of the train or the industry in the save;
- **what our own copy came to** with the same order in that year.

The third keeps two things apart: a bot that hopes too much, which it does here as well ([bot-trains-v1.md](bot-trains-v1.md): it reckoned with $199K a train where $129K came), and an engine that pays otherwise. Of each kind of order the median of the ratios is told, with how many there were; under ten no conclusion is drawn.

## The first whole game there

2026-12-28, before level 2 and no part of it: *South East USA* from the save of [the first ten years](mirror-ten-years-v1.md), version 8 with the memory of 21e55edc, to the end in January 1850, 181 turns. **Lost: no medal,** with $4.9M in the till. 71 of 71 orders that a save can show stand there. Bronze asks for Memphis joined to Birmingham and 150 loads of cotton; the bot turned to it in 1844, and no line came to Birmingham. From February 1843 its memory had the ban that this protocol's fault had put there, so its last years say little. *Whether the bot turns to the goal as late here,* from the same save, is looked at next.

## What has to be there first

| | Where it stands |
| --- | --- |
| The way across, one turn in the original | begun |
| A list of orders, and carrying it out **here** by its places, with any seed | there: `mirror list` and `mirror play`. A year of *South East USA* built again from its list has the same stations, trains and industries, and a book value within 5 % |
| Revenue, loads and costs by year, from a save and from a game of ours | there: `mirror table`, eleven years from one save, and the same table after `mirror play` |
| What makes two runs there differ | in the original the chance goes on from where the program stands, not from the save; its start can be set by a number from outside, so ten draws are ten numbers. To be tried over years |
| Saves of 1.06 in `mirror next` | there: `--profile community-106` or `community-106-full` |
| What the bot remembers from one turn to the next | there. **Level 2 waits for its trial:** the bot played here through the mirror, month by month, has to win what it wins without ([bot-mirrored-v1.md](bot-mirrored-v1.md)) |

## Our claims, and where they were checked

*Only here* means: measured in this engine alone. It is no fault, and it is what a reader has to be told.

| Claim | Where it is made | In the original | In the Lab | |
| --- | --- | --- | --- | --- |
| Single rules: prices, loading and pay of a trip, fuel, breakdowns, rights, bonds, what a house blocks | their own pages, the [scoreboard](fidelity-scoreboard-v1.md) | **partly:** each page says what was *seen* there and what was only *read* in the program | no | Seven rows were compared on the same input |
| The bot wins a medal in 84 of 136 games (version 6, seeds 301 to 304) | [bot-bonus-v1.md](bot-bonus-v1.md) | no | no | **only here** |
| Medals by map, the campaigns | [the campaign's page](../experiments-campaign-accounts.md) and those before it | no | no | **only here**, and older ones by rules that have changed since |
| One version of the bot is better than, or as good as, another | [bot-trials](bot-trials/README.md) | no | no | **only here**, and it will stay so: it takes too many games |
| A first factory brings more than a first line, and a small station too little | [first-line-v1.md](first-line-v1.md) | the rule of the half load was read there; the sums were not played | no | **only here.** Level 1 tests it |
| An electric line is worth it in *Italy* from the fifties on | [bot-wire-v1.md](bot-wire-v1.md) | no | no | **only here** |
| The ten games worth watching, and the films | [games-worth-watching.md](../games-worth-watching.md) | no: they are games of this engine and say so | no | **only here** |
| Walkthroughs with orders and dates | [walkthroughs](../walkthroughs) | no, unless one says so itself | no | **only here** |
| The guide for the Lab | in the Lab's own repository | | | not looked at from here: whoever keeps it adds its rows |

The second row: 27 gold, 30 silver, 27 bronze and 52 without a medal, counted from [its table](bot-trials/2026-12-28-new-rules-seeds-301-304.tsv).

**Versions are kept apart:** what is found with version 8 is said of version 8.

**Until level 2 is through, every page that says the bot *wins* a map means: in rt3engine.** [The newest campaign](../experiments-campaign-accounts.md) and [the games worth watching](../games-worth-watching.md) say so in their first lines.
