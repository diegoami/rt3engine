# Production, prices and freight without rail (v1)

Claim level: **read from the executable, statically**. Established 2026-12-23 for
[#363](https://github.com/diegoami/rt3engine/issues/363). The engine runs these
rules as `engine::freight`, and the cells of five original saves agree with them
([freight-model-v1.md](freight-model-v1.md), #379). Stations and trains were read next, with
#381: [train-cargo-v1.md](train-cargo-v1.md), which goes before what is said of them here.

Corrected the same day with #379: demand is counted before the shares of several
recipes, the far look of the warm-up, the height unit of the slope, and a factory's
overhead. A dated note marks each.

Addresses are the image's (base `0x00400000`). The formulas come from the
disassembly where the decompiler drops floating-point operands. Readings that
go beyond the code are marked **inferred**. The rules that say what a building
makes are in [industry recipes](industry-recipes-v1.md).

## In short

The map is a coarse grid. **Every cell holds a price, a demand and a stock for
every freight cargo.** Buildings add to and take from the stock of their own
cell only. Twice a month each cell

1. lets its stock waste a little and moves its price by stock against demand;
2. looks at its eight neighbours for the best price after the cost of getting
   there;
3. if one beats its own price, sends it 22 % of the stock and takes on that
   price less the cost.

There are no carts, boats or routes. A river or the sea is a cheap edge
between cells. The same rule carries demand outward as price and goods back
along the slope it makes.

## The grid

The map object (`0x0062c120`) holds the cells at `+0x2129`, `0x1d7` bytes each,
`+0x2145` across and `+0x2149` down (`0x00448470`). A cell covers **4 × 4
terrain cells**.

| Cell offset | Type | Content |
|---|---|---|
| `+0x00` | 53 × u16 | price, in units of $16, by cargo index |
| `+0x6a` | 53 × u16 | demand, in 1/1024 load |
| `+0xd4` | u16 | first station in the cell |
| `+0xd6` | u16 | first building in the cell |
| `+0xd8` | 7-byte set | cargoes a factory here takes in |
| `+0xdf` | 7-byte set | cargoes an industry here makes |
| `+0xe6` | u8 | 1 water, 2 river, 4 port here, 8 land here or next to it |
| `+0xf3` | 8 × u16 | cost of moving to each neighbour, from north clockwise |
| `+0x103` | 53 × f32 | stock, in loads |

The flags come from the [shore class](terrain-cell-state-v1.md) of the 16
terrain cells (`0x0042b050`): water when at least 8 are of class 1, 3, 4 or 5,
river when at least 2 are of class 2, 4 or 5.

`0x0042c960` is the price every other part of the game sees: `price × 16`
times two scenario percentages, one general and one for the cargo. A cell
starts at the cargo's base price (`.cty +24`). Passengers, mail and troops are
excluded from everything below: they have rules of their own ([express-v1.md](express-v1.md)).

## When it runs

A month has 28 days. The clock `0x0040ab50` steps in quarters of a day.

| What | Function | How often |
|---|---|---|
| cells | `0x00450030` → `0x0042d580` | A quarter-day covers every fourth cell, and of those the ones whose random number, 0 to 13, equals `day mod 14`. Each cell **twice a month**, 24 times a year |
| buildings | `0x00413580` → `0x004101e0` | On days 7, 14, 21 and 28, every fourth building. Each building **once a month** |

A new game first runs this clock alone for **three years**, or one under a
setting not identified (`0x00437b20`, flag `+0x46c38`). In that warm-up
prices move three times as fast and a cell also looks four cells away in each
direction. That is why a map opens with freight already in place.

The far look (corrected 2026-12-23) adds up the four distances on its way but
does not ask what lies between, only that both ends are land or both water. It means
to skip a way whose first step is out of reach, but reads that distance eight places
too far (`0x0042c2d8`), in the stocks of the cell's cargoes 0 to 3.

## Production

One monthly run of a building (`0x004101e0`). `size` is the `.bty` size word,
`u` is 2 when upgraded and otherwise 1. Prices are those of its cell.

`E` is the economic state (scenario `+0x2d`, 0 to 4; that it runs from
depression through normal, 2, to boom is inferred from the game's texts).

**Without inputs.** With `r` the price over the base price:

```text
made = loads × size × u / 12 × g(r) × [0.9, 0.95, 1, 1.05, 1.1][E]
g(r) = (r + 1) / 2                       r < 1
       1 + 0.15 × min(r − 1, 1)          r ≥ 1
```

**With inputs.** The runs a month start at

```text
runs = capacity / loads made × size × u / 12 × h(m) × [0.9 .. 1.1][E]
m    = (price made × loads made − cost of the inputs) / loads made
h(m) = 0.25                              m < 0
       m / 50,000 / 0.65 + 0.35          m < 50,000
       1                                 m ≥ 50,000
```

A negative margin skips the `E` factor. The recycling plant skips both.

`h` passes 1 at a margin of $21,125, reaches 1.89 just below $50,000 and falls
back to 1. The code at `0x00410fdd` divides by 0.65. A multiplication would
join the pieces smoothly, so this looks like a slip in the original
(inferred), but it is what runs. A factory can therefore pass the "maximum"
its window shows.

When `n > 1` such rules apply, each gets a share: the fraction of its inputs in
stock plus a quarter of its rate, times its margin over the mean margin
(clamped to 0.5 to 2), normalized. A rule short of inputs counts 0.2.

The runs are then cut to what the stock of the scarcest input allows. The
inputs leave the cell's stock and the output joins it.

**Only consuming.** With `r` as above:

```text
runs = size × u / 12 / k(r) × [0.84, 0.92, 1, 1.08, 1.16][E]
k(r) = (r + 1) / 2                       r < 1
       (r + 0.3) / 1.3                   1 ≤ r < 2
       (r − 1) × (r + 0.3) / 1.3         r ≥ 2
```

Two types soften `k` to `(k + 3.5) / 4.5` (nuclear) and `(k + 1.2) / 2.2`
(electric). They earn `(1.6 × cost of fuel + c × loads) / 2`, with `c`
$420,000 and $70,000.

**Demand.** Every input adds `runs × loads` to the cell's demand, taken before
stock limits it (`0x0042b140`) and, corrected 2026-12-23, before the shares above
(`0x00411007`, `0x0041130d`): a factory asks for the inputs of each of its recipes
in full. A new building adds ten months at once. The buildings a new game starts
with show no trace of that (measured in three saves; why is open). Each
cell update keeps 23/24 of the demand, so it settles near 12 months' worth:
**the demand figure is about the loads wanted in a year.**

**Overhead.** A fixed 0.25 % of the base cost a month, three times that for
the two power plants. An upgrade adds its own cost to the base.

A further part (`0x0041164a`, added 2026-12-23) follows the month's business. With
`V` the revenue less the inputs, and `B` and `C` the output and the inputs at base
prices:

```text
part = V × p × max(1 − C / B − 0.3, 0.1) / 0.5      at least 5,000 × loads of capacity a month
p    = 0.5 + 0.4 × (1 − q)               q < 1        q = V / (B − C)
       0.5 − 0.1 × (min(q, 2) − 1)       q ≥ 1
```

The first 0.5 is 0.6 for nuclear and 0.55 for electric plants.

**Factories upgrade themselves.** An unowned one keeps two scores, for profit
and for supply, each between −6 and 36. When both are above 18 and it holds ten
months of its inputs, it may upgrade, with a chance in the thousand of
`(sum − 36) / 36 × 41.67` a month. That the call this leads to is the upgrade is
inferred.

## Prices and waste

`0x0042ce00`, at each update of a cell and for each cargo.

**Waste.** The stock loses `w × factor / 24`, `factor` being `.cty +28`. `w` is
0.3 for the first five years of a game and then grows 0.02 a year to 0.6 at
year 20. A stock still above 3 loads loses it a second time, and above 6 a
third.

**Price where there is demand.** With `s` the stock over the demand:

| `s` | `f` |
|---|---|
| < 0.01 | 0.25 |
| < 1.35 | 0.09 + 0.17 × (1.35 − s) / 1.35 |
| < 2.7 | 0.09 × (2.7 − s) / 1.35 |
| < 4.05 | −0.04 × (4.05 − s) / 1.35 |
| < 6.75 | −0.04 − 0.12 × (6.75 − s) / 2.7 |
| < 10.8 | −0.16 − 0.24 × (10.8 − s) / 4.05 |
| more | −0.4 |

The last three sloping rows run backwards: at 4.05, for example, `f` jumps
from 0 to −0.16 and climbs back. They are given as the code computes them.

Then, with `P` the base price × [0.9, 0.95, 1, 1.05, 1.1][E] and `q` the price
over `P`:

- when `f > 0` and a factory here takes the cargo, `f × 1.8`, and `× 1.6` more
  when the demand is 2.5 loads or above;
- when `f > 0` and `q < 1`, `f × (1 + 1.5 × (1 − q))`;
- when `f < 0` and `q > 1`, `f × (q + 0.5) / 1.5`;
- when `f > 0` and `s > 0.001`, `f × 0.8`.

The price is multiplied by `1 + f / 24` and held between two multiples of `P`
set by the cargo's base price (`0x0041ede0`):

| Base price | Lowest | Highest |
|---|---:|---:|
| under $50,000 | 0.1 | 2.2 |
| under $125,000 | 0.2 | 2.0 |
| under $190,000 | 0.4 | 1.8 |
| from $190,000 | 0.5 | 1.6 |

A price above the highest is not cut at once. It may stand up to $10,000 over
it, rising $1,000 an update with no stock and falling $3,000 with some.

**Price where there is none.** It only falls, by `f / 24`, with
`t = min(stock, 5) / 5`:

| Cell | `f` |
|---|---|
| a station here can send the cargo for more | −0.07 − 0.07 t |
| an industry here makes it | −0.35 − 0.2 t |
| any other | −0.2 − 0.3 t |

## Movement

`0x0042c1b0`. For each cargo the cell compares its neighbours:

```text
loss = distance × (2.2 + 0.00001 × (1 + 1.24 × factor) × price)      dollars
gain = neighbour's price − loss − own price
```

`distance` is the edge's stored number. The neighbour with the largest positive
gain wins. Then (`0x0042bf80`):

- **22 %** of the stock moves there;
- only a quarter of that, if an industry here makes the cargo and less than
  0.601 load would remain;
- times 0.4, if the stock is below the cell's own demand;
- the cell's price becomes the neighbour's price less `loss`, **even with
  nothing to move**. That is how a demand is felt far away.

An edge is out of reach

- when one cell is water and the other is not, unless **one of the two holds
  a port**;
- when its distance exceeds a number drawn for the cell at each update, 1,000
  to 30,000 (above 27,000 counts as no limit). Cheap edges are always open and
  hard ones only sometimes.

A cell passes goods to one neighbour at a time, 24 times a year. Freight thus
moves about 24 cells a year at best (inferred), a cell being 4 terrain cells.

### The distance of an edge

`0x0044fb70` works it out from the terrain. The edge is walked in 4 steps of
one terrain cell between the cells' centres:

```text
step     = b × (slope² + 1.2) / 1.2      ( × 1.414 on a diagonal )
slope    = rise / 15                     ( / 1.414 on a diagonal; downhill / 3 )
distance = 336 × c × Σ (step + 0.8 where the ground, land or water,
                        differs from the ground at the start)      at most 65,000
```

| `b`, for each step | |
|---|---:|
| the start of the edge or this terrain cell is land | 0.4 |
| both are water | 0.09 |
| both are water, × 0.8 for each of the two cells that holds or touches land | 0.072, 0.0576 |

| `c`, for the edge | |
|---|---:|
| both cells have river | 0.4 |
| one has, and neither is water | 1.5 |
| one has, and one is water | 1 |
| neither has | 1.12 |

"Water" for a step is shore class 1 or 4 (`0x00534e50`).

Worked out for a straight edge, with the loss for a load of coal at $20,000:

| Edge | Distance | Loss |
|---|---:|---:|
| along a river | 215 | $520 |
| along a coast, by sea | 86 | $210 |
| open sea | 135 | $330 |
| flat land | 602 | $1,460 |
| into or out of a river | 806 | $1,950 |
| land climbing 15 a terrain cell | 1,103 | $2,680 |
| land climbing 30 | 2,609 | $6,330 |

So a river costs about a third of flat land and the sea a fifth or less. This
is what the manual states in chapter 10 and `RT3.lng` 3828 in the tutorial:
rivers and the sea carry most freight before the railroad, land carries it with
difficulty, mountains hold prices apart, ports are needed at sea and not on
rivers.

## Where the railroad joins in

Read only as far as it touches the cells.

- A station sells from the cells in its radius and at **its own cell's
  price** (`0x0047e240`, `0x0047e9a0`). Loading takes the stock out of those
  cells and lifts each one's price to at least the station's less the loss of
  getting there (`0x0042c080`).
- Goods delivered join the stock of the station's cell (`0x0041cbc0`), to go
  on by the rules above.
- A station remembers what each cargo could fetch where its trains go, and how
  many loads they could take (`0x0047eb90`). While the cell holds less than one
  and a half times those loads, its price climbs towards that figure, by up to
  half the gap at an update (`0x0042cc50`). This is how a line draws freight from
  beyond its radius, as `RT3.lng` 3830 says.
- The price of a cell with a station is held to the price where the cargo
  last went, for 24 months after, and never below $4,000 (`0x0042cb30`,
  `0x0042c110`; that the stored station is the destination is inferred).

## Checks

- **Stated:** cheapest where made, dearest where demanded and scarce (manual,
  chapter 10); a surplus with no way out keeps the price low (`RT3.lng` 3827).
  Both follow from the tables.
- **Seen:** freight marks along the river at St. Louis (the GermanTown guide)
  fit an edge that costs a third of land.
- **Measured (2026-12-23):** the cells are saved (`0x0042b4a0` writes them,
  `0x0042ae50` reads them), and five original saves hold the prices, demands and
  stocks these rules give ([freight-model-v1.md](freight-model-v1.md#against-the-original)).
  That covers the grid, the distances, waste, prices, movement and production from
  the warm-up to 40 days of play.
- **Not checked:** the rules for a building put up during the game, for
  states of the economy other than normal, and for upgrades, of which no save has
  one.

## Open

- Closed 2026-12-23: `rise` is the terrain height as stored (`0x00448aa0`), which
  the saves confirm, and a factory's overhead is set out above.
- Why the ten months of demand of a new building leave no trace at the opening.
- Closed 2026-12-23: how long a station keeps what its trains could earn, and the rules
  of its cells ([train-cargo-v1.md](train-cargo-v1.md)).
- The scenario's percentages by cargo, territory and company (`0x00436590`):
  where they are applied is read, how events set them is not.
- The meaning of shore classes 2 to 5 beyond the tests above.
- What the setting that shortens the warm-up is, and the switch
  (`0x006cec74 +0x148`) that stops all movement.

## Reproduce

The functions are named above. Decompile them with
`tools/ghidra/headless.sh` ([environment](../environment.md)) on the
installation's `RT3.exe`, and read the operands of the floating-point
constants, at `0x005c85xx` to `0x005c9dxx`, in the disassembly. The
decompiler shows several of the calls to the rounding helper `0x005a10d0`
without their argument. No original bytes are committed.
