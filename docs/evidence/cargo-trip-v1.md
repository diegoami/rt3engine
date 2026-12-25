# One train's cargo, from its purchase to the month after its delivery (v1)

For [#440](https://github.com/diegoami/rt3engine/issues/440): what the running original does with one cargo and one
train, held against the rules that [train-cargo-v1.md](train-cargo-v1.md) reads from its program.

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
