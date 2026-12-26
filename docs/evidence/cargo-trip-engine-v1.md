# Bath to Gloucester in the engine and original

For [#440](https://github.com/diegoami/rt3engine/issues/440). The original trip,
quiet control and minute observations are in [cargo-trip-v1.md](cargo-trip-v1.md).

## Declared before the runs

Import the original `a-built.gms` and `b-built.gms` at the minute before buying the train.
Import `control-built.gms` the same way and leave it without a train. The three saves already
have the 33 pieces and two stations. Use seed 7. Buy a Planet and assign Bath and Gloucester
at tick zero, with the original's eight available car slots. Let the route continue past
delivery and the 1 March settlement. Sample every engine tick with no further orders.

| Check | What would refute agreement |
| --- | --- |
| Starting clock, stock and prices | A different saved minute or station cell, or a difference in the original's nine-cell stocks and prices outside 0.0001 load or $16 |
| Choice and loading | A different cargo or number of loads. At the paused purchase, the origin's nine cells must lose the car's load to within 0.0001 |
| Transit and delivery | A departure or arrival outside the original's observed range plus one engine tick. Compare kept value each day on the same part of the trip |
| Accounting | Freight revenue, loads, cash after other ledger lines, and the receiving cell disagree over the delivery tick. Use $0.02 and 0.0001 load for receipts and allow the original's 0.1-load cell tolerance |
| Quiet control | Any train, load carried, or freight revenue. Its cells are allowed to change through trade and production |

The engine advances by 1,344 game minutes per tick. Its Easy factor of 1.37 is already known to
differ from the original's Normal factor of 1.13. Compare observed dollars and report the factor's
contribution separately. The comparison will also report the loading and unloading intervals and
the ledgers across the two month boundaries, including fuel and upkeep. Missing in-transit or
sub-tick state is reported where it affects a conclusion. No gameplay or checkpoint rule changes
belong to this comparison.

## Result

Both engine starts agree with the original on the station cells, prices, initial stock and cash.
The engine loads the same **one clothing load**. Bath's nine cells lose 1.000000003 loads with
floating-point rounding. Gloucester gains exactly 1.0 load at delivery. The quiet control has
zero deliveries, with no change in Gloucester's cell over the engine's delivery tick. Bath's
stock still changes in the quiet control as its own trade and production continue.

| Stage | Original run `b` | Engine, both runs |
| --- | ---: | ---: |
| Bath at purchase | $179,040 and 1.0924 loads | $179,040 and 1.0924 loads |
| Gloucester at purchase | $187,376 and 0.1485 loads in the nine cells | $187,376 and 0.1485 loads |
| Loaded value | $12,457.527 | $15,103.373 |
| Left Bath, minutes after purchase | 7,930–8,280 | 12,096 |
| Arrival | 6 February, by 18:01 | 12 February, 04:48 |
| Paid | $12,211.141 | $14,761.089 |
| Kept portion at arrival | 0.9802219 | 0.9773372 |

The first difference is the loading value. The engine's 1.37 factor instead of 1.13 explains
$2,645.846 at purchase to rounding. On the original factor, the engine would value the load
at $12,457.527 and pay $12,175.205 at its own arrival. The remaining $35.936 in the normalized
receipt follows the smaller kept portion. The records contain the engine's projected running
value on every moving tick and the original's recorded kept values. They show no separate
engine cost-basis field once a car is loaded.

The engine's first-stop dwell combines 8,064 minutes for loading and 3,456 minutes for
unloading zero loads, then rounds to nine ticks. The original applies the first-load wait alone.
The engine then spends 44,352 game minutes on the way, about 4,000 more than run `b`.
Its 8,064-minute unloading stop is within the original windows with one tick of allowance.
The receipt and cash rise by exactly the same engine amount in tick 42. The cargo model counts
one owned clothing load. The finance record's loads counter remains at zero, even though its
freight revenue line is credited. [Follow-up #567](https://github.com/diegoami/rt3engine/issues/567)

| Change at the month boundary | Original `b` February / March | Engine February / March |
| --- | ---: | ---: |
| Train maintenance | −$125.00 / −$125.00 | −$500.00 / −$500.00 |
| Fuel | −$111.60 / −$62.00 | −$102.30 / −$38.75 |
| Interest | $2,088.50 / $2,116.58 | $2,088.02 / $2,122.63 |
| Cash | −$533.81 / −$2,956.13 | −$899.99 / −$3,301.83 |
| Cash, quiet control | −$271.02 / −$2,771.70 | −$271.02 / −$2,771.70 |

Both settle track and station maintenance, overhead and salary in the same amounts at those
boundaries. Original train maintenance is $125 per week. The engine posts $500 at the end of
the month. The [paired report](cargo-trip-engine-105-v1.json) retains the weekly fuel changes
and the stock, price, cargo, revenue and cash time series for both runs and the control.

## Again, with weekly bills

2026-12-26, for [#567](https://github.com/diegoami/rt3engine/issues/567): the same saves and orders in a game with `trains` 3
([several-trains-v1.md](several-trains-v1.md)). The report has these figures now; the tables above are those of the first run, of `trains` 2.

| Stage | Original run `b` | `trains` 2 | `trains` 3 |
| --- | ---: | ---: | ---: |
| Left Bath, minutes after purchase | 7,930–8,280 | 12,096 | **8,064** |
| On the way | about 40,300 | 44,352 | 44,352 |
| Arrival | 6 February, by 18:01 | 12 February, 04:48 | 9 February, 09:36 |
| Kept portion at arrival | 0.9802219 | 0.9773372 | 0.9782977 |
| Paid, at the original's level | $12,211.141 | $12,175.205 | $12,187.169 |
| Loads in the company's books | 1 | 0 | **1** |
| Train maintenance, each of eight weeks | −$125.00 | none, −$500 a month | **−$125.00** |
| Fuel, by week | 0, 37.20, 65.10, 111.60, 37.20, 0, 31.00, 62.00 | 0, 9.30, 55.80, 102.30, 65.10, 9.30, 7.75, 38.75 | 0, 27.90, 65.10, 120.90, 27.90, 0, 15.50, 54.25 |

**What was left then** (the way is [explained and mended since](#a-third-time-with-the-shorter-braking)):

- **The way takes a tenth longer**, 44,352 minutes for about 40,300. It is now the only cause of the late arrival, and with it of the smaller part kept ($23.97). Not explained. The train leaves at the
  same minute, so the two runs can be laid side by side from there: its speed each day against the original's saves.
- **Fuel** follows the way: over two months $311.55 for $344.10.
- **The level**, 1.37 for 1.13 ([difficulty-v1.md](difficulty-v1.md)).

## A third time, with the shorter braking

2026-12-26, for [#567](https://github.com/diegoami/rt3engine/issues/567): the same in a game with `trains` 4, whose trains brake over three pieces of track and not five, as the original's do ([one-way-timed-v1.md](one-way-timed-v1.md)).

| Stage | Original run `b` | `trains` 3 | `trains` 4 |
| --- | ---: | ---: | ---: |
| On the way, minutes | 40,164 to 40,516 | 44,352 | **40,320** |
| Arrival | 6 February, 12:00 to 18:01 | 9 February, 09:36 | **6 February, 14:24** |
| Kept portion at arrival | 0.9802219 | 0.9782977 | **0.9802218** |
| Paid, at the original's level | $12,211.141 | $12,187.169 | **$12,211.140** |
| Fuel, by week | 0, 37.20, 65.10, 111.60, 37.20, 0, 31.00, 62.00 | 0, 27.90, 65.10, 120.90, 27.90, 0, 15.50, 54.25 | 0, 27.90, 65.10, 120.90, 27.90, 0, **31.00, 69.75** |
| Fuel in all | $344.10 | $311.55 | $342.55 |

**What is left:** the level, 1.37 for 1.13 ([#577](https://github.com/diegoami/rt3engine/issues/577)), [below](#on-normal); and fuel by the week, 9.30 or 7.75 either way in four of the eight, by which piece falls in which week.

## On *Normal*

2026-12-26, for [#577](https://github.com/diegoami/rt3engine/issues/577): a game begun from a save has the save's level ([difficulty-v1.md](difficulty-v1.md#in-the-engine)). With `trains` 4 the report has these
figures now, and no sum in it is reckoned over to another level any more.

| Stage | Original run `b` | At 1.37 | On *Normal* |
| --- | ---: | ---: | ---: |
| The load's value as it is taken on | $12,457.527 | $15,103.373 | **$12,457.526** |
| Paid for the delivery | $12,211.141 | $14,804.656 | **$12,211.140** |

**What is left** is the fuel by the week, as above: eight of the report's nine rows pass, and `train-costs` does not.

## Repeat

The first run was of `c2f5846`, with a read-only observation of running cargo value.
The report records the SHA-256 of each private pre-purchase save and the initial and final
engine state. The original observations come from [its report](cargo-trip-105-v1.json).

```sh
python3 tools/cargo-trip-engine.py "$RT3_TRIP_RUNS" --home "$RT3_HOME" \
  --check docs/evidence/cargo-trip-engine-105-v1.json
python3 tools/cargo-trip-engine-test.py
```
