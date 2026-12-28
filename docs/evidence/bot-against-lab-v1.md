# Whether our bot does there what it does here (v1)

2026-12-28, [#737](https://github.com/diegoami/rt3engine/issues/737). **Written before any game of it was played.** The owner, on what the mirror is for: *"the main purpose of that is to double check that the AI that we run on RT3engine works similarly in openrt3_lab, so that we do not make wrong claims."*

So this is a test of our claims. *There* is the other game: the original 1.05 first, since the way across is tried on it, and OpenRT3_Lab after it. *Here* is this engine, from the `main` that has `opening` 2 on: since then a fresh game here begins building for building as one of the original, and every medal rate measured before is of another opening. The way across is [the mirror](../mirror-protocol.md).

**What it cannot do:** the Lab is not the original either. Where ours and the Lab's differ, one of the two may be right, or none. A claim about *Railroad Tycoon 3* is checked in the original; a claim about how the bot does in the Lab, in the Lab. The table at the end keeps the two apart.

## Level 1: the same orders in both

**The question:** if the same things are built, does the same come of it?

- **One start for both:** a save of the other game from its first minute with a company, taken over here.
- **One list of orders,** given once and never changed: what the bot does in its first three years from that save, played here with one seed that is named before. It crosses by the protocol. In each game the same list is carried out at its dates, by its places. What a game refuses is refused, and is told.
- **Five years,** the last two with no orders at all.
- **Three maps:** *Crossing the Alps* (industry first), *South East USA* (lines and trains from the first day) and *Germantown* (both, with other companies). If the bot orders no line in three years on the first, *Ireland* takes its place; that is seen from the orders alone, before anything is played there.
- **Ten draws on each side,** so that luck has a width of its own. *Seen since, before any game of level 1:* seeds of ours change little in the first months from one save, and so do other chances there; whether ten of them are ten draws is looked at by how far they spread, and told with the result. Here a draw is a seed. There it is whatever makes two runs from one save differ; **if nothing does, there is one draw there, and the test is another:** whether that one lies within our ten.

**What is read at each year's end,** from the save there and the same figures here: the company's cash, revenue of passengers, mail and troops, revenue of freight, loads, the profit of industry, costs (track, stations, trains, fuel, overhead), book value, the player's fortune, the price of a share, and the same of the other companies together.

**Judged by four of them,** at the end of the fifth year, with the median of the ten draws: **revenue of the five years, loads of the five years, the profit of industry of the five years, and book value.** The others are shown and explain; they judge nothing.

| | Our median lies within the smallest and the largest of theirs | It does not |
| --- | --- | --- |
| **It is 0.8 to 1.25 times theirs** | alike | cannot be told |
| **It is not** | cannot be told | **differs** |

- With ten and ten draws of the *same* game the median falls outside the other's range in 3 of 100 tries by luck. With five and five it is 17 of 100, with three and three 40. **So fewer than ten draws refute nothing.**
- Twelve verdicts come of it, four on each of three maps. *The engine does the same as the other game with the same orders* is said if at least nine are *alike* and none *differs*. If one figure differs on two maps in the same direction, that is a fault to be found, whatever the others say.
- **One draw there:** each figure is looked up among our ten. Outside all ten and beyond 0.8 to 1.25 is *differs*; by luck alone it lies outside in 2 of 11.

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

## 1.05 and 1.06

The Lab plays by the rules of the community patch 1.06, and our trials are of 1.05. What differs on the game's own maps, by [rules-106-v1.md](rules-106-v1.md):

| 1.06 | Does it bear on the bot? |
| --- | --- |
| A station's price is not held to where its cargo last went | yes: what its trains are paid |
| Goods delivered at a loss cost the company money | yes |
| A train told to take one cargo alone takes it at a loss too | **yes: the bot tells trains so where the goal asks for a cargo** |
| Other companies buy industry in any month | yes: the bot competes for it, and the first money goes there |
| A rival's train waits at its first stop; what an event sets for a time returns; a depression can come | little |

**So the Lab is held beside our `community-106`,** with games of ours played anew under that profile, never beside the trials of 1.05. That needs two things first: `mirror next` takes saves of 1.05 alone today, and the bot has no round of games under 1.06. A round of 34 maps and four seeds comes before level 2 there, and says by itself whether our claims carry over from 1.05 to 1.06.

Whether the Lab has these seven as the patch has them, is for whoever knows the Lab to say; it is asked before the first game.

## What the bot reckoned, and what came

The bot tries lines and trains in its head by **our** rules. That is the bot and no cheat: but where the other game answers otherwise, that is the most valuable thing this gives. Kept for every order that was done there, a line each:

- **the cost** it had here, and what it was there;
- **the yearly gain** the bot reckoned with as it chose it (it says so of every line, train and industry), and what came in the first full year there, by the account of the train or the industry in the save;
- **what our own copy came to** with the same order in that year.

The third keeps two things apart: a bot that hopes too much, which it does here as well ([bot-trains-v1.md](bot-trains-v1.md): it reckoned with $199K a train where $129K came), and an engine that pays otherwise. Of each kind of order the median of the ratios is told, with how many there were; under ten no conclusion is drawn.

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

**Until level 2 is through, every page that says the bot *wins* a map means: in rt3engine.** [The newest campaign](../experiments-campaign-accounts.md) and [the games worth watching](../games-worth-watching.md) say so in their first lines.
