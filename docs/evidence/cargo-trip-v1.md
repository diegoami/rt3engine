# One train's cargo, from its purchase to the month after its delivery (v1)

For [#440](https://github.com/diegoami/rt3engine/issues/440): what the running original does with one cargo and one
train, held against the rules that [train-cargo-v1.md](train-cargo-v1.md) reads from its program.

## Result

2026-12-25. Four runs of the original 1.05, none failed or made again, the installation unchanged after each. Figures and every save's row:
[cargo-trip-105-v1.json](cargo-trip-105-v1.json).

**Every rule held in both trips and in the watched one.** One was given as refuted for `a` at first, by a fault of the tool:
[below](#changed-after-run-a-was-read-before-b-and-w-were-played).

| | `a` | `b` |
|---|---|---|
| Loaded, while the game stood | 1 load of clothing; the nine cells went from 1.0924 loads to 0.0924 | the same |
| Price there and here | $187,376 and $179,040: a gain of $8,336; no other cargo had half a load | the same |
| Value | $12,457.527; by the rule $12,457.526 | the same |
| Left Bath, after the purchase | between 7,927 and 8,286 minutes; by the rule 8,064 | between 7,930 and 8,280 |
| Part kept | 33 days, 5 of them standing, each by the rule: 0.9802219 | the same |
| Paid | $12,211.141 by 7 February 00:06 | $12,211.141 between 12:00 and 18:01 on 6 February |
| Counted, and put down in the station's cell | 1 load, 1 load | the same |
| Stood at Gloucester | between 5,762 and 7,570 minutes; by the rule 6,048 to 10,080 | between 8,641 and 9,360 |
| Went back | empty | empty |

`w` shows the moment: at 15:40 on 6 February the freight revenue grows by $12,211.141 in one step, cash by the same, and no other line watched. Its car had
$12,457.527 × 0.9802219 = $12,211.141 in the morning.

**How much of a test this is.**

- `choice`, `cars`, `taking` and `value` fall while the game stands at its first minute. All three runs show the *same* event, once. Clothing was the
  only cargo with half a load at Bath, so neither the order among several nor the $1,500 floor is tested. At Gloucester too it was the only one, and
  worth $4,160 less at Bath: the empty way back fits the rule.
- `loading`, `keeping`, `pay` and `putting_down` had each run's own course. The trains' ways were alike all the same: `b` and `w` came in on the same afternoon.
- `pay` is no test in `a`. In `b` no midnight lies between the two saves, so one amount alone would hold; in `w` the same.
- `unloading` allows a wide range. The two stands, 4.0 to 5.3 days and 6.0 to 6.5, differ from one another, as a drawn length would.
- `putting_down` came to 1.0000 in both: the cell's own trade did nothing in those quarter days.

**The months' turns**, all lines that changed, in dollars:

| | 1 February: `a`, `b` | control | 1 March: `a` | `b` | control |
|---|---:|---:|---:|---:|---:|
| Track, station maintenance | −219.05, −833.33 | the same | the same | the same | the same |
| Overhead, salaries | −500.00, −833.33 | the same | the same | the same | the same |
| Interest | 2,088.50 | 2,114.69 | 2,116.55 | 2,116.58 | 2,114.01 |
| Train maintenance | −125.00 | none | −125.00 | −125.00 | none |
| Fuel | −111.60 | none | −69.75 | −62.00 | none |
| Cash, over all these | −533.81 | −271.02 | −2,963.92 | −2,956.13 | −2,771.70 |

The train's two lines are not a month's: they are charged on the 8th, 15th and 22nd too, $125 of maintenance each time and fuel by what it ran. On 1 March cash falls by $2,500 more than
the lines, in the control as well: as much as a quarter's dividend of $0.50 on the 20,000 shares, which no line here holds. The delivery itself is no part of the settlement: it was booked on arrival.

**On the way and over land.** In transit the load is in no cell: it left Bath's nine at the purchase and came to Gloucester's at the arrival. In the control Bath kept its clothing (1.20 loads on 6 February)
and Gloucester's own cell had 0.04. After the delivery that cell held about 1.04 loads until 17 February and 0.81 from the 18th: trade over land and use take it on.

## What an engine's run has to show beside this

The [paired engine report](cargo-trip-engine-v1.md) now records those observations from the
original pre-purchase saves.

No comparison with the engine is made or claimed. It needs a run that begins with the save's own cells, minute and level ([#488](https://github.com/diegoami/rt3engine/issues/488)), and then at the same moments:

- **at the purchase**: price of clothing in both stations' cells, the stock of the nine cells round each, and of every other cargo with half a load; the car's cargo, loads, cost and value;
- **the minutes** of leaving Bath, of coming in and of leaving Gloucester;
- **at each day's turn on the way**: the part kept, and whether the train stood;
- **at the arrival**: freight revenue, cash, loads hauled, the stock of the station's own cell, each before and after;
- **at each week's and month's charge**: the lines of the table above.

Known to differ before it is tried, all declared in [train-cargo-v1.md](train-cargo-v1.md#declared) or [train-movement-v1.md](train-movement-v1.md): the level is Easy's 1.37 where this start has Normal's 1.13, every station is small where these are medium,
unloading takes the mean time, and a month has 30 ticks where the original has 40,320 minutes.

## Do it again

```sh
python3 tools/cargo-trip.py stage trip > trip.txt        # or control, watch
python3 tools/oracle/play_stage.py vanilla-105 "$RT3_CONTROL_SAVE_105" trip.txt b
python3 tools/cargo-trip.py read RUNS/a RUNS/b --control RUNS/control --watch RUNS/w/watch-w-trip.json --check docs/evidence/cargo-trip-105-v1.json
```

The run's saves are left among the staged copy's and are moved to a folder of the run's name. `watch` needs the company and player in the copy's `config/watch.json`, as
`replay_save.py --watch` writes it. The saves are private. The synthetic trip of `tools/cargo-trip-test.py` needs no game.

## Declared before the runs

**The start.** The original 1.05, `RT3_CONTROL_SAVE_105`: *British Isles*, 1 January 1829, one company with $1,100,000 and no
railway. Level **Normal**, read from the save's settings (264 bytes behind the tag `0x3714`, `+0x7d` = 1): what a load gains is
paid × 1.13. Bath and Gloucester have their first station in the run, so each town's terms are 1.15. Both enter the value.

**The runs.** The railway is that of `tools/oracle/stages/railway-british-isles.txt`: one line from Bath to Gloucester, a medium
station on each end, one *Planet*. `tools/cargo-trip.py stage` writes the stage files.

- `a` and `b`, the pair: built and bought while the game stands on 1 January, saved before, between and after the steps. Then
  speed 1 to 3 March and a save each quarter of a day while the train loads, round the arrival and the unloading, and round both
  turns of a month; each day between.
- `control`: the same line and stations and the same saves, no train.
- `w`: as `a`, but unsaved from 6 February to 3 March, while the clock and the company's money are watched as fast as they can be read.

**Known before.** An earlier save of the same railway on 1 February has one car of clothing (cargo 8). Its figures fit the rules for
the choice's gain, the value and the keeping, and the first trip was seen to end about 10 February. So `value` and `keeping` are here
a repetition from another random course, not a first test. No save showed a loading, an arrival or an unloading as it happened.

**The rules, and what would refute each.** Every one is judged in each run by itself, from the two saves that enclose its moment. A moment that they do not
show is `not-seen`, which is no pass. If the clock ran between the two, `taking` and `value` are `not-seen` too.

| Rule | It says | Refuted if |
|---|---|---|
| `choice` | the car takes, of the cargoes with half a load or more in the station's nine cells, the one with the greatest `(price there − price here) × min(loads, 1)`, if above $1,500 | another one, or one at or below $1,500 |
| `cars` | a car for each load of such a cargo, and one for a rest of half a load or more, at most 8 | another number |
| `taking` | the nine cells lose what the car has | they differ by more than 0.0001 |
| `value` | `(price there × loads − cost) × 1.13 × 1.15 × 1.15` | more than $0.01 off |
| `loading` | the train leaves 8,064 minutes after its purchase, for one car | it stands yet in the first save after that, or runs in the last before |
| `keeping` | each day leaves `1 − 0.2 × 1.1 / 336` of the worth on the way, and half that loss while it stands | a day more than 2 in 10 million off |
| `pay` | value × part kept, by the day of arrival, all as freight revenue | more than $0.02 off |
| `loads` | the company's loads of the year grow by the car's | more than 0.0001 off |
| `putting_down` | the station's own cell gains the car's load | more than 0.1 off: the cell's own trade goes on within the quarter day |
| `unloading` | (3 + 4 × 1) × 1,152 minutes, a quarter more or less, and 8,064 more if a new car is loaded | the stand cannot have had such a length |
| `at_once` (`w`) | the pay comes in one step, and cash grows by the same | several steps, another line of the books with it, or another amount |

The month's settlement is given and not judged: what each line of the books took on across both turns, beside the control's. The
cargo's movement over land goes on under all this; the control shows how much, but it has another random course, so no difference of stock between
the runs is laid to the train beyond the quarter days named above.

**What these runs cannot test.** Express. Two cargoes aboard, or a car topped up. The $1,500 floor, unless a cargo with half
a load comes near it: the artifact lists the best three below. The other three levels, and the terms of older railways or in open country. A price at
one end that a train's memory has moved. The share of other companies' track. Other weights, slopes and engines.

**The engine.** No comparison is made here. What one would need is listed with the result.

### Changed after run `a` was read, before `b` and `w` were played

`a` came in between two saves a day apart. The tool took it that the day had turned before the arrival and gave `pay` as refuted: $12,211.141 paid, $12,207.143
figured. The rule as declared goes by the day of arrival, and $12,211.141 is value × the part kept in the save before. The two saves cannot
tell on which side of midnight it came in. Therefore:

- `pay` is now held against each number of turns of the day that lie between the two saves, on the way, none included. For `a` that is a judgement made
  after its figure was known, and no test. `b` and `w` test it.
- `b` is saved each quarter of a day from 5 February on, so that at most one turn lies between two saves, and in three of four cases none.
  `w` gives the minute.
