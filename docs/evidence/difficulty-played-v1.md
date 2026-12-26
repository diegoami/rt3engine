# Two levels other than *Normal*, played (v1)

For [#577](https://github.com/diegoami/rt3engine/issues/577). The levels' factors are read in Track B's `difficulty-v1.md` and a second time in [difficulty-second-reading-v1.md](difficulty-second-reading-v1.md): **one rule, two readings.** Both had saves of *Normal* alone. Here the original 1.05 plays on *Expert* and *Easy*.

## Declared before any of it was played

2026-12-26.

**`x3` and `x0`, a person's company.** The railway and the one delivery of [cargo-trip-v1.md](cargo-trip-v1.md) once more: the same start save, the same clicks, to 9 February 1829. In the start **one byte is changed, the level's**, to 3 (*Expert*) and to 0 (*Easy*). So these are authored starts, not games begun on that level. Beside them stand
runs `a` and `b` on *Normal*, which agree with one another in every figure below to the cent. By `tools/level-trip.py`; a figure that is off by more than is said refutes its factor.

| Figure | *Normal* | On *Expert* | On *Easy* | May be off by |
|---|---:|---:|---:|---:|
| Track in the books | $52,571 | × 1.1: 57,828 | × 0.9: 47,314 | 0.1 %, each piece is cut to a dollar |
| Two stations, the train | $200,000, $10,000 | the same | the same | nothing |
| The load's value | $12,457.527 | × 0.93 / 1.13: 10,252.65 | × 1.37 / 1.13: 15,103.37 | 0.0001 % |
| Upkeep of track, January | $219.05 | × 1.1 × 1.1: 265.05 | × 0.9 × 0.9: 177.43 | 0.1 % |
| Upkeep of stations, January | $833.33 | × 1.1: 916.67 | × 0.9: 750.00 | nothing |
| Overhead, salaries, January | $500, $833.33 | the same | the same | nothing |
| Upkeep of the train to 9 February | $625 | × 1.1: 687.50 | × 0.9: 562.50 | nothing |
| Fuel in January | $213.90 | × 1.1: 235.29 | × 0.9: 192.51 | 4 %, by what the train ran |
| Paid for the delivery | $12,211.141 | × 0.93 / 1.13: 10,049.88 | × 1.37 / 1.13: 14,804.66 | 0.2 %, by the days on the way |

**`y3`, computers' companies, in a real new game.** *Germantown*, as `g1` and `g2` ([rivals-observed-v1.md](rivals-observed-v1.md)), with *Expert* clicked in the setup and nothing else otherwise; twelve months.

- **The level** in its saves is 3. That tests the button and the byte.
- **Track:** a company that founds on a line `g1` or `g2` had pays 0.9 of what it cost there: *Saginaw* $694,741, *Indianapolis* $788,574, *Madison* $823,172, *Rochester* $707,249, *Toledo* to *Lansing* $1,033,684; to 0.1 %. Its stations and trains cost the same as there. A company on another line tells nothing of this. **If none founds on a known line, track is not tested.**
- **Upkeep** in each whole month: track and stations 5 % / 12 of what they stand at, × 0.9, to a dollar.
- **What a computer's load is worth,** × 1.30 where *Normal* has 1.19. No load has a partner here. The cars of the monthly saves whose load was just taken are reckoned by the prices of the save; prices move, so this is **told, not judged**, unless a train stands where it loaded in the hour of the save.
- **The person's company** has no railway here and tells nothing.

**What each settles:** `x3` and `x0` the person's row, all three factors, for two levels; `y3` the computers' row, track and upkeep, for one. **Not tested by either:** *Hard*; the computers' row on *Easy*; a company between the rows at these levels.

## What came of it

The same day; no run failed or was made again, and the installation was unchanged after each. **Everything that was declared holds,** on both levels and in both rows: [level-trip-105-v1.json](level-trip-105-v1.json), [level-rivals-105-v1.json](level-rivals-105-v1.json), the game by month in [rival-money-y3-105-v1.json](rival-money-y3-105-v1.json).

**A person's company**, `x3` and `x0`:

| Figure | *Expert*, foretold | seen | *Easy*, foretold | seen |
|---|---:|---:|---:|---:|
| Track in the books | $57,828 | 57,815 | $47,314 | 47,294 |
| Stations, train | 200,000, 10,000 | the same | 200,000, 10,000 | the same |
| The load's value | 10,252.655 | 10,252.655 | 15,103.374 | 15,103.374 |
| Upkeep of track, January | 265.05 | 264.99 | 177.43 | 177.35 |
| Upkeep of stations, January | 916.67 | 916.67 | 750.00 | 750.00 |
| Overhead, salaries, January | 500.00, 833.33 | the same | 500.00, 833.33 | the same |
| Upkeep of the train | 687.50 | 687.50 | 562.50 | 562.50 |
| Fuel in January | 235.29 | 235.29 | 192.51 | 192.51 |
| Paid for the delivery | 10,049.877 | 10,049.877 | 14,804.657 | 14,804.657 |

The track is off by $13 and $20 of what the whole sum gives, since each piece is cut to a dollar; its upkeep follows the books. Both trains ran as in `a` and `b`, so fuel and pay agree to the cent, more closely than was asked.

**Computers' companies**, `y3`, a new game with *Expert* clicked: its 13 saves have level 3. Four companies were founded, three of them on lines known from *Normal*:

| Line | Track on *Normal* | on *Expert* | By | Stations, trains |
|---|---:|---:|---:|---|
| *Saginaw* | $771,934 | $694,615 | 0.8998 | the same |
| *Madison* | $914,635 | $822,982 | 0.8998 | the same |
| *Indianapolis* | $876,193 | $788,424 | 0.8998 | the same |

The fourth took a line that `g1` and `g2` do not have. **All 54 monthly charges** for track and stations are 5 % / 12 × 0.9 to a dollar. As a check of the reader, `g2` held against *Expert*'s factors is refuted in all its 30 charges.

**What a computer's load is worth is settled too,** which the declaration had given up. A car loaded within half a day of the save, on a train that still stands there, was valued by the save's own prices. That was seen after the games were read, so it is a finding and no declared test; but the figure is not near the read one, it is the read one, in every such car (`tools/level-pay.py`, [level-pay-105-v1.json](level-pay-105-v1.json)):

| Game | Level | Cars | Factor |
|---|---|---:|---:|
| `g1`, `g2` | *Normal* | 19 | **1.190** in each |
| `y3` | *Expert* | 12 | **1.300** in each |

### What is settled by play, and what is still read alone

| | Easy | Normal | Hard | Expert |
|---|---|---|---|---|
| A person's: pay, upkeep and fuel, track | **played** | **played** | read | **played** |
| A computer's: pay | read | **played** | read | **played** |
| A computer's: upkeep of track and stations, price of track | read | **played** | read | **played** |

A computer's fuel and upkeep of trains go through the same routine as its track's (`0x00424100`) and were not set beside anything. A company between the rows (0.2 to 1) was seen on *Normal* alone, where only its pay would show it.
