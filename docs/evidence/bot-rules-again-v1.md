# The bot's rules, measured again on the bot that sees what a person sees (v1)

2026-12-27, [#554](https://github.com/diegoami/rt3engine/issues/554). The rules `objective` plays by were chosen while it read travellers, time and fuel from the session. Since its version 2 it does not
([bot-blinkers-v1.md](bot-blinkers-v1.md)). A rule that was right for one that knew more need not be right for one that knows less.

## Declared before any play

One program, the bot's version 2 on `freight` 5 and `trains` 8 (eca0d76e), with a switch for each rule. `objective`, seeds 7 to 10. The base is the program without a switch, the 32 maps, 128 games.

**Two rules, each taken away alone, 128 pairs each. A measurement, no bar:** medals, golds, maps with a gold, companies lost and fortunes are shown.

1. **Without a mine before a line** (`buy_what_beats`).
2. **Without trains judged by their account and forecast by what comes in a year** (`by_account`): both halves together, as they were proved together.

A rule helps if the bot has more points with it than without. One that does not is not taken out for that: it is put to a last word on fresh seeds first, declared then.

**The rights where a line begins,** by the bar of a mended fault in [bot-trains-v1.md](bot-trains-v1.md): *Orient Express*, *Crossing the Alps*, *New Beginnings* and *Coast to Coast*, 16 pairs, medals worse in at
most two games more than better, and at most one company more lost; the other 28 maps with seed 7 end with the same digest with and without.

**A line that loads have to go over (F),** as declared there: nine maps, 36 pairs, more points, no fewer maps with a gold, at most one company more lost; the other 23 maps with seed 7 end with the same digest. Then
seeds 141 to 156, 144 pairs, once. **Changed before any of its games:** it is played on the bot's version 2 and not on the one before, by the orchestrator's decision, and without waiting for the verdict on
Track B's date; if that comes into `main` first, the last word is played with it on both sides.

## What came of it

487 games, 2026-12-27 ([table](bot-trials/2026-12-27-rules-again-seeds-7-10.tsv), [patch](bot-trials/rules-again.patch)). Points: gold 3, silver 2, bronze 1.

### The two rules

| 128 games each | Gold, silver, bronze | Points | Maps with a gold | Lost | Median fortune |
| --- | ---: | ---: | ---: | ---: | ---: |
| The bot as it is | 36, 21, 24 | 174 | 15 | 10 | $4.87M |
| Without a mine before a line | **44, 25, 24** | **206** | **17** | 10 | $5.39M |
| Without trains judged by their account | 26, 23, 25 | 149 | 14 | **19** | $4.97M |

- **The account helps:** with it medals are better in 38 games and worse in 26, and nine companies fewer are lost.
- **The mine before a line does not help this bot.** With it medals are better in 18 games and worse in 30 (two-sided p 0.11); without it there are eight golds more. *Texas Tea* alone makes four of them: gold in all four games without the rule, and none
  with it. Leaving that map out, 40 golds stand against 36, and 194 points against 174: it is not that map alone. This is not proved: p is above 0.05, and the seeds are those the bot was chosen on.

By what was declared the rule stays for now, and is put to a last word on fresh seeds, below.

### The rights where a line begins

| | Without the mending | With it |
| --- | ---: | ---: |
| Four maps, 16 games: gold, silver | 6, 2 | 4, 4 |
| Points | 22 | 20 |
| Lost | 0 | 0 |

Medals are better in one game and worse in three: two more, where two were allowed. No company is lost. **The other half of the condition is not met:** of 28 other maps one does not end with the same digest, *Dutchlantis* with seed 7
(gold without the mending, silver with it). The condition took for granted that rights at the beginning of a line count on the four maps alone; *Dutchlantis* sells rights too. So by the letter the mending **missed its bar**. It is in `main` since #672.

What speaks for it is what it mends, and not its results: without it the bot begins a line it cannot pay to the end, since it leaves a price out that it must pay. By medals it is no gain.

**It stays, by the orchestrator's decision of 2026-12-27,** with the condition missed by the letter: a price that has to be paid belongs in the reckoning.

### A line that loads have to go over (F)

| Nine maps, 36 games | Gold, silver, bronze | Points | Maps with a gold | Lost |
| --- | ---: | ---: | ---: | ---: |
| Without | 11, 6, 9 | 54 | 5 | 0 |
| With F | 12, 8, 6 | **58** | **7** | 0 |

The other 23 maps end with the same digest. **All that was asked is met,** so F comes to its last word on seeds 141 to 156. That is not begun either.

## The last word on a mine before a line

*Declared by the orchestrator on 2026-12-27, before any of its games.* The strict bot of `main` without the rule against the same with it, seeds 71 to 78, which nothing was played on before, 32 maps, 256 pairs,
once. If the rule that binds track together is on `main` when they begin, both sides are played with it. They begin after the games of [bot-joined-v1.md](bot-joined-v1.md).

The rule is taken **out** if, without it,

1. medals are better in more games than they are worse,
2. of 256 companies at most two more are lost (one in a hundred), and
3. there are no fewer golds.

**No proof against chance is asked**, other than in the trials before. Those were to put a rule in. This one takes a rule out: the bot without it is the simpler one, and the nicer one to watch, for it lays lines first where now it buys farms and mines for years
before its first train. Whoever reads the result should know that a rule that does nothing would be taken out by these conditions about half the time.

### What came of it

512 games, 2026-12-28 ([table](bot-trials/2026-12-28-mine-seeds-71-78.tsv)), the bot's version 5 at b0d3e9a0, on three machines, where houses stand in the way of track. Lines begin at one's own track on the ten maps alone that ask for it ([bot-houses-v1.md](bot-houses-v1.md)).

| 256 games each | Gold, silver, bronze | Points | Maps with a gold | Lost | Median fortune |
| --- | ---: | ---: | ---: | ---: | ---: |
| With the rule | 53, 53, 47 | 312 | 18 | 23 | $4.50M |
| Without it | 56, 50, 59 | 327 | 18 | 20 | $4.25M |

1. Medals better in more games than worse: **no, 52 against 53.**
2. At most two more companies lost: yes, three fewer.
3. No fewer golds: yes, three more.

**The rule stays,** for all three were asked, and the first is missed by one game. As close as that is, it says that the rule does next to nothing for medals in all: 52 and 53 is what a coin gives. It moves single maps, and in both directions. More points without it on *British Isles* (23 for 9), *South East USA* (18 for 11) and *Texas Tea* (12 for 5); more with it on *Eastern Canada* (11 for 3), *Argentina Opens Up* (21 for 13) and *South East Australia* (17 for 9). Those are picked out of 32 after the fact and prove nothing.

What the trial on seeds 7 to 10 had seen, 44 golds without the rule against 36, did not come back in that size.
