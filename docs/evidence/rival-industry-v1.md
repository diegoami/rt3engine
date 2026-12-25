# In which months a rival looks for an industry, in both programs (v1)

For [#455](https://github.com/diegoami/rt3engine/issues/455): the second of the runs that [rules-106-v1.md](rules-106-v1.md) asks for, on its rule
**E**: in 1.05 a rival buys industry in November and December, 168 days after the last time at the earliest, in 1.06 in any month and without a wait.

## Declared before the runs

**The save.** A new game of *East Coast, USA* in 1.05, version 9701, January 1830, saved after the briefing with no company begun by the player. The map starts with two other companies, *Atlantic & Southern* and *Roanoke Railroad*, with eight
stations and four trains between them, and $13,971 and $96,596. `tools/rival-industry.py author` gives each $3,000,000, eight bytes in all, so that the bar of $300,000 is no hindrance at first.
The bytes are private.

**The runs.** `105-1`, `105-2` in the original 1.05, `106-1`, `106-2` in the full 1.06, by `tools/oracle/play_stage.py`, no order given. A save as each month from February to December begins and on 28 December, the year's last day.

**What is read.** Not the purchase alone, which needs an industry worth its price. A company's record holds the minute of its **last look** for one (`+0xd29`). The program writes it each time it has gone through the search, whether it bought or not (`0x00401c07`; read in
1.05, and taken to be the same in 1.06, whose changes there are the two jumps that the page names).

| | 1.05 | 1.06 | Refuted if |
|---|---|---|---|
| `looks`, for each company | none before November; one in November or December, and no second in the year | one in every month from January on | 1.05 shows one before November, or two; 1.06 misses a month before December |
| `purchase` | its industry in the books does not grow before December's first save | it may at any time | 1.05 shows a purchase by 1 November. In 1.06 one by then holds; none is `not-seen`, since nothing may be worth its price |

- A 1.05 run without any look in the year is `not-seen`, and no pass.
- A look is seen only if no later one has covered it: with a save a month, one of two within a month would be missed.
- The money is far above what such companies have. It decides whether they buy, by the reading, and not when they look.
- If the game does not go on without a company of the player, or a window stands in its way, the run ends there and that is said.
