# What the computer's companies earn from passengers and mail (v1)

For Track A's finding ([rivals-building-v1.md](rivals-building-v1.md)): in new games of *Germantown* a computer's company earns some $70,000 from passengers and mail in 1851, and in the original's game `g1` the four together $34,783. **Which part of it is wrong?**
Read and compared, 2026-12-26. **No rule is changed.** Claim level: the original's side is *played* (saves of `g1` and `g2`, 1.05, *Normal*); the engine's side is one railway of one game.

## In short

**The rules are right. The lines differ.** On `g1`'s own railway the engine's companies earn what the original's do. So a new game's surplus comes from which lines the engine's rivals choose, and not from what a ride pays or how many travel.

## Why a train of the original so often carries nobody

Four reasons were set down before a save was looked at for it.

| | Reason | Found |
|---|---|---|
| A | The trains are told to take freight alone | **refuted**: every stop of all eight trains of `g1`, and of `g2`, is *any cargo*, four cars at most, in each of seven saves |
| B | **Hardly anybody wants to go that way** | **holds**: 0 to 5 groups wait at a station for the other end of the line, in each direction, in four saves from October 1850 to January 1853. A group is a fifth of a load, and a car needs three of one kind |
| C | Freight pays better, car by car | not told apart from B |
| D | The trains are too short | **refuted**: they mostly run with none to three of four cars |

Counted by the cells of the stations, the groups for the other end are the same number in every row as those that the save itself marks as served. In January 1851 2,332 groups wait on the map, and 18 of them where a line can take them.

## The same railway, four years

`g1` kept its 630 pieces, 17 stations and 8 trains from January 1851 to January 1855. The engine began from the save of January 1851, with 24 seeds, and its rivals were kept from laying track and buying trains in a scratch copy, by the two bars that a map can set.

| Passengers and mail, all four | Original | Engine, mean | Range of the seeds | Companies with nothing: original, engine |
|---|---:|---:|---:|---|
| 1851 | 34,783 | 51,348 | 0 to 101,089 | 3 of 4, 54 % |
| 1852 | 119,446 | 97,429 | 40,481 to 191,353 | 1 of 4, 30 % |
| 1853 | 94,015 | 102,633 | 28,337 to 177,187 | 1 of 4, 24 % |
| 1854 | 81,716 | 109,204 | 31,728 to 172,296 | 1 of 4, 23 % |
| **All** | **329,960** | **360,614** | 132,865 to 505,383 | |

+9 %, which says little beside such a spread. Freight on the same runs: $1,427,478 for the original's $1,577,204, -9 %.

## What it cannot say

- One railway of one game, and one game of the original against 24 of ours.
- **An imported game begins with nobody waiting,** where the save has 2,332 groups. That makes the engine's first year a little poor.
- What makes the engine's own lines better was not looked at: longer ways, larger towns at both ends, or larger stations. `g1`'s first lines are 39 to 72 terrain cells long and join a town with a smaller one.

## Do it again

```sh
cargo run --release -p rt3ctl --example express_of_rivals -- "$RT3_HOME" G1/month-12.gms 4 1 2 3
```

As it stands the rivals may build in it. For the table `Building::barred` and `Bars::trains` were set to true where `rt3-kit` reads them (`rivals.rs`). The trains' stops and cars were read with `rt3_kit::standing` and `rt3_kit::rail`.
The declaration was written before (SHA-256 `10c83ff3…`) and is this table's first two columns, with the guess that it would be B or C.
