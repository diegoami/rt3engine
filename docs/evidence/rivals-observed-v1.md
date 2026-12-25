# Whether other companies come, in the running original (v1)

For [#494](https://github.com/diegoami/rt3engine/issues/494) and the rule that [rivals-building-v1.md](rivals-building-v1.md#declared-for-a-run-of-the-original)
declares: how many companies and trains others have, in games in which the player does nothing.

## The seven quiet years

Counted in the kept saves of [town-change-observed-v1.md](town-change-observed-v1.md) (*British Isles*, January 1829, 1.05): **no other company, no train and no station, in any month of any of
the seven.** `rivals_spread`, Track A's tool, unchanged at `a0fd4ff`, run by Track C with 0 trains for each:

```text
== British Isles, 32 games
after 1 months: trains 2 to 2, the middle 2, the mean 2.0; companies 1 to 1
  7 games of the original: the mean 0.0, the engine's middle 99 % 2.0 to 2.0: REFUTED
after 6 months: trains 2 to 4, the middle 4, the mean 3.1; companies 1 to 2
  7 games of the original: the mean 0.0, the engine's middle 99 % 2.3 to 4.0: REFUTED
after 12 months: trains 4 to 4, the middle 4, the mean 4.0; companies 2 to 2
  7 games of the original: the mean 0.0, the engine's middle 99 % 4.0 to 4.0: REFUTED
```

The seven began from one save, `RT3_CONTROL_SAVE_105`. That is a new game saved at once (`tools/oracle/save_start.sh`): its two wound-up companies are the map's own, which its start
events switch off in single player. What the seven share is what a new game draws at its start.

**Why nobody came.** Of three chairmen one is the player and one is marked as not in use. The third has $150,000 and a wait of 62 days (`+0x1e5` of his record). On 1 April, the first turn of a month past it, the wait grew by
**1,680 days, five years, in all seven years.** By the reading of the program that is what follows where no first line can be laid; for want of room it would be one year. So he looked in time and found nothing.
This was found after the count, in the same saves, and is what the new games below are asked about.

## The turn of the year in nine runs

Track A's `town_turn_against_saves` at the same commit, run by Track C on the seven years and on the two of `RT3_TRACK_SAVE`. The whole output:

```text
== quiet/r1/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r2/vanilla-105/saves: 12 months found
  + FarmGrain in General England: a field fits at 0.728 of its land
  a year begins; trains took from or brought to []
== quiet/r3/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r4/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/r5/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/slow1/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== quiet/slow2/vanilla-105/saves: 12 months found
  a year begins; trains took from or brought to []
== track/t1/vanilla-105/saves: 13 months found
  a year begins; trains took from or brought to ["Bath"]
== track/t2/vanilla-105/saves: 13 months found
  a year begins; trains took from or brought to ["Bath"]
== all
bound: tried 612 times, refuted 0 times
earned: tried 606 times, refuted 0 times
field: tried 1 times, refuted 0 times
growth: tried 612 times, refuted 0 times
off: tried 612 times, refuted 0 times
result: tried 612 times, refuted 0 times
size: tried 612 times, refuted 0 times
took: tried 606 times, refuted 0 times
```

The digests of all saves read are at the end of [town-change-long-runs-105-v1.txt](town-change-long-runs-105-v1.txt).

## New games

### Declared before they were played

- **The runs.** `n1` to `n5`: five new games of *British Isles* in 1.05 by `tools/oracle/stages/new-british-isles.txt`: the first map of the list as it is offered, the briefing's OK, the default company with what
  the game proposes, and nothing after that. Twelve months, a save at the start and as each month begins. The game asks nothing else in that time as far as is known; if a window stands in the way the run ends there, and that is said.
- **Settings**, read from each first save: the level of difficulty, the number of chairmen and which are in use, the companies wound up.
- **Counted**, by `tools/rivals-count.py`, in every save: companies beside the player's that are not wound up, trains, stations; each chairman's cash.
- **Each chairman's search.** One who is in use and is not the player has a wait from the start, 45 to 270 days by the program. At the first turn of a month that is not before it one of these follows, and the month is given:
  he **founded** a company; he was **set back one year** (no room); he was **set back five years** (no first line). `due-and-nothing` refutes the reading of when he looks.
- **What is expected** from the seven years: set back by five years in most games or all. If in some game a company is founded, the seven years were one draw among several.
- **The rule** for the engine is Track A's: after 1, 6 and 12 months the mean of the trains against `rivals_spread`. The five are given to it by themselves, not added to the seven.
- **What it cannot tell:** why no line can be laid, and other maps. A chairman marked as not in use is not one who failed.
