# The engine beside the original: the first difference (v1)

2026-12-24 · [#438](https://github.com/diegoami/rt3engine/issues/438) (F2b of
[#434](https://github.com/diegoami/rt3engine/issues/434)). **Claim level: differential tooling, and one paired run over two month
boundaries.** The engine and the original 1.05 each ran from the same save, British Isles in January 1829, with no order given.
The original's side is [original-baseline-v1.md](original-baseline-v1.md). Nothing in the engine was changed.

## In short

- **They differ at the start, before any time passes.** The first declared difference is the **player's cash: −$10,000 in the save,
  $100,000 in the engine.** At the same moment the engine lacks the two companies that were wound up, has 33 buildings too many, and has a
  freight grid of its own.
- **The company's money agrees**, to 12 cents, over both boundaries: cash, interest, overhead and salaries, with the dividend in
  the cash. This is the first row of the [scoreboard](fidelity-scoreboard-v1.md) with a measured pass.
- **What follows for buildings and freight cannot be read off this run**: they did not begin alike.

## How the engine was given the save

**No command starts a game from it.** `rt3ctl sim boot --save` refuses it (*the save's track section yields no path*: it has no track), and
`sim session init` takes the installation's maps alone. So the example `fidelity_trace` reads the save **as a map**, from a scratch
folder that links to the installation and holds the save under `maps/`. It uses public functions only and goes the way of a new game with
costs. What the engine then does not take from the save is a finding and is not filled in.

| | |
| --- | --- |
| Input | `RT3_CONTROL_SAVE_105`, SHA-256 `e714873c94e00f62…`, for both |
| Original | three runs, a, b and c, vanilla-105, `accb099b…` |
| Engine | seeds 7 and 8, the first run twice to see that it repeats itself; release build of the commit that holds this page |
| Observed | the start, 1 February and 1 March 1829 |
| Orders | none |

## Declared before the comparison

Fields, units, tolerances and reasons are in `tools/fidelity-compare.py` and in the artifact, committed (`a6a4a3f`) before the comparison
was run. **They were not declared blind:** a throwaway trace had shown the money, the counts and the grid's totals first. So each
tolerance rests on how the original stores the value: $0.50 for cash (single precision steps by 12.5 cents near $1.1M, at most eight
bookings), a cent for a ledger line, $16 for a price, 1/1024 load for a demand, 0.001 load for a stock, $1 for the player's cash, a quarter of a day for the clock, none for
a count.

A value is a **mismatch** only where the original's three runs agree and the engine is outside the tolerance with both seeds. Where
the original does not agree with itself, a value beyond its runs is `outside-noise` and proves nothing: three runs do not bound it.

## The save itself

99 comparisons at three moments: 76 equal, 17 mismatches, 2 within the original's noise, 4 outside it.

| At the start | Original | Engine | |
| --- | ---: | ---: | --- |
| **Player's cash** | −$10,000 | $100,000 | mismatch, **the first** |
| Companies, those wound up included | 3 | 1 | mismatch |
| Buildings | 530 | 563 | mismatch: all 530 are at their places, and 33 more |
| Prices, of 419,840 | | | 87,687 mismatch with both seeds, 14,778 with one |
| Demands | | | 1,618 and 715 |
| Stocks | | | 4,349 and 1,241 |
| Date, state of the economy, the company's shares, share price, cash, dividend, every ledger line, trains, stations, track | | | equal |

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
has 530 to 534 and changes them, the engine keeps its 563.

## A new game beside it

A new *British Isles* of the engine is **another start**: its towns are drawn anew. It is compared in money and counts alone, and no row is judged by it.
The company's money is within the tolerance there too, and so is the player's cash.

One thing in it is worth a look in [#443](https://github.com/diegoami/rt3engine/issues/443): with both seeds a rival has founded a company, with two stations and two trains, by 1 February. In none of the
original's three runs had anyone by 1 March. Those runs began from a save and not from a new game, so this is a lead and no mismatch.

## What this says and does not

- The pass is of an idle company's monthly charges, two months, one save. It has no track, train, bond or loss, and says nothing of those.
- 102 fields that the save holds, decoded, have no counterpart in the trace: the other companies and chairmen, the prime rate, names, and counts of cities, events and cars.
  The artifact names them. The weather and the random state are in neither.
- Buildings are compared by place. The engine keeps what a building does and not which model it is.
- To compare the freight itself, a run has to begin with the save's own cells and buildings. That is a change to the engine, for its own issue.

## Repeat

```sh
. .cache/env.sh
python3 tools/fidelity-compare.py "$RT3_CONTROL_SAVE_105" --runs "$RT3_BASELINE_RUNS"   # half a minute; boots no original
python3 tools/fidelity-compare-test.py                                                  # made-up inputs
```

`RT3_BASELINE_RUNS` names the folder of the original's private runs, which `tools/oracle/replay_save.py` makes. The derived
[comparison](fidelity-first-difference-105-v1.json) comes out again byte for byte. The command exits 0 when the comparison was made, whatever came of it,
and 1, with `incomplete` and the reasons, when a run is missing, did not begin as the input or did not end well, when the engine refuses or does not repeat itself, or when the grids do not fit.
28 changes made on purpose to it, each against its test, were all caught.
