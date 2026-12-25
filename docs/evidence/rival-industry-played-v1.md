# In which months a rival looks for an industry, in both programs (v1)

For [#455](https://github.com/diegoami/rt3engine/issues/455): the second of the runs that [rules-106-v1.md](rules-106-v1.md) asks for, on its rule
**E**: in 1.05 a rival buys industry in November and December, 168 days after the last time at the earliest, in 1.06 in any month and without a wait.

## Result

2026-12-25. Four runs, none failed or made again, both installations unchanged after each. Figures: [rival-industry-played-105-106-v1.json](rival-industry-played-105-106-v1.json). **Rule E holds in all four, for both companies.**

| | 1.05, `105-1` and `105-2` | 1.06, `106-1` and `106-2` |
|---|---|---|
| Last look for an industry | **1 November, 00:00, once**; none before, none after | **at every month's turn**, 1 February to 1 December: 11 of 11 |
| Industry in the books before November | 0 in every save | from 1 February on |
| Bought in the year, *Atlantic & Southern* | $450,000 and $675,000, both at the turn of 1 November | $2,257,500 and $2,325,000, at five or six turns |
| *Roanoke Railroad* | $562,500 and $450,000, the same turn | $2,175,000 and $2,137,500, at five turns |

Beside it, from saves made for something else: in ten years of *Germantown* in 1.05 the mark of all four rivals is 1 November of the year just over in every yearly save, 40 of 40 ([rivals-observed-v1.md](rivals-observed-v1.md)).

- **Tested cleanly:** when each program looks, in both pairs. The purchase in 1.05: by `105-2` alone, since the rule for it was mended after `105-1` was read ([below](#changed-after-105-1-and-106-1-were-read-before-105-2-and-106-2-were)).
- **Not tested:** what is bought. The save of the month before each turn is kept for whoever reckons it by [rival-industry-v1.md](rival-industry-v1.md). Nor the bars of $300,000 and two stations: both companies had far more money than such companies have, given to them.
- The clock went on without a company of the player, and no window stood in its way.

## Do it again

```sh
python3 tools/rival-industry.py author EAST-COAST-START.gms industry.gms
python3 tools/rival-industry.py stage > industry.txt
python3 tools/oracle/play_stage.py vanilla-105 industry.gms industry.txt 105-1        # community-106-full for 106-1
python3 tools/rival-industry.py read RUNS/105-1 RUNS/105-2 RUNS/106-1 RUNS/106-2 --check docs/evidence/rival-industry-played-105-106-v1.json
```

## Declared before the runs

**The save.** A new game of *East Coast, USA* in 1.05, version 9701, January 1830, saved after the briefing with no company begun by the player. The map starts with two other companies, *Atlantic & Southern* and *Roanoke Railroad*, with eight
stations and four trains between them, and $13,971 and $96,596. `tools/rival-industry.py author` gives each $3,000,000, eight bytes in all, so that the bar of $300,000 is no hindrance at first.
The bytes are private.

**The runs.** `105-1`, `105-2` in the original 1.05, `106-1`, `106-2` in the full 1.06, by `tools/oracle/play_stage.py`, no order given. A save as each month from February to December begins and on 28 December, the year's last day.

**What is read.** Not the purchase alone, which needs an industry worth its price. A company's record holds the minute of its **last look** for one (`+0xd29`). The program writes it each time it has gone through the search, whether it bought or not (`0x00401c07`; read in
1.05, and taken to be the same in 1.06, whose changes there are the two jumps that the page names).

| | 1.05 | 1.06 | Refuted if |
|---|---|---|---|
| `looks`, for each company | none before November; one in November or December, and no second in the year | one in every month from January or February on | 1.05 shows one before November, or two; 1.06 misses a month before December |
| `purchase` | its industry in the books does not grow before December's first save | it may at any time | 1.05 shows a purchase by 1 November. In 1.06 one by then holds; none is `not-seen`, since nothing may be worth its price |

- A 1.05 run without any look in the year is `not-seen`, and no pass.
- A look is seen only if no later one has covered it: with a save a month, one of two within a month would be missed.
- The money is far above what such companies have. It decides whether they buy, by the reading, and not when they look.
- If the game does not go on without a company of the player, or a window stands in its way, the run ends there and that is said.

### Added on 2026-12-25, still before any of it was played

- **The first turn.** A company takes its turn as a month begins. The runs start on 1 January, so in 1.06 the first look may be January's or, if a new game has no turn of its own on its first day, February's. The rule first asked for January alone, which was an error of this page.
- Track B's `rival-industry-v1.md` ([#535](https://github.com/diegoami/rt3engine/pull/535)) reads the whole rule and foretells the same: in 1.05 `+0xd29` is 0 until the first November, then that turn's clock to the next November; December only for a company that could not look in November. **Any other month
  refutes it.** So a first look in December is `holds` here only as that page explains it, and is said.
- **What is bought** can be foretold by that page's formula from the save before the turn. The save of each month is kept for it; the reckoning is not made here.
- The $3,000,000 is spent on lines and trains first, in the same turn. Whether a company still had $300,000 at its look is seen in the save after it, and given.

### Changed after `105-1` and `106-1` were read, before `105-2` and `106-2` were

The table gives a purchase by 1 November as a refutation of 1.05. A turn is as the month begins, and the save of 1 November is made some minutes after it: so what that save is the first to show was bought **in** November, at the very turn of the look. Both companies of `105-1` bought there, and the tool gave the rule as refuted by its
letter. It is the same slip as with January above, which was mended for the looks and overlooked here. `purchase` is now refuted by industry in the save of 1 October or before. For `105-1` that is a judgement made with the figure in view; `105-2` tests it.
