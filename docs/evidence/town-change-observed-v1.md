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
