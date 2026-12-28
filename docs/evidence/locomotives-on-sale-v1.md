# The locomotives on sale, and the original's price of track (v1)

2026-12-23 · [#394](https://github.com/diegoami/rt3engine/issues/394). **Owner decision,
2026-12-23: "Use original numbers"**, to the question whether new games, except *Go West!*,
should use the original's track price and its locomotives by year
([scenario-plays-v1.md](scenario-plays-v1.md), *Declared numbers*).
Implemented in `engine::market` (what is on sale, what events do to prices), `engine::pieces`
(what track costs), `rt3_kit::locomotives`, `rt3_kit::trees` and the train window.

Claim level: the rules are **read from the executable**, the numbers from the installation's
files. The price of trees is **measured to the dollar** and that of a whole line within a few
percent against what shipped maps record. **No original game was run.** What the engine chooses for itself is
under [Declared](#declared).

## Which locomotive is on sale (the original)

`0x0041d550` decides it, for the purchase window, the computer's companies and the notice
alike. **There is no random shift, and no condition by territory or fuel supply.** In this order:

1. A setting of the player's game (`+0x180`) or the map's own flag (`+0x4c8c`) sells every type
   at any time. No shipped map has the flag.
2. An **event** that names the type decides alone: 1 sells it whatever the year, 0 takes it off
   (kept as −1, `0x004315d0`). Effects `0xfb` to `0x15f`.
3. An event can sell or take off **all steam, all diesel or all electric** types (effects
   454 to 456). To sell them reaches only types of a region the map allows whole, if it does so
   for any. The *Orca NX462* is left out of this.
4. Otherwise **the map must allow the type** (below).
5. **The years.** The `.car` record has a first and a last year. The type is sold **from June of
   the first year to the end of the last**; a year before 1830 counts as 1830. An
   unlimited type has the last year 9999.

| Where | What |
| --- | --- |
| `.car` at 258 and 264 | the first and last year (`0x0041d7c0` keeps them at `+0x105`, `+0x109`) |
| `.lco` at 34, 63, 75 | top speed, price, upkeep for a year |
| `.lco` at 67 | 0 steam, 1 diesel, 2 electric |
| `.lco` at 79, 80, 81 | of North America, of Europe, of the rest of the world |
| map, between the tags `0x3715` and `0x32dd` | the map's list: a display name (61 bytes) and whether it is allowed (u32); the first record of a name counts (`0x00435030`) |
| map, scenario record `+0x4c97` to `+0x4c99` | every type of North America, of Europe, of the world is allowed (`0x00461e00`) |

Many lists hold names of an earlier catalogue (*Planet*, *Big Boy*, *GG-1*), which fit no
type now. The original mends only one, *H10 2-8-2* with a space at its end (`0x00443a50`);
the engine does the same.

**The purchase window** (`Trainbuy.win`, from `0x00511500`) lists every type on sale, the
newest first. **Where none is**, it shows one that is not electric (`0x00461cd0`): the nearest by
its first year, 500 years further if that is still to come and 50 further if its last is over.

**A new one is told in June** of its first year (`0x0041e010`, called as June begins, at
`0x0040a590`), if it is on sale then.

**A bought train runs on.** The rule is asked for a purchase, for a computer's choice, for the
notice and for a new company's figures, never for a train that is there. Only the player replaces a
locomotive (`0x004aefb0`).

**The price** (`0x004619c0`) is the file's, times the effects on all engines, on its kind and on
the type.

### In the scenarios

What is on sale and can run here, at the start:

| Scenario | On sale |
| --- | --- |
| *East Coast, USA* 1830, *South East USA* 1835, *British Isles* 1829 | *Planet* |
| *Britain* 1840 | *Planet*, *Adler* |
| *Germantown* 1850, *Central Pacific* 1855 | *Norris*, *Baldwin* |
| *Ireland* 1865 | *Beuth*, *Crampton*, *Fairlie*, *Firefly* |
| *Louisiana* 1870 | *American*, *Consolidation*, *Norris* |
| *Texas Tea* 1888 | *American*, *Consolidation*, *Duke Class*, *Shay* |
| *Pacific NW* 1930 | *Atlantic*, *H10*, *Northern*, *Pacific*, *Shay* |
| *Italy* 1946 | *Class 01*, *Kriegslok*, *Mallard* |
| *Eastern China* 1953 | *Class 01*, *Class A1*, *H10*: an event of the founding takes diesels and electrics off |
| *South East Australia* 1950 | none: its list allows no type, and a choice at the founding gives all steam or all diesel ones (applied since #397; before, the window had the nearest, a *GP7*) |

## What track costs here

The formula is [track-laying-rules-v1.md](track-laying-rules-v1.md)'s, at the **Easy** level (0.9),
as the start cash and the pay for goods are Easy's.

| | |
| --- | --- |
| **exact** | the constants and powers, the order of the steps with whole dollars after each, the bridge's $5,000 and $20,000 a piece, $250 a tree, the level, the effects of events on all track, on grading and on bridges; for the rails, 4.5 over the highest ground at both edges and the middle of a piece and a quarter of the difference on top, lifted over what is between its ends, smoothed three times, never nearer than 1.5 |
| **adapted** | our track is a line without pieces: it is cut into equal ones of at most 33.3 units, and a grade is taken as over a whole piece |
| **left out** | the last two passes over the rails, which relieve peaks and bends; the state of the economy (counted as normal); $2,000 for a cell of the building grid, which no recorded piece shows; double and electric track, tunnels, overpasses, steel and stone |

So a unit costs **$31** on level ground and $7 more for each tree of its cell, and each unit of
height it climbs costs $370 to $460. The powers are worked out with square roots
alone, so that every machine comes to the same dollar.

**Bridges** are paid by the piece of deck, not by the unit of water as
[bridges-v1.md](bridges-v1.md) had it. That is the same for wide water, and a brook costs four pieces,
$18,000. **Ramps are banks of earth, and dear**, as in the original: the first piece below a deck
40 up costs $9,000, twice a piece of the deck.

### Trees

After the state words of [terrain-cell-state-v1.md](terrain-cell-state-v1.md) come three more arrays,
and then a flag for each block of 16 × 16 cells, column by column. A block has 84 bytes and a flag for
each part of 4 × 4 cells, a part 138 bytes; the trees of a cell, 0 to 6, are bits 4 to 6 of
the byte at 10 + 8 × (row + 4 × column) (`0x00553240`, `0x0056b490`, `0x0056b180`).

**All 876 paid pieces of single bridge, tunnel and overpass in the shipped maps cost their table
price plus exactly $250 for each tree of their cell**, 77 of them with trees.

### Against what the maps record

Whole runs of ten pieces and more of single track on the ground, laid again by the engine's
rule over the same line, at the level 1.0:

| Map | Pieces | Paid | Here | Paid over ours |
| --- | ---: | ---: | ---: | ---: |
| *East Coast, USA* | 475 | $1.545M | $1.532M | 1.01 |
| *Poland* | 1,380 | $3.291M | $3.217M | 1.02 |
| *Southern Pacific* | 1,812 | $5.488M | $5.306M | 1.03 |
| a save (`RT3_TRACK_SAVE`) | 61 | $110K | $109K | 1.00 |
| *Japan Trembles* | 736 | $2.877M | $2.652M | 1.08 |
| *Greenland Growing* | 4,018 | $14.454M | $12.908M | 1.12 |
| *War Effort*, electrified later | 4,342 | $16.562M | $13.659M | 1.21 |

The last had its wires at 1.5 times their price. No constant was fitted.

### Against lines laid in the running original

2026-12-27, asked because the first lines of recorded plays cost other sums when they were built again in the original. **The price is not what differs, the course is.**

*The same course by our rule.* Five lines that Track E laid by hand in the original 1.05, all on *Normal*, priced here over its own way points, without stations:

| Line | Paid in the original | Its course by our rule | Ratio | Our search between the same ends |
| --- | ---: | ---: | ---: | ---: |
| *Britain*, Guildford to Portsmouth | $192,467 | $189,021 | 1.02 | $192,977 |
| Guildford to London | $220,312 | $212,168 | 1.04 | $196,940 |
| Ayr to Glasgow | $250,929 | $253,914 | 0.99 | $182,067 |
| Portsmouth to Dorchester | $330,537 | $312,792 | 1.06 | $222,750 |
| *Crossing the Alps*, Bergamo to Milan, with a bridge | $282,331 | $281,329 | 1.00 | $274,067 |
| all | $1,276,576 | $1,249,224 | 1.02 | $1,068,807 |

*The same pieces.* Of four other lines that the original laid, 399 pieces of plain track, $1,520,217 were paid, and our rule gives $1,552,167: 0.98, and 0.89 to 1.02 by game.

So our price of track is neither kinder nor harder than the original's, to a few percent either way. What is cheaper here is the way that our search finds round hills: up to a third less than the few straight drags with which these lines were laid. *Corrected the same day:* this said that a player can lay such a way in the original too. Not wholly, see below.

**Declared before it is tried:** laid in the original over the recorded play's own way points, Ayr to Glasgow costs $150,000 to $169,000 (here $159,200) and Portsmouth to Dorchester $186,000 to $209,000 (here $197,424), without stations. More than that would mean that the original cannot lie as our search leads.

**What came of it: it cannot, and the prediction failed** (Track E, the original 1.05, the same evening). Ayr to Glasgow cost $175,256 at best, 10 % over the recorded sum, and one drag of our course was not laid. Portsmouth to Dorchester cost $191,612 to $203,230 and never reached its end: nothing was laid round our last bend. The price a piece stands. **The course ran through houses,** which stop track in the original and not yet here, see [track-laying-rules-v1.md](track-laying-rules-v1.md#the-route-and-its-curves).

**Tried again with a search that keeps off houses** (2026-12-28): it failed again, for another reason, see [track-laying-rules-v1.md](track-laying-rules-v1.md), *Two lines of ours laid in the original*.

**Correction to [track-laying-rules-v1.md](track-laying-rules-v1.md):** it gives flat single track as $30
a unit. That is a piece with its rail 3 over the ground. Rails are laid at 4.5, so a
new level piece costs $1,162, or $35 a unit ($31 on Easy).

## In a game

New games of maps judged by their own rules have `boot.market: 1`, sandboxes too. Absent, in *Go
West!* and in every older game, track is $70 a unit and every type is sold at any time; their digests are
pinned. The types, the map's permission and the trees are in the boot digest.

- `BuyTrain` is refused with `NotOnSale`, or `NoElectricTrack`.
- The books keep what a train and each line were **paid**, and `RemoveLastBuild` gives back that sum.
- **Beside industry** (#393): both are on in a new game. An industry's price takes the effects of events since #397.
- **Events** change what is on sale and what track, grading, bridges and locomotives cost,
  added up for the game and for the company and then multiplied (`0x00436590`,
  `0x00436710`). Those of a choice are applied since #397. *Eastern Canada* makes track 15 % dearer at each New Year from 1906.
- **Route** weighs each step by about its price in place of its grade, and takes the cheapest of
  the ways it finds. For the search a step's price is rough: rails are not smoothed, and a crossing is its
  decks alone. *St. Louis* to *Cleveland*, 38,247 units, takes 0.2 s, *Rome* to *Palermo* 0.4 s,
  *Beijing* to *Shanghai* 1.1 s; 0.2, 0.3 and 1.0 s without the original's prices.

**Since #413** new games have pull, slopes, acceleration, reliability, fuel and age by the original's rules
([train-movement-v1.md](train-movement-v1.md)), and the train a player is offered first is weighed by them. The next paragraph is of the games before.

**What a locomotive changes here is its price, its upkeep and its top speed.** Every train gathers
speed alike, 2 units a tick a tick, whatever its engine, cars and hill
([train-cargo-v1.md](train-cargo-v1.md)). So on a line under some 8,000 units no train is
quicker than a *Planet*, and the cheapest one to keep is the best. Power, acceleration, reliability, fuel,
passenger appeal and age are in the files. The appeal counts since #399
([express-v1.md](express-v1.md)); the others are **not modelled**.

## In the window

The train hammer lists the locomotives on sale with their prices where the original has its list,
the chosen one framed. A click shows price, upkeep and top speed; *Buy* buys that one. The
choice stays for the next train while the type is sold. A banner names a new one when it comes.
The Track tool shows a draft's price beside the pointer, and that is what is paid.

**Models.** Every one of the 66 types has its own, with its tender. The eight the original reads last
(*U1*, *GP 35*, *Class 460*, *Class P8*, *Class A1*, *Class QJ*, *242 A1*, *Zephyr*) are in
`rt3_Expansion.PK4`, which the view did not open before.

**A fault was mended: every locomotive ran backwards**, the *Planet* of *Go West!* too, with
its chimney at the tender. The front of a vehicle's model is the *lesser* end of its own axis: the chimneys and noses of the steam
engines and the cabs of the diesels are there. (*Class 500* has its cab there: it is a
cab-forward engine.) It is a matter of drawing alone, and no golden frame has such a model.

## Declared

- The locomotive a player is offered first: the one that costs least to own for each trip over 10,000
  units, its price spread over 20 years, among those the cash pays for.
- **Electric types are offered to a company that has a wire** ([electric-track-v1.md](electric-track-v1.md)). The original lists them always and
  says at the dispatch that the track has none. If nothing else is on sale, the nearest is offered.
- Effects that last for a time, and those on stations' cost, maintenance and speed, came with #397
  ([scenario-effects-v1.md](scenario-effects-v1.md)). Those on power are not applied.
- The *Consolidation*'s two length points are stored the other way round and are put in order.

## Checks

- `crates/engine/tests/market.rs`: the years and June, the map's list, events, prices, refusals, a train
  that outlives its type, save, replay and reset; track over level ground, slopes, trees and
  water, what is shown, paid, counted and given back; a route round a hill.
- `rt3_kit::locomotives`, `rt3_kit::trees`: authored files, all 40 maps, and the 876 pieces.
- `crates/rt3ctl/tests/playthrough_eastern_canada.rs`:
  `a_game_made_before_the_market_keeps_its_prices_and_its_digests`, with costs and as a sandbox;
  `several_trains_are_kept_in_the_pair_and_go_on_where_they_were` in a new game.
- `crates/rt3play/tests/window_market.rs`: all of the window's part by mouse at 800 × 600, and a model for
  every type.

```sh
cargo test -p engine --test market
cargo run --release -p engine --example track_prices -- "$RT3_HOME"/maps/*.gmp
cargo test -p rt3play --test window_market
sh tools/ghidra/headless.sh Decomp.java 0x0041d550 0x00461e00 0x00435030 0x0041e010 0x00461cd0 0x004619c0 0x004315d0
sh tools/ghidra/headless.sh Decomp.java 0x00496070 0x0048a020 0x0056b180 0x0056b490 0x00553240
```
