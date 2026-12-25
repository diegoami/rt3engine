# How often buildings come and go in the original's towns (v1)

For [#494](https://github.com/diegoami/rt3engine/issues/494), whose second line asks for a spread over
several runs. How the towns decide is traced elsewhere; this counts what the running game did.

## Result

2026-12-25. Eleven runs, none failed or made again, the installation unchanged after each. The figures are in
[town-change-observed-105-v1.json](town-change-observed-105-v1.json), with every building that came or went.

**A quiet year of *British Isles* 1829**, from 530 buildings in 44 towns and 24 regions:

| | r1 | r2 | r3 | r4 | r5 | least | median | most | mean | sd |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| came | 8 | 12 | 12 | 10 | 13 | 8 | 12 | 13 | 11.0 | 2.0 |
| went | 4 | 5 | 2 | 5 | 6 | 2 | 5 | 6 | 4.4 | 1.5 |
| more at the end | 4 | 7 | 10 | 5 | 7 | 4 | 7 | 10 | 6.6 | 2.3 |
| houses came | 6 | 5 | 8 | 7 | 5 | 5 | 6 | 8 | 6.2 | 1.3 |
| houses went | 2 | 4 | 2 | 4 | 4 | 2 | 4 | 4 | 3.2 | 1.1 |

In one month 0 to 5 came and 0 to 3 went. No building took the spot of one that went between the same two saves. Churches came 0 to 2 a year, shops 0 to 2;
the rest are offices, industry, farms, a port and a warehouse. The spread is that of five runs from one save, map and year, and says nothing of others.

**Where the runs ended.** The months' saves are of the first minutes of each month. As 1830 begins the game opens its yearly ledger and stands. The
last save is made after that has been closed, between 08:30 and 08:37 on 1 January 1830.

**The speed.** At speed 1, 12 and 8 came, and 2 and 2 went. The declared intervals are 4.9 to 17.1 and −0.2 to 9.0: the rule holds. **It
is a weak test.** The intervals are wide, one reaches below nothing, and both slow years are at the sample's least for what went. If the
speed did nothing, 4 or fewer of the 26 that went would fall to the two slow years about one time in ten. So no shift is shown, and a modest one is not excluded.

**The further runs**, each by itself:

| | began | months | came | went |
|---|---|---:|---:|---:|
| `r1a` | end of `r1` | 1 | 3 | 0 |
| `r2a` | end of `r2` | 1 | 2 | 0 |
| `t1` | `RT3_TRACK_SAVE`, 515 buildings | 13 | 12 | 3 |
| `t2` | the same | 13 | 9 | 2 |

## Seen besides

Seen in the seven quiet years before it was declared to be told. `t1` and `t2` had not been read then, and show the same:

- **The density and the towns' sizes stand still within the year and change once, as the year begins.** The density goes from 0.938332 to 0.951468,
  a growth of 1.4 %, the same in all nine runs that saw the turn, and does not move in the month after.
- The sizes of the 44 towns together go from 1,979.36 to between 1,961.18 and 1,962.50 in the quiet years, 0.9 % down, and from 2,037.61 to 2,025.27 and 2,025.46 with
  the railway. Single towns go both ways, from 4.8 % down to 4.3 % up in `r1`. 35 to 37 of the 68 towns and regions change.

## Track A's rules on the same saves

[town-change-v1.md](town-change-v1.md) reads from the program how a town decides. Its rules for these runs, its engine step and its tool were committed before it
had any figure from here (`f600e78`, `75bfdef`, `d78a2bd`). **Track C ran its tool**, unchanged, at `0cece03`, on all eleven runs: the whole output is
[town-change-long-runs-105-v1.txt](town-change-long-runs-105-v1.txt), with the digest of every save. The tool names no rule refuted on the runs. Given two saves of 1830 with
`--density`, it names that rule refuted for both. What that means is for that page to say.

## Limits

- One map, one year and two starts, 1.05 alone. A building that comes and goes within a month is not seen.
- A save loaded again draws other random numbers: the runs are a sample of what follows from one start, not one course told five times.
- Whether a town with a railway changes more cannot be told: the two starts differ in more than the railway, and two runs give no spread.

## Do it again

```sh
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work RUNS/r1 --months 12 --lean     # r1 to r5
python3 tools/oracle/replay_save.py "$RT3_CONTROL_SAVE_105" --work RUNS/slow1 --months 12 --speed 1 --lean
python3 tools/oracle/replay_save.py RUNS/r1/vanilla-105/saves/month-12.gms --work AFTER/r1a --months 1 --lean
python3 tools/oracle/replay_save.py "$RT3_TRACK_SAVE" --work TRACK/t1 --months 13 --lean
python3 tools/town-change.py RUNS --also AFTER --also TRACK --check docs/evidence/town-change-observed-105-v1.json
```

New runs give other figures. The check is against the kept saves, which are private.

## Declared before the runs

- **The runs.** The original 1.05, `RT3_CONTROL_SAVE_105` (*British Isles*, January 1829, one company without a railway)
  loaded and left alone for twelve months, by `tools/oracle/replay_save.py --months 12`. Saved at the start and as each month
  begins. At least five at speed 3 up to each month's last day, `r1` to `r5`: the sample. Two more at speed 1 throughout, `slow1` and `slow2`.
- **A building** is its type, the slot of its town or region, and its place. Between two saves that follow each other
  it *came* if only the later has it and *went* if only the earlier. One that comes and goes within a month is not seen.
- **The figures**, for each run: came and went by month, in the year, by kind, by town, in regions; the count standing at each save; and
  the pairs of one gone and one come on the same spot, which count in both. Styles and sizes of houses, offices and shops are one kind each.
- **The spread**: every run's figure, and over the sample the least, median, most, mean and sample standard deviation.
- **The speed**: each slow run's came and went of the year have to lie in the 95 % prediction interval of the sample,
  mean ± t · sd · √(1 + 1/n). If one does not, the speed counts and the sample is given as speed 3's alone.
- **A run counts** if the driver met every condition, the installation is unchanged and every save has its month's date. One that fails
  is named here and made again under another name. No run is left out for its figures.

### Further runs, declared before their counts were read

- `r1a` and `r2a`: one month more from the saves that `r1` and `r2` ended with, after the ledger. A loaded save draws other random
  numbers than the run that made it would have, so they are a month after a year's turn, not the thirteenth month of `r1` and `r2`.
- `t1` and `t2`: `RT3_TRACK_SAVE`, a company with a railway in February 1829, thirteen months, saved as each month begins. The year turns
  within them.
- They are too few for a spread: each run's counts are given by themselves, none is averaged, and none enters the sample.
- For these and for the runs above, each save's **density** (the scenario's `+0xbde`) and the **sum of the towns' sizes** (`+0x25e`, without
  the regions) are given. For `r1` to `slow2` these two had been read before this was written; for `t1` and `t2` they had not.
