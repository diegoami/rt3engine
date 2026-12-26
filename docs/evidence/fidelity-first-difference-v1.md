# The engine beside the original: the first difference (v1)

2026-12-24 · [#438](https://github.com/diegoami/rt3engine/issues/438) (F2b of
[#434](https://github.com/diegoami/rt3engine/issues/434)). **Claim level: differential tooling, and one paired run over two month
boundaries.** The engine and the original 1.05 each ran from the same save, British Isles in January 1829, with no order given.
The original's side is [original-baseline-v1.md](original-baseline-v1.md). Nothing in the engine was changed.

This report keeps the historical save-as-map comparison. The explicit import now has its own
[time-zero comparison](save-state-import-v1.md).

## In short

- **They differ at the start, before any time passes.** The first declared difference is the **player's cash: −$10,000 in the save,
  $100,000 in the engine.** At the same moment the engine lacks the two companies that were wound up, has 25 to 33 buildings too many, by the
  seed, and has a freight grid of its own.
- **The company's money agrees**, to 12 cents, over both boundaries: cash, interest, overhead and salaries, with the dividend in
  the cash. This is the first row of the [scoreboard](fidelity-scoreboard-v1.md) with a measured pass.
- **What follows for buildings and freight cannot be read off this run**: they did not begin alike.

## How the engine was given the save

**No command starts a game from it**, which is a finding by itself, for [#454](https://github.com/diegoami/rt3engine/issues/454) and
[#62](https://github.com/diegoami/rt3engine/issues/62):

| Command | Refuses it with |
| --- | --- |
| `rt3ctl sim boot --save <save> --months 2` | `the save's track section yields no path` (it has no track) |
| `rt3ctl sim session init --map <save> …` | `"<save>" is not a map name: give a map of the installation's maps directory, as in --map "Go West!"` |

So the example `fidelity_trace` reads the save **as a map**, from a scratch
folder under `review-tmp/` that links to the installation and holds a link to the save under `maps/`. Nothing is written into an installation. It uses public functions only and goes the way of a new game with
costs. What the engine then does not take from the save is a finding and is not filled in.

| | |
| --- | --- |
| Input | `RT3_CONTROL_SAVE_105`, SHA-256 `e714873c94e00f62…`, for both |
| Original | three runs, a, b and c, vanilla-105, `accb099b…` |
| Engine | seeds 7, 8 and 9, the first run twice to see that it repeats itself; release build of the commit that holds this page |
| Observed | the start, 1 February and 1 March 1829 |
| Orders | none |

## Declared before the comparison

Fields, units, tolerances and reasons are in `tools/fidelity-compare.py` and in the artifact, committed (`a6a4a3f`) before the comparison
was run. **They were not declared blind:** a throwaway trace had shown the money, the counts and the grid's totals first. So each
tolerance rests on how the original stores the value: $0.50 for cash (single precision steps by 12.5 cents near $1.1M, at most eight
bookings), a cent for a ledger line, $16 for a price, 1/1024 load for a demand, 0.001 load for a stock, $1 for the player's cash, a quarter of a day for the clock, none for
a count.

**What the rule makes of the cash:** the gaps found, 0.04 and 0.12, are each under one step of 0.125. A gap of one whole step would be called equal
too, and so would four; a gap of $0.51 would be a mismatch. The rule was not narrowed to the gap that was seen.

A value is a **mismatch** only where the original's three runs agree and the engine is outside the tolerance with all three seeds. At the start the
original agrees with itself exactly, so there every difference counts. From the first boundary on, where the original does not agree with itself, a value
beyond its runs is `outside-noise` and proves nothing: three runs do not bound it.

## The save itself

99 comparisons at three moments: 76 equal, 17 mismatches, 2 within the original's noise, 4 outside it.

| At the start | Original | Engine | |
| --- | ---: | ---: | --- |
| **Player's cash** | −$10,000 | $100,000 | mismatch, **the first** |
| Companies, those wound up included | 3 | 1 | mismatch |
| Buildings | 530 | 563, 563, 555 | mismatch: all 530 are at their places, and 33, 33 and 25 more |
| Prices, of 419,840 | | | 86,283 mismatch with all three seeds, 32,975 with some |
| Demands | | | 1,342 and 1,104 |
| Stocks | | | 4,104 and 1,932 |
| Date, state of the economy, the company's shares, share price, cash, dividend, every ledger line, trains, stations, track | | | equal |

**What depends on the seed:** the number and places of the buildings, and the prices, demands and stocks, at all three moments. Nothing else
does: the money, the player's cash and every other count are the same with each seed.

*First* at one moment follows the order of declaration; all of these are there at time zero.

**Why, read in the code:**
- The player's cash is taken from the map's own table of opening money (`rt3_kit::money::read`), not from the player's record in the save.
- The run goes through the opening of a new game, which puts up buildings and works out three years of trade
  ([freight-model-v1.md](freight-model-v1.md#where-the-buildings-come-from)). The save's own cells are read by `rt3_kit::tiles` and not taken over.

| Company | | 1 February | 1 March |
| --- | --- | ---: | ---: |
| Cash | original | 1,101,415.375 | 1,100,334.250 |
| | engine | 1,101,415.417 | 1,100,334.372 |
| Interest, this year | original | 2,748.7500 | 5,501.0381 |
| | engine | 2,748.7500 | 5,501.0386 |
| Overhead, salaries | both | −500.00, −833.33 | −1,000.00, −1,666.67 |

The later mismatches are the same fields as at the start. Both boundaries' building counts and places are `outside-noise`: the original
has 530 to 534 and changes them. So does the engine since [#494](https://github.com/diegoami/rt3engine/issues/494): from 563, 563 and 555 it has 563, 565 and 555 on 1 February and 564, 567 and 555 on
1 March.

**Made again on 2026-12-25,** because the engine's own games changed with #494, and not because anything was measured anew: the original's saves are the same. At the start nothing moved. At the two
boundaries 40 values did: 8 counts of buildings, 6 of places, and 26 of the prices, demands and stocks (how many cells agree, and the first that does not). **No comparison and no row changed its result.**

## A new game beside it

A new *British Isles* of the engine is **another start**: its towns are drawn anew. It is compared in money and counts alone, and no row is judged by it.

| The same with all three seeds | Start | 1 February | 1 March |
| --- | ---: | ---: | ---: |
| Company's cash, original | 1,100,000.000 | 1,101,415.375 | 1,100,334.250 |
| engine | 1,100,000.000 | 1,101,415.417 | 1,100,334.372 |
| Player's cash, original | −10,000 | −9,220 | −8,184 |
| engine | −10,000 | −9,220 | −8,184 |
| Companies, trains, stations: original | 3, 0, 0 | 3, 0, 0 | 3, 0, 0 |
| engine | 1, 0, 0 | 1, 0, 0 | 1, 0, 0 |

Before [#523](https://github.com/diegoami/rt3engine/issues/523), a rival founded a company
with two stations and two trains by 1 February under all three seeds. In the repeated new-game
comparison, the chairman keeps his wait and the train and station counts agree at both month
ends. The engine's company count still omits the two wound-up companies, which the original
counts. The 1 March building count for seed 8 moved from 528 to 527. The same-save comparison
and its row outcomes reproduce the previous record.

## What this says and does not

- The pass is of an idle company's monthly charges, two months, one save. It has no track, train, bond or loss, and says nothing of those.
- 102 fields that the save holds, decoded, have no counterpart in the trace: the other companies and chairmen, the prime rate, names, and counts of cities, events and cars.
  The artifact names them. The weather and the random state are in neither.
- Buildings are compared by place. The engine keeps what a building does and not which model it is.
- To compare the freight itself, a run has to begin with the save's own cells and buildings. That is a change to the engine, for its own issue.

## Repeat

```sh
. .cache/env.sh
python3 tools/fidelity-compare.py "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS"   # under a minute; boots no original
python3 tools/fidelity-compare-test.py                                                  # made-up inputs
```

`RT3_BASELINE_RUNS` names the folder of the original's private runs, which `tools/oracle/replay_save.py` makes. The derived
[comparison](fidelity-first-difference-105-v1.json) comes out again byte for byte. The command exits 0 when the comparison was made, whatever came of it,
and 1, with `incomplete` and the reasons, when a run is missing, did not begin as the input or did not end well, when the engine refuses or does not repeat itself, or when the grids do not fit.
32 changes made on purpose to it, each against its test, were all caught.
