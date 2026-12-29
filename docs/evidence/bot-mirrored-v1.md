# Whether the bot of the mirror is the bot of our claims (v1)

2026-12-28, [#737](https://github.com/diegoami/rt3engine/issues/737). By [the mirror](../mirror-protocol.md) the bot thinks on a save of another game, a month at a time, and is another program each time it is started. **Before it plays there it has to play here so, and win what it wins without.** Else a difference in the other game would say nothing of the game.

## 1. Its memory is whole

The bot is torn down after each month's work and made anew from what it wrote down (`experiment run --anew`, `player/kept.rs`): its towns, trains with their accounts, what it learned of travellers and speeds, what was searched in vain, its works, its clock. Nothing else of the game changes, so **the game has to end in the same digest**.

**Four of four did** (*South East USA* 301, *Third Republic* 321, *Italy* 321, *Poland* 301, whole games). Left out on purpose, one at a time, on *South East USA*: the trains' accounts, the pairs of towns without a line, what it saw of travellers. Each time the digest was another, so the trial sees a gap.

**All 34 maps with seed 302: 33 did, and *Chicago to New York* did not.** The trial had found two gaps, both of an event that takes the company's railway away for three years and gives it back:

- a station that was not there as the bot wrote was not written down. Now its place is, and it is found again when it comes back;
- the bot does not look after every train it gets back. Of two that look alike, one looked after and one not, the wrong one was taken. Now the whole fleet is written down, and the two lists are laid beside each other so that as many trains as can be are the same.

With both mended that game ends in the same digest too. **The 34 maps are to be played again with the mended memory,** for it is another one than the 33 were played with.

## 2. It plays by the mirror

`experiment run --mirrored` (`player/mirrored.rs`): each turn is a copy of the game as it stands on the **last day** of a month. The bot is made anew from its memory, lets its copy go on to the first of the next month and does its month's work there; what it wants to stand is carried over into the game, which runs on for a month. So four things differ from a game played straight:

| | Straight | By the mirror |
| --- | --- | --- |
| The day of its orders | the first of a month | the last of the month before, by the prices of the day after |
| An order that the game refuses then | it tries another | it hears of it a month later, and leaves it alone for a year |
| What it knows of its trains' trips | every trip | nothing: a save has none. It takes each train's account and mean speed |
| Chance | goes its own way from the first such day on | |

The saves themselves are not tried by this: what a taking over loses, no game of this engine can show, for it writes no saves of the original.

**Seen while it was made,** on games of seeds 301 and 321: of 783 orders in *South East USA* none was refused, of 321 in *Italy* ten. A question that was open on the first day had to be answered in the game before the orders came: without that *Italy* had silver in place of gold. The mean speed of a save was suspected of misleading the bot, for it has the stops in it; beside the trips of three games played straight it is as good as they are (0.18 to 0.37 of the tables, for 0.19 to 0.39).

## The condition

*Written before any of its games was played.* Seeds 331 to 334 on all 34 maps, [136 pairs](bot-trials/mirrored-games.txt), which nothing was played on: the bot played straight, and by the mirror, by one program.

1. **The guard of every new version:** medals worse in no more than two pairs more than better; points (gold 3, silver 2, bronze 1) no more than 3 % fewer; no more than one company more lost.
2. **Its memory:** the same 34 maps with seed 302, straight and made anew: 34 same digests.

If 1 fails, the mirrored bot is not the bot of our claims, and no game in another program is set against them until it is mended or the difference is told with every result.

## What came out: missed

2026-12-28, 272 games ([table](bot-trials/2026-12-28-mirrored-seeds-331-334.tsv)), two machines, version 8 at 4f1009c0.

| 136 pairs | Straight | By the mirror | Condition |
| --- | ---: | ---: | --- |
| Medals better / worse | – | 14 / 19 | two more worse are allowed, there are five: **missed** |
| Points | 161 | 160, 0.6 % fewer | 3 %: holds |
| Companies lost | 7 | 11 | one more is allowed, there are four: **missed** |
| Games with a medal | 80 | 79 | not judged |

**So the bot of the mirror, as it was, is not shown to be the bot of our claims.** It is no proof that it plays worse (19 against 14 comes by chance in every second such trial), and it was to be shown that it does not. No game in another program is set against our medals with it.

The six games in which one of the two lost its company have nothing in common that was seen. By the mirror there are fewer trains: 9.5 on the average after ten years, for 10.2.

## The second round

Two faults were found and mended while those games ran, both before anybody looked at them:

- **the memory had two gaps** (above);
- **the orders were given a day too early.** The bot reckons with the first of the month, when the money of the month that ends is in. The game here got its orders on the last day before, and refused some for want of cash; so did the original, for an industry of $370,000. Now the game goes on to the day of the orders first, here and in the protocol.

*Written before any of its games was played.* The same 34 maps with seeds 361 to 364, which nothing was played on, version 8 on `main` 9e8d0caa with both mends, straight and by the mirror, and **the same condition word for word.** If it misses again the mirror stays a tool for single months and for level 1, where no bot thinks, and level 2 is not begun with it.
