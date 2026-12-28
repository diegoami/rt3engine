# The original's games behind the comparisons of 2026-12-26 and 27

The saves are private: nothing of them is in Git. **On 2026-12-27 they were not on Drive either, and stood in one temporary container:** 418 saves in 57 folders (since then one more, `weg`), 2.3 GB packed. This page says which there were, so that they can be made again.

## Beginnings

Made by hand in the running game of 1.05, on *Normal*, then saved. Each is one moment; everything below goes on from one of them.

| Folder | Map | What stands |
|---|---|---|
| `cc` | *Coast to Coast* | Philadelphia to New York: before, with the track (`built`), with a train of four cars (`bought`) |
| `ml` | *Coast to Coast* | Milk to Columbus: `built`, `bought` |
| `fw`, `fb` | *Coast to Coast* | the milk line after 36 months without its train, and after 54 with a new one |
| `sm` | *Spanish Mainline* | Albacete to Valencia: `start`, `built`, `bought` |
| `wl` | *Spanish Mainline* | Wool to Badajoz: `built`, `bought` |
| `ec` | *Eastern Canada* | its third month |
| `al` | *Crossing the Alps* | the first day; with two farms, a bond, a line and a train (`al-bought`, `alc-bought`) |
| `eca`, `po2`, `gr2`, `ja2` | *Eastern Canada*, *Poland*, *Greenland Growing*, *Japan Trembles* | the first day and up to 60 days later |
| `wt` | as `cc` and `wl` | the same with 2 as the least number of cars |
| `sp` | *Southern Pacific* | the first day |
| `weg` | *War Effort* | the first day (2026-12-28): the ten works that the map has upgraded are so in the new game, and no other |
| `wef`, `wefg`, `wefh`, `wefp` | *War Effort* | the first day with its goods; four loads of ammunition brought to *Norfolk*; the same trip with its times; and with cars allowed at the port |
| `wxcalm`, `wxstorm` | *Coast to Coast* | one train under way, in clear weather and in a storm |
| `inn` | *Germantown* | two hotels, taverns and restaurants at Madison, eleven months |
| `cab` | *Germantown* | a caboose and a dining car, told and put on |
| `elg` | *Germantown*, its date set to August 1910 | electric track: all of it, a drag along a line, and the undo |
| `stp` | *Germantown* | the player's train to another company's station and back with goods from there |
| `ruj` | *Germantown* | the player's train over the line of a company that is wound up |
| `ju` | *Crossing the Alps* | a station taken down with its track left, without it, and another station then |

## Games

Played on by `tools/oracle/play_on.py vanilla-105 NAME --save BEGINNING --from A --to B`, with a save at the end of each year or month.

| Names | From | Months | Saves | For |
|---|---|---|---|---|
| `ccb` to `ccl` (11), `cctwo` | `cc` | 1 to 24 | yearly, `cctwo` monthly | [the short line](income-of-a-line-v1.md) |
| `mla`, `mlb`, `mla3` | `ml` | 1 to 24, to 36 | yearly | the same page |
| `sma`, `smb`, `wla`, `wlb` | `sm`, `wl` | 1 to 24 | yearly | the same page |
| `fwa`; `fba`, `fbb` | `fw`; `fb` | 36 to 54; 54 to 78 | monthly | who waits without a train, and with one |
| `ece`, `ecf` | `ec` | 1 to 48, 48 to 120 | monthly, yearly | the economy and towns |
| `ala`, `ald`, `alf`, `alg` | `al` | 1 to 24 | yearly | [a win](a-win-in-the-original-v1.md) |
| `alh`, `ali` | `al` | 24 to 36 | monthly | its third year |
| `poy` | `po2` | 1 to 12 | yearly | overhead of *Poland* |
| `tr`, `ts` | `cctwo`, month 6 | days | every few days | how a train runs, loads and stands |
| `wucc`; `wuwl`, `wvwl`, `wxwl` | `wt` | 1 to 24 | monthly | [the least number of cars](least-cars-v1.md) |
| `spb` | `sp` | 1 to 48 | yearly | [other companies on a map where all track joins](build-bars-v1.md) |

The original draws its own random numbers, so a game made again is another one of the same kind and never the same.
