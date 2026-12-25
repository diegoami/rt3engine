# How often buildings come and go in the original's towns (v1)

For [#494](https://github.com/diegoami/rt3engine/issues/494), whose second line asks for a spread over
several runs. How the towns decide is traced elsewhere; this counts what the running game did.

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
