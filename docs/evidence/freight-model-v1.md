# The freight model (v1)

2026-12-23 · [#379](https://github.com/diegoami/rt3engine/issues/379) · step 10b-3
of the [capability matrix](../scenario-capability-matrix.md), first task.
Implemented as `engine::freight`; a map's side of it is read by
`rt3_kit::trade`, `cities`, `tiles` and `typed`.

Claim level: **the original's rules, read from the executable, and checked
against five saves of the original**. The rules are in
[freight movement](freight-movement-v1.md) and
[industry recipes](industry-recipes-v1.md). No original game was run for this
record; the saves are older and private.

**Games use it since #381**: every new game of a map judged by its own rules, that is all
but *Go West!*. Stations and trains are in [train-cargo-v1.md](train-cargo-v1.md). Older
games keep the [declared economy](economy-v1.md) alone.

## What it does

- Every cell of 4 × 4 terrain cells holds a price, a demand and a stock for each
  freight cargo. Twice a month a cell wastes stock, moves its prices and sends
  goods to the neighbour that pays best. Once a month a building makes and uses
  up cargo.
- A new game runs three years alone before it opens, with prices three times as
  fast and a look four cells away.
- `Freight::state` writes the whole state as text, floats by their bits.
  `Freight::resume` goes on from it, to the bit.
- `Freight::build` puts up a building during the game: a company's order does since #393
  ([industry-ownership-v1.md](industry-ownership-v1.md)). Every industry keeps its yearly books.
- `Freight::advance_quarters` runs any stretch in one call. It comes to the same as many
  short ones, to the bit, and is quicker.

## Where the buildings come from

**A shipped map stands almost empty.** *Go West!* holds one building, a port;
*Germantown* and *Texas Tea* hold none. A new game draws them (read,
`0x004235c0` to `0x00422ee0`), three years before it opens: the buildings of a
save made at the opening carry the year 1826 in *British Isles* and 1837 in *Go
West!* (measured).

A city record is a town or one of the regions that fill the land between. With
`d` the scenario's density (`+0xbe2`), `E` the economic state and `size` the
town's (`+0x25e`), the buildings, each counted by its `.bty` size word, are

| Class | Town | Region |
|---|---|---|
| industry | `size / 100 × 5 × d` × 0.8 to 0.92 by the town's size | `size / 100 × 0.02 × d` × its coarse cells of land |
| municipal | the same × 0.9 × 0.7 to 1.3 | none |
| houses | the same × 4 × 1.0 to 1.15 | half as many as industries |

times a factor of `E`, 1 in a normal year. A town's size first varies by up to
22 %. An industry is drawn from the town's own list, with the chance the list
gives; the scenario must have it (the list behind tag `0x332e`) and its first
year must have come. A town takes at most 2 to 4 of a kind.

**Ports and warehouses are read, none is missing.** The scenario object holds
twelve recipes from `+0x1024`, `0x4e1` bytes each (file byte 974 + that offset),
with the capacity at `+0x13d4`. `Port03` and `Warehouse03` both follow slot 3. All
40 shipped maps of version 9701 load, and nothing in them is left unread by the
model (`Loaded::missing` is empty).

A cargo is on the map when an industry the scenario has, or the port or warehouse
of one of its towns, makes it (`0x0041eac0`).

## Against the original

**A save holds the original's own prices.** The tile records behind tag `0x2f44`
are the freight cells. Three saves were made as the game opened, so they hold what
the original's three years left. `freight_against_save` puts the save's buildings on
the map, runs the model and compares each cell of land.

*British Isles*, January 1829, 520 buildings (`rt3engine-bi-18290101-202.gms`):

| Cargo | Price in the original, $K: 10 %, median, 90 % | Model | Median difference, of the base price | Demand | Stock |
|---|---|---|---:|---|---|
| Coal | 30, 53, 66 | 28, 53, 66 | 2 % | 7.3 / 7.4 | 101.2 / 101.2 |
| Iron | 5, 28, 52 | 5, 28, 52 | 0 % | 8.4 / 8.4 | 38.4 / 38.4 |
| Livestock | 2, 37, 124 | 2, 37, 124 | 0 % | 3.9 / 3.9 | 18.2 / 18.3 |
| Goods | 280, 303, 313 | 280, 303, 313 | 0 % | 25.9 / 25.8 | 3.9 / 3.9 |
| Milk | 167, 209, 225 | 162, 209, 225 | 0 % | 5.5 / 5.5 | 24.9 / 24.8 |
| Wool | 21, 42, 58 | 21, 42, 58 | 0 % | 38.1 / 38.1 | 45.7 / 45.7 |

The other ten cargoes, a second game of *British Isles* and a game of *Go West!*
(`Central west Pacific 1.gmc`, which is a save of that map) agree as well: the
median cell differs by 0 to 3 % of the base price, the correlation over the cells
is 0.94 to 1.00, and demand and stock agree within a few percent, or a fraction of
a load where there is little. Two further
games of *British Isles*, saved 1 and 40 days into play, agree too, so the slower
pace after the opening is checked as far as that. The cells' flags agree in all
16,384 cells of the two maps.

What is left differs because the draws do. The original's random stream is not
reproduced.

**The towns.** Over 20 seeds, against the original's own openings:

| | *British Isles*, model | Original (2 games) | *Go West!*, model | Original (1) |
|---|---:|---:|---:|---:|
| buildings | 509 to 553 | 520, 543 | 395 to 430 | 410 |
| houses | 345 to 386 | 367, 385 | 265 to 290 | 291 |
| industries | 122 to 132 | 118, 124 | 111 to 119 | **99** |
| municipal | 31 to 41 | 35, 34 | 16 to 25 | 20 |

*Go West!* gets about 15 % more industries than the original, most of it orchards
and grain farms. The likely reason is the ground the original refuses to large
farms, which is not modelled.

**The guides.** A player's screens show dollars in thousands a load, so `$114` is
$114,000. Every game draws its own towns, so a price at a place can only fall in the
range the seeds give.

**What the original's saves can show of that (2026-12-26,
[#616](https://github.com/diegoami/rt3engine/issues/616)):** the original draws an opening from
one number between 100 and 5,000, so a player gets one of 4,901. The project's own runs reached
the menu the same way each time and came to 314 or 1620: three of five new games of *British
Isles* have the same 513 buildings, the other two the same 520, and the runs of *Germantown* are
all of 314. **So many saves of new games here are one draw, and not several.** Counted by
`cargo run --release -p rt3-kit --example same_buildings -- <save>...`.

| Seen | Model, cells within 6 terrain cells of the town, 16 seeds | The *Go West!* save |
|---|---|---|
| Lowell, livestock $180 | 41 to 190; 180 in four seeds at the town itself | 107 to 114 |
| Lowell, iron $56 | 32 to 62 | 54 to 59 |
| Boston, iron $73 | 30 to 76; over 70 in one seed | 59 to 66 |
| Lowell, meat $282 | 277 to 322 | 317 to 322 |
| Boston, meat $311 | 306 to 322 | 316 to 322 |
| *Germantown*, livestock $114 at one place | median 112 to 123 over 6 seeds; 8 to 13 % of the land within $5K of it | none held |

The guide's own prices were read some time after the opening and with a railway,
so this is a check of scale and of the spread, not of the rule. The saves are
the check of the rule.

## The original's slips, kept

Each is copied as it computes, in a function of its own.

1. `wanted_pull`: three slopes of the price rule run backwards.
2. `margin_rate`: a factory runs up to 1.89 times its rate just below a margin of
   $50,000.
3. `far_look_distance` (found here): in the warm-up a look four cells away should
   be barred by a hard first step. The code reads past the cell's eight
   distances, into the stocks of its first three cargoes.
4. A power plant's earnings count the loads of its earlier recipes again.

A look four cells away also passes over what lies between. In the warm-up goods
therefore hop over water up to three cells wide without a port. After the
opening they do not.

## Declared

- **Random draws** come from the engine's SplitMix64. The original's days of a cell
  are reproduced, since they come from a fixed seed.
- **An opening** is the original's in new games since #616: the seed gives one of its 4,901 numbers, and
  towns and buildings are drawn from it as the original draws them ([new-game-openings-v1.md](new-game-openings-v1.md#in-the-engine)).
  Games kept before are drawn by the engine's own generator, and the next two points are of these and of
  the buildings that come in play.
- **Where a building fits:** its spot belongs to its town, it stands on a dry
  terrain cell, or for a port on a wet one with land within 3, and half a terrain
  cell from the next. The original also looks at slopes and footprints. The
  distances fit the 930 buildings of two original openings.
- **A direction** is drawn from a disc in place of a sine and cosine.
- **Effects are 1:** the scenario's percentages by cargo, territory and company
  (`0x00436590`), and with them what events do to prices and output. New games have what events do since
  #397 ([scenario-effects-v1.md](scenario-effects-v1.md)).
- **The economic state** stays what the map says in older games and in sandboxes. In new games with costs it
  changes in play, as in the original (#397).
- **After the opening** towns gain and lose buildings in new games since #494 ([town-change-v1.md](town-change-v1.md#what-the-engine-has-of-it)); a town's size stays. The ten months
  of demand for a building put up during the game are as read, not checked.
- **The start year** is the map record's third year word, as elsewhere in the
  engine.
- A terrain cell without a height counts as level with the sea. None is in the
  maps compared.

## Determinism

Cells and buildings are visited in index order. Cargoes do not touch each other in the
cells, so eight are worked out at a time and on several threads; the random numbers are
drawn beforehand, in the order of the cells and cargoes. The number of threads does not
change a bit. The arithmetic is
addition, subtraction, multiplication, division and one square root (when a farm is
placed), all fixed by IEEE 754. No power, sine or logarithm is taken, so Linux and
Windows agree. A pinned digest of an authored map checks it wherever the tests run.

## Runtime

The three years, release build, cloud session, 4 virtual cores. The cells were rewritten
for speed with #381; before is the version of #379 on one of them.

| Map | Cells | Buildings | Reading | Three years | Before |
|---|---:|---:|---:|---:|---:|
| *Germantown* | 20,736 | 1,045 | 0.15 s | 0.7 s | 2.1 s |
| *Texas Tea* | 18,432 | 816 | 0.14 s | 0.7 s | 2.4 s |
| *Russia* | 25,600 | 1,553 | 0.15 s | 0.9 s | 3.1 s |

Thirty years of play and the time a tick takes are in
[train-cargo-v1.md](train-cargo-v1.md#speed-of-the-program).

## Reproduce

```sh
export RT3_HOME=...           # the installation
export RT3_CONTROL_SAVE=...   # the British Isles save, optional
cargo test -p engine --test freight
cargo test -p rt3-kit trade
cargo run --release -p rt3ctl -- sim freight "Germantown" --months 12 --seed 1
cargo run --release -p rt3ctl --example freight_against_save -- \
  "$RT3_HOME" "$RT3_HOME/maps/British Isles.gmp" "$RT3_CONTROL_SAVE"
```

Without the variables the parts that need them skip. The authored tests cover the
distances of the record's table, a river against a ridge, a strait with and without
ports, the balance of stock, equal states from equal seeds and across a stop, and
the refusal of a state that does not fit. Breaking a constant or a rule in the source
makes them fail; the comparison with the save catches what the authored ground
does not, such as a wrong share of stock moved.
