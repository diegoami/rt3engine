# Clock, order and draws: the original and the engine (v1)

2026-12-24 · [#439](https://github.com/diegoami/rt3engine/issues/439) (F3 of
[#434](https://github.com/diegoami/rt3engine/issues/434)). **Claim levels, given for each statement: observed** in the running original 1.05 from
outside, **static** where only its code says so, **compared** where the engine was set beside it. Nothing in the engine was changed.

## In short

- **The original works a quarter of a day through at its end.** Its random state moves only then, and the cells of the freight grid that
  act are those of the quarter that is ending, by its own day.
- **The engine does the same, cell for cell**: in 60 comparisons over 30 different quarters the same cells changed, and none of a quarter beside.
- **At a month's turn** come the last draws of the old month, then the date and the month's charges, then the new month's draws, and then what
  trains cost by the week. As the day begins the generator gets a new seed, by a rule read in the code that held 9 times of 9, a quarter's and a year's beginning among them.
- **Three rules of ours were refuted** and stand here as such: two on the money, which does not move all at once with the date, and one that said *exactly* of the grid.
- **What the engine had not then**: the towns' monthly step, in which buildings come and go. It came with [#494](town-change-v1.md#what-the-engine-has-of-it). The comparison was run again with it on 2026-12-25,
  on the same four runs: only the digests of the engine's two games moved, and no rule and none of the 60 comparisons has another outcome. So it was again on the same day with the towns' yearly sizes (#536).

## The runs

The original on the cloud host, loaded from a save and left alone, as in [original-baseline-v1.md](original-baseline-v1.md#the-runs), by `replay_save.py --watch`:

| Run | Save | Watched |
| --- | --- | --- |
| `q` | `RT3_CONTROL_SAVE_105`, quiet | over 1 February and 1 March 1829; the grid for four days after each |
| `t1`, `t2` | `RT3_TRACK_SAVE`, one train, from 13 February 03:00 | over 1 March; the grid for four days after |
| `y` | the quiet one | over 1 January 1830, until the game opens its yearly ledger and stands; the grid for four days after |

At the slowest speed the driver reads the clock, the money of the company and of the player, and the random state from the running program's memory, some
hundred thousand times a second, and keeps every change. It never writes. The grid is copied once in each quarter, away from its ends.

**What such a watch can miss.** One pass over all values takes some 7 µs and is not one instant: the clock is read first and the random state last.
- A change that comes and goes back between two passes is not seen.
- Two changes between two passes have no order here.
- A pass can fall into a change, and then holds the old value of what it read first and the new value of what it read last. That happened at 1 February in `q`.
- Which routine drew is not seen, only how many draws there were. That part is static.

## The rules, and what became of them

Declared and committed before the runs were read (`5d521c2`, `63e7537`), from the code and one earlier watch, which is not counted.

| Rule | | Tried | Refuted |
| --- | --- | ---: | ---: |
| **quarters** | the random state moves only in the step that ends a quarter of a day | 36 | 0 |
| **reseed** | as a day begins the state becomes itself + that midnight's minutes + 0x25 × the day of the month, with no draw between | 9 | 0 |
| **turn** | the money changes once, as the date does | 5 | 4 |
| **still** | all of the money and the date change between the same two draws | 5 | 2 |
| **turns** | the table of 256 draws comes from the seed 0x61 | 5 | 0 |
| **cells** | the cells that changed are exactly those due in the quarter that ended | 78 | 9 |
| **undue** | no cell changed that was not due | 78 | 0 (read off afterwards) |

**turn** said: the money changes once, as the date does, and with no draw. In `q` at 1 February it changed in two passes 10 µs apart, the first with the old
minute. **still** was put in its place after that, before any other run's files existed: all of the money and the date between the same two draws. The saves with a train
refuted it: fuel and the trains' maintenance move after some of the new month's draws, 14 µs later. The code says why: they are charged by the week, by `0x0040a910`, after the month's
work is done. The month's own charges did fall into one state each time. **That last sentence was read off these runs and is no rule that they tested.**

The first check of **turn** had left the refuting boundary out of its count without a word. It was found by reading the run itself, and is a test now.

**cells** held in all 60 tries of 1829, over 30 different quarters. In `y`, 9 of 18 quarters had one or two due cells whose stored prices did not change, 10 in all of some 3,500. Prices are kept in steps of $16, so a cell can presumably act and stay in its step; that was not
looked at. No cell changed out of turn, in any of the 78.

`y` was made three times. The first stopped for want of disk before the game began. The second stood before the ledger that the game opens as a year begins, and its watch was lost.

## The clock

| | Original | Engine |
| --- | --- | --- |
| Smallest unit | a minute; the world is worked in quarters of a day, 112 a month | a tick, 30 a month: 1,344 minutes or 3.73 quarters |
| A quarter is worked | at its end, with its own day and number (observed) | at the first tick at or after its end; the grid keeps the original's quarters |
| Month's charges | with the date (observed) | at the one tick at which the date moves (compared) |

**Only every fifteenth tick ends with a quarter of a day.** Between them the engine's trains and its grid are up to three quarters apart. So at a tick that is not one of
these, the two sides are to be compared by quarters and not by days.

## The order at a month's turn

| | What | Level |
| --- | --- | --- |
| 1 | the cells of the last quarter; a quarter of the buildings (it is a week's end too); the week's end of the map's events | static |
| 2 | companies, players, trains and stations close their month; the events of its end | static |
| 3 | the last draws of the old month | **observed** |
| 4 | the date moves | **observed**, with 5, order between them static |
| 5 | the companies' charges: overhead, interest, dividend, salary; then the players' interest | **observed** with 4; the player's cash was seen to move twice, the salary first |
| 6 | the events of the month's beginning, the economy, **the towns** (`0x00421c20`) | static |
| 7 | the first draws of the new month | **observed**, after 5 |
| 8 | each train's fuel and maintenance for the week | **observed**, after some of 7 |
| 9 | the generator gets the day's seed | **observed**, last |

The snapshots cannot tell apart what falls between two draws or two passes: 4 from 5, the lines within 5, and the steps within 2 and 6.

The engine at its tick: its trains, its rivals, then the week's end, the month's end, the charges, the month's beginning. Of the original's order it has all but 6's towns; its trains
were charged with their run and not after the month. **Since `trains` 3 ([#567](https://github.com/diegoami/rt3engine/issues/567)) they are charged by the week, after a new month's other charges, as in line 8.** So **turn** is now refuted
in the engine too, in 6 of its 10 cases: the money of a company with a train moves at three more ticks of a month. For an idle company nothing of that shows.

## One bounded draw, on both sides

**Which cells act on which day.** The original fills a table of 256 numbers from 0 to 13 once, from the seed `0x61`, and a cell acts in the quarter whose number is its own modulo 4, on the two days whose number modulo 14
is its entry's (`0x00450030`). The engine makes the table by the same steps (`turns` in `engine::freight`).

| Asked | Found |
| --- | --- |
| Seed and state | the constant `0x61`; the state is put back afterwards, so the table takes nothing from the game's own stream (static) |
| Ends of the range | 0 and 13, both reached |
| Number of draws | 256, once |
| The program's table in memory | equal to the computed one, all 256, in every run (observed) |
| What it decides | the cells that changed in each quarter are the same in both, 60 of 60 comparisons, over 30 different quarters (`y` was not set beside the engine) |

What could have refuted it: a quarter earlier or later is another set of cells and shares none with it; so is a day. **It is a weak test of chance**, since the seed is a constant: it shows the arithmetic, the range and the boundary, and nothing of the game's own stream.

**The day's seed** is new to the records: `state + minutes of that midnight + 0x25 × day of the month`, in 32 bits (`0x0040aaae`). So a day's draws follow from the state at its first minute alone. The save does not hold that state. The engine
has streams of its own for each purpose, on purpose: its draws are not the original's, and an outcome that hangs on chance can be compared by its spread only.

**The first building that comes** is bounded on the original's side only. Buildings come as a month begins, when `0x00421c20` goes once through every town and calls `0x004235c0` with a twelfth of a year (static). It fits the saves of [#437](original-baseline-v1.md#unstable), which hold the new buildings
within a minute of the boundary. How each town decides was not traced. **The engine has no such step**, so there is nothing to set beside it.

## How many draws

In the step at the end of each quarter, the last day of a month and the first of the next:

| | 06:00 | 12:00 | 18:00 | 24:00 | 06:00 | 12:00 | 18:00 | 24:00 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `q`, 1829-02-01 | 158 | 224 | 361 | 11083 | 99 | 128 | 268 | 260 |
| `q`, 1829-03-01 | 158 | 223 | 358 | 803 | 99 | 128 | 268 | 260 |
| `t1`, 1829-03-01 | 169 | 210 | 314 | 807 | 89 | 123 | 262 | 240 |
| `t2`, 1829-03-01 | 169 | 210 | 314 | 1063 | 89 | 123 | 263 | 241 |
| `y`, 1830-01-01 | 157 | 224 | 359 | 764 | not watched | not watched | not watched | not watched |

So a quarter within a day takes nearly the same number each time, from quite different states: the quiet save and the one with a train differ, the two runs of one save hardly do.
The month's turn is what varies: 11,083 at 1 February and 764 to 1,063 at the others. What drew ten thousand times then was not found.

## The engine again from a checkpoint

45 ticks from each save in one go, and with the game saved and opened again at tick 28, 30 and 32: two before the month's turn, at it, two after. **The state's digest is the same each time**, for both saves.

## The save with a train

It runs in the engine by the way of [#438](fidelity-first-difference-v1.md#how-the-engine-was-given-the-save): read as a map. The first difference is again at the start, and the first of all is **the date**: 13 February 03:00 in the save, 1 January in the engine. Then:

| At the start | Original | Engine, seeds 7, 8, 9 |
| --- | ---: | ---: |
| Interest, overhead, salaries of the year | 1,939.39, −500.00, −833.33 | 0, 0, 0 |
| Player's cash | −$9,220 | $100,000 |
| Companies, those wound up included | 3 | 1 |
| Station records | 3 | 2 |
| Buildings | 515 | 537, 547, 540; the saved ones are all there |
| The freight grid | | differs |

The company's cash, its track, stations and train, its shares and their price, and the number of trains and pieces of track agree.

In the original the money of the two runs was the same to the last bit at 1 March, with a train on the line. On 6 March they differed in buildings, 516 and 517, in the grid, **and in cars, 4 and 3**.

## What can be compared from here on

- **Reliably:** the money of the month's charges; the date, by the saved minute; the grid's turns, by the quarter.
- **By spread only:** what comes of a draw from the game's stream: buildings, prices near them, and what a train loads.
- **Not yet:** anything that hangs on the start, until a run begins with the save's own state ([#488](https://github.com/diegoami/rt3engine/issues/488)).

## Limits

- One host, the slowest speed, four runs. **It is known of one year's beginning only that far:** the watch ends at the ledger, before the new day's first quarter. That a faster game takes the same steps is not shown.
- Of the money only the company's running ledger and the player's cash were watched, and of the grid only prices.
- The order of draws among routines, and the towns' decision, are not traced.

## Repeat

```sh
. .cache/env.sh
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work review-tmp/order/q --months 2 --watch            # boots the original
python3 tools/oracle/replay_save.py "$RT3_TRACK_SAVE" --work review-tmp/order/t1 --months 1 --watch                  # and again as t2
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work review-tmp/order/y --months 12 --watch --last
python3 tools/clock-compare.py --runs review-tmp/order --quiet "$RT3_CONTROL_SAVE_105" --track "$RT3_TRACK_SAVE"     # boots none; a minute
python3 tools/oracle-order-test.py; python3 tools/clock-compare-test.py                                              # made-up inputs
```

The [artifact](clock-and-order-105-v1.json) comes out again byte for byte from the same runs, which are private. 44 changes made on purpose to these tools, each against its test, are all caught; seven were not at first.

Repeating the comparison after [#523](https://github.com/diegoami/rt3engine/issues/523) moved
the new-game checkpoint digests for the two *British Isles* starts. Each start still reaches its
own digest in one pass and when saved at tick 28, 30 or 32. The clock, cell and original-run
comparisons reproduced the previous record.

Repeating the same runs with annual town loads ([#552](https://github.com/diegoami/rt3engine/pull/552))
changed only those eight new-game digests. Both paths still reproduce their own digests at all four
checkpoint schedules.

## A look that changed the game (2026-12-26)

Found by filming a recorded win. A station's price is held for 24 months to where a cargo went. The engine judged the end of that by the quarter-day a stretch of its sweep *began* at, and a stretch ends wherever somebody asks for the freight. A window asks after each tick, a replay seldom, so a price could be free some days sooner in the one than in the other, and from there on the two were different games.

- **Shown** on *Germantown*, seed 7, `rivals` 9: looked at each tick and not at all, the states part at tick 1,616. A game played for 57 months as a window plays it was refused when it was opened again.
- **Since `freight` 2** the end is judged by the day a cell is updated. Looked at every 1, 7 and 30 ticks, a bot's game of 2,171 orders comes to one state.
- **A game of `freight` 1** keeps its rule. Where it does not come to its digests, it is played once more with a look after each tick, as a window did: the refused game above opens. One that was played partly in a window and partly by `rt3ctl` may still be refused.
