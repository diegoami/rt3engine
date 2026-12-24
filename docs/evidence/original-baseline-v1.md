# How far the original agrees with itself (v1)

2026-12-24 · [#437](https://github.com/diegoami/rt3engine/issues/437) (F2a of
[#434](https://github.com/diegoami/rt3engine/issues/434)). **Claim level: oracle reproducibility.** One save of the
original was loaded twice in the original, 1.05, in two working copies that share nothing, and left to itself over the
first two month boundaries. This page says what the two runs differ in. It says nothing of the engine: that is
[#438](https://github.com/diegoami/rt3engine/issues/438).

## In short

- **The start is exact.** The save opens paused at 1829-01-01 00:00. Saved again before the clock moved, every decoded
  field, every cell of the freight grid and every placed building is what it was in the input, in both runs.
- **The money of the company and the chairmen is the same in both runs**, to the last bit, at both boundaries.
- **Which buildings come and go is chance.** By 1 March two had come in one run; in the other three had come and one had
  gone. None is the same one.
- **The freight grid drifts apart slowly.** 0.9 % of the prices that are held differ at the first boundary, 2.3 % at the
  second, none by more than 4.3 %.
- **The save does not fix the chance.** The game's random state differs between the runs from the start.

So in a comparison with this save a cash that is a dollar off is a difference. A house more or less, or a price some percent off, is not
one by itself: the original does not agree with itself about it.

## The runs

| | |
| --- | --- |
| Input | `RT3_CONTROL_SAVE_105`: British Isles, January 1829, Great Republic with $1,100K, nothing built; 10,295,491 bytes, SHA-256 `e714873c94e00f62…` ([how it was made](research-runs-v1.md#one-start-saved-through-each-profiles-own-program)). The same file both times |
| Program | vanilla-105, `RT3.exe` `accb099b…`, content `77cbf4f1…`, recorded |
| Host | the project's cloud container, Ubuntu 24.04, Wine 9.0, Wine's own Direct3D 8, silent |
| Orders | none. The keys pressed are the speed's, Pause and quick save |
| Speed | 3 (*Normal*) to the last day of the month, 1 (*Very slow*) over the boundary, then paused |
| Settings | the installation's own, untouched, the same digests before both runs. The game rewrites two of its settings files in its copy |

Each run is `replay_save.py`: a new working directory, so a copy of the game and a Wine prefix of its own; *Single Player*,
*Load Scenario*, *Start*; a save at the start and at each boundary. Both ended with status 0 and every condition met.

| Observed, paused | Run A | Run B |
| --- | --- | --- |
| Start | 1829-01-01 00:00 | 1829-01-01 00:00 |
| First boundary | 1829-02-01 00:09 | 1829-02-01 00:01 |
| Second boundary | 1829-03-01 00:08 | 1829-03-01 00:00 |

**The clock is the game's own.** The driver reads its minute counter, its speed and its random state from the running
program's memory, and never writes there. The running scenario is behind the pointer at `0x006cec78`, the minutes at `+0x15` (as in
[the save's calendar](gmp-format-v1.md#scenario-calendar)), the speed at `+0x19`; the random state is at `0x0062431c`. The addresses are read off the 1.05
image and are used only for the executable with that digest. What the memory said when the game was paused is what
the save written then says; the comparison refuses a run where it is not.

**How near the boundary is near enough** was fixed before the runs were compared: in the same quarter of a day. The game's clock
(`0x0040ab50`) works through its time in quarters of a day, so two runs paused in one quarter have been through the same steps.

## What was compared

The fields, their units and tolerances are in `tools/oracle/baseline.py` (`DECLARED`) and in the artifact. They were
committed before the comparison was run (`d3b14cc`). The tolerance is **zero** for all but the minutes, since the difference is itself what is
measured. None of these is a tolerance for the engine.

### Stable

122 fields never moved in either run: names, ids, chairmen, shares, share prices, bonds, dividend rates, the other two companies
altogether, the state of the economy (2) and the prime rate (7 %), and the counts of companies, players, cities, events, stations,
cars, trains, track and track lines (the last five are 0). That they agree says little: nothing happened to them.

Seven moved, and alike:

| Field | Start | 1 February | 1 March |
| --- | ---: | ---: | ---: |
| Great Republic, cash and book value | $1,100,000.00 | $1,101,415.38 | $1,100,334.25 |
| interest, this year | 0 | 2,748.75 | 5,501.04 |
| overhead, this year | 0 | −500.00 | −1,000.00 |
| salaries, this year | 0 | −833.33 | −1,666.67 |
| George Hudson, cash | −$10,000 | −$9,220 | −$8,184 |
| Isambard Kingdom Brunel, cash | $150,000 | $150,375 | $150,750 |

These are the first figures of the original's month that were seen in a run and not worked out from a file. They bear out what
[money-and-shares-v1.md](money-and-shares-v1.md#the-companys-year) read in the program: overhead of $6,000 a year, a salary of $10,000, 3 % on cash at a prime rate of 7 %
(2,748.75 is a twelfth of 3 % of the cash *after* the overhead), and the dividend as March begins: the cash lacks $2,500.08 beside the
lines, and 20,000 shares at $0.50 a year pay $2,500 a quarter. The eight cents are not explained; the amounts are kept
in single precision on the way.

### Unstable

| Field | First differs | At 1 February, A and B | At 1 March, A and B |
| --- | --- | --- | --- |
| Buildings | 1 February | 530, 531 | 532, 532 |
| came since the start | | none; TudorHouse01, VictorianHouse08 | RetailSml, TudorHouse06; TudorHouse01, VictorianHouse04, VictorianHouse08 |
| went since the start | | none; VictorianHouse10 | none; VictorianHouse10 |
| Prices that differ, of 184,253 held | 1 February | 1,667, by $9,968 at most | 4,262, by $7,312 at most |
| Demands that differ, of 2,576 to 2,580 held | 1 February | 1,198, by 0.004 loads at most | 1,496, by 0.034 loads at most |
| Stocks that differ, of 4,213 to 4,351 held | 1 February | 200, by 0.10 loads at most | 745, by 0.20 loads at most |
| All stock together, loads | 1 February | 379.2708, 379.2692 | 387.3922, 387.3874 |

*Held* counts the pairs of a cell and a cargo where either run has a value. **Equal counts hide it:** both runs have 532 buildings on 1 March, and not the same ones.
A comparison by count alone would have called that stable.

The likely cause is the random state: a building that comes or goes is drawn, and it changes demand and price around it. That
the grid's differences come from the buildings alone was not shown. The grid's own draws are seeded alike each time
([freight-model-v1.md](freight-model-v1.md#declared)), which fits, and proves nothing.

### A difference of the file is not one of the game

Two saves of one unmoved, paused game are not the same bytes. Between the two starts 25,618 bytes differ in seven of the file's
sections, at places that look like addresses of the running program; between the input and either start the packed part at the end
differs too, by about three million bytes and by 8 in length. No decoded field differs in either. So **bytes are counted here and
not judged**. The artifact gives them by section, and for a section of one length also how many places differ that never differed
between saves of the unmoved start.

### Left out, and why

- **The rest of the records**: cities, events, terrain, and what no reader here names in a building, a company or a player. Their bytes are counted.
- **The weather**, which no reader names.
- **The random state** is in the run's log and in no field: the save does not name it.

What the save reader lacks for a comparison of these two months: the type of a placed building is in the markers alone, and the
reader's inventory (`rt3ctl save inspect`) gives no cell of the freight grid, no money and no building; they are read here from the records at their
documented places (`tools/oracle/save_state.py`). [#438](https://github.com/diegoami/rt3engine/issues/438) needs them from the reader itself.

### Held against a third run

One pair can agree by luck, so a third run C was made the same way and compared with each of the two. Both comparisons
are `measured`. **The same 122 fields never moved, the same seven moved, to the same values, and the same fields were unstable.**

| | A with B | A with C | B with C |
| --- | ---: | ---: | ---: |
| Prices that differ, 1 February | 1,667 | 1,748 | 1,492 |
| 1 March | 4,262 | 4,452 | 4,216 |
| Stocks that differ, 1 March | 745 | 691 | 714 |
| Buildings that came in both by 1 March | 0 | 0 | 0 |

In run C a church, a brewery, a dairy farm and a house had come by 1 March, 534 buildings in all. So what comes is **not only houses**: industry
does too, and takes part in the freight from then on. The engine keeps the buildings of the opening
([freight-model-v1.md](freight-model-v1.md#declared), *Not modelled*). The artifact holds the pair A and B alone.

## Repeat

```sh
. .cache/env.sh
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work review-tmp/baseline/a
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work review-tmp/baseline/b
python3 tools/oracle/baseline.py "$RT3_CONTROL_SAVE_105" review-tmp/baseline/a/vanilla-105 review-tmp/baseline/b/vanilla-105
python3 tools/original-baseline-test.py      # no game file
```

A run takes about four minutes, three of them the opening film, which a silent run does not show. Another pair gives other houses and prices; the
[artifact](original-baseline-105-v1.json) comes out again, byte for byte, from the saves of these two runs, which are private.

**What is no measurement says so.** The comparison is `measured` only when both runs met every condition, were given this input, ran the
same recorded program with the same stages and settings, left the installation as it was, were paused inside the quarter
at each boundary, and began alike, as each other and as the input. Else it is `incomplete` or `unequal-start`, with each reason, and
exits 1. A save that the reader refuses, such as one of 1.06, is refused before anything is staged. A missing Wine or a condition that does not come true ends the
driver with a status that is not 0. Fifty changes made on purpose to these tools, each against their tests, were all caught.

**The installation is unchanged.** The resolver read it the same after each run; and no file or folder of the 1,175 files had its inode
touched since the restore, runs included.

## Limits

- Three runs of one save on one host. A field that agreed in them can still differ in a fourth; the largest difference seen is no bound.
- Two months of a company that does nothing. It has no track, train, station, bond or cargo, so nothing is said of how stable those are.
- Speed 3 and 1. The game's step follows the time a picture takes; that another speed, or a faster machine, spreads the runs no further is not claimed.
- No rival acted: the two other companies are wound up, and no chairman founded one by March.
- 1.05 only. The driver knows no clock address for the community program, and the reader refuses its saves.
