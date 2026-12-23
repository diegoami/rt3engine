# What trains carry and are paid (v1)

2026-12-23 · [#381](https://github.com/diegoami/rt3engine/issues/381) · step 10b-3 of
the [capability matrix](../scenario-capability-matrix.md), second task. Implemented as
`engine::carriage` over the stations in `engine::freight`.

Claim level: **read from the executable, and checked against four saves of the
original with a train under way**. No original game was run for this record; the saves
are older and private. Addresses are the image's (base `0x00400000`), cells are the
freight model's of 4 × 4 terrain cells
([freight-movement-v1.md](freight-movement-v1.md)). What the engine chooses for itself
is under [Declared](#declared).

## In short

At a stop a train looks at every cargo the station has and at what a load is worth at
the **next** stop. It adds cars one at a time, each for the cargo that gains most, and
the goods leave the cells round the station. At the next stop each car is paid what its
load gained, less a little for the days on the way, and the goods join the cell there.

## Stations

**Cells.** A station sells from the cells whose middle is nearer than 1.25, 2 or 3 cells
for a small, medium or large one (`0x0047f320`). A small one counts from the middle of
the quarter of a cell it stands in, the others from the middle of their cell. That is
4 or 5 cells, 9, and 25. *Checked:* a saved medium station lists 9 and a large one 25.

**Price.** It buys and sells at the price of the cell it stands in (`0x0047e240`).

**Taking** (`0x0047e9a0`). Cells give in the order of their distance, by the way goods
take. A cell that gives, or could, has its price lifted to the station's less the loss
of that way (`0x0042c080`).

**Memory** (`0x0047eb90`). When a train stops, the station goes through its cars. Each
car in turn gets the best cargo of which half a load is left. Every cargo that would
have gained more than that one counts a load as *asked for*, at the next stop's price.
Better prices weigh three times:

```text
asked  = asked + loads
w      = loads × 3 if the price there is above the one remembered, else loads
worth  = (w × price there + asked × worth) / (asked + w)
```

Each month `asked` keeps 23/24 and `worth` 119/120 (`0x0047df70`), and both go when no
train has asked for 48 months. The station's cell uses them twice a month
(`0x0042cc50`): while its stock is under 1.5 times what is asked, its price moves
toward `worth` by `(3 − 2 × stock / asked) / 6` of the gap. A cargo nobody wants there
falls by only 7 to 14 % a year while it can be sold for more (`0x0042cbb0`). This is how a
line draws freight from beyond the station's reach.

**A slip, kept.** The loop that writes the memory counts the cargoes from 0 and its
arrays from 1, so it asks whether anything happened to the cargo *before* in the list
and then notes this one. *Checked:* in a save seven cargoes should have been noted and
the two are there that this rule gives.

**Ceiling** (`0x0042cb30`, `0x0042c110`). For 24 months after a train took a cargo
from it, a station's price is no higher than where the cargo went, but never held
below $4,000.

## Loading

`0x004ac6d0`, for a train on automatic management.

- **Cars:** at most 8, or the maximum set for the stop. A car holds **one load**.
- **Which cargo** (`0x0047f910`): of all with half a load or more, the largest
  `(price there − price here) × min(loads, 1)`, if above **$1,500**. Among equals the
  first by name. With none, the train leaves with what it has, unless a minimum is set
  (0 by default).
- **Filling** (`0x0041bb40`): a car under one load is topped up while the train stands.
- **Time:** 8,064 minutes for the first car and 3,456 for each more, a day having
  1,440; times a factor that is 1 until 1850 and falls to 0.33 in 2000 (`0x00434130`).
- Every car is taken off at every stop and put on again, so a train's cars follow its
  cargo.

## What a delivery pays

It is settled when the car is **loaded**, from the prices of that moment:

```text
value  = (price there × loads − cost here) × difficulty × terms here × terms there
paid   = value × kept
```

| Difficulty (`0x005f3c98`) | Easy | Normal | Hard | Expert |
|---|---:|---:|---:|---:|
| | 1.37 | 1.13 | 1.03 | 0.93 |

Another table, 1.12 to 1.30, serves computer players, who alone lie on that side of the
blend at `+0xd31` of the company.

**Terms** (`0x00420350`) follow the years since the town's first station: 1.15, 1.15,
1.10, 1.05, then 1 for three years, and down by about 0.7 % a year to 0.90. In open
country the difference from 1 is halved.

**Kept** (`0x0041bee0`) falls each day by the cargo's factor × 1.1 / 336: 0.03 % for
coal, 0.1 % for meat. A train standing at a station loses half of that. There is no
separate reward for speed or distance.

**On arrival** (`0x004adf30`, `0x0041cbc0`, `0x004abf00`) each car is paid, its loads
join the stock of the station's cell, and it counts for the company, the game and both
territories. A share goes to the owners of other companies' track. Unloading takes
`(3 + 4 × loads) × 1,152` minutes times 0.75 to 1.25.

## Checks against saves

| What the save has | The rule gives |
|---|---|
| A car of meat, just loaded where it is $282,480 for a place at $298,640: value **24,149.908** | 16,160 × 1.13 × 1.15 × 1.15 = 24,149.91 |
| A car of goods, $302,064 to $316,000: **20,826.307** | 20,826.31 |
| Part kept after a day at the station: meat **0.9995089**, goods **0.9998363** | the same |
| First memory of livestock at $180,000 there: **1.0 at $135,000** | 1 load, ¾ of the price |
| A month later: 3.83 at $29,143 has become **3.67 at $28,900** | 3.67, $28,900 |

The first four are of one game on the normal level, a day old. Unit tests hold the
figures.

**The guide.** Meat is $282K at Lowell and $311K at Boston, and a full car between them
showed $43K. On *Easy* with new stations $29K of difference pays $52K. $43K is a
difference of $24K, which the prices can have come to in the thirteen minutes of video
between the two. The manual's own figures (the difference of the prices, up to 15 %
more for new stations, 10 % less after twenty years) fit the tables.

## Trains run at their own speed

Four saves of one trip give the distance covered between known times at known speeds:
0.0000416 terrain cells a minute for each mile an hour, the same within 1 % in three
stretches. At a *Planet*'s 25 mph that is 3,860 units a month. The engine's
[declared speed](movement-v1.md) is 360, **a tenth of it**: a return trip between near
towns took one to two years.

Since goods are paid by the load and not by the mile, a train that slow earns next to
nothing. A game with freight therefore runs each train up to its locomotive's top speed
(the first number of its `.lco`). It gathers and loses speed as before, 2 units a tick a
tick; the saves show 2.5 to 2.9. Weight and slopes do not slow it (declared).

## In a session

`boot.freight: 1` in new games of maps judged by their own rules. *Go West!* keeps its
fares until the owner decides. A game without the field replays as it did, and the
digests of three older kinds are pinned.

- **Clock.** Both clocks have the same months. After `n` ticks the model has run
  `n × 112 / ticks a month` quarter-days, rounded down.
- **Order.** Goods are loaded as the train arrives and topped up as it leaves, paid and
  put down as it arrives, at every stop of its schedule.
- **Books.** Each stop's pay is revenue at once. The trip's running costs come when it
  ends, with a receipt that lists loads and dollars by cargo.
- **Rules** of version 3 know the loads hauled by the company and in the game, of one
  cargo or of all, this year and since the start, in whole loads; and how many cities
  are connected (`0x00422850`).
- **Digest.** The model goes in by a hash of its binary state, taken only with a digest:
  30 to 60 ms on a large map.

## How it earns

The first trip of a train of 4 cars, a *Planet*, in games of seed 7:

| Line | A round trip | Loads | Pays | At the old fare |
|---|---:|---:|---:|---:|
| Lifford to Coleraine, *Ireland* | 6.6 months | 3 | $165K | $851K |
| St. Louis to Springfield, *Germantown* | 7.5 months | 5 | $158K | $1,096K |
| New Orleans to Baton Rouge, *Louisiana* | 6.2 months | 6 | $93K | $751K |

Over thirty years a load brings $10K to $55K on average, by the line, and a line that is
well chosen earns $4M to $9M. A badly chosen one earns little more than its upkeep. The old
fare of $20 a unit and car paid five to eight times as much for a trip, which took nearly
five times as long.

## Speed of the program

A saved game is played again from its start when it is opened, so the freight of all its
years is worked out again. The cells were rewritten for this: eight cargoes at a time
in loops that the compiler turns into vector instructions, the random numbers drawn
ahead, and the cargoes shared out between threads. The results are the same to the
bit: the state after five years equals the earlier version's on all 40 maps that load, and
the pinned digest and the comparison with the saves did not change.

Release build, cloud session of 4 virtual cores at 2.1 GHz:

| Map | Three years before the opening | 30 years | 30 years before this change | A tick, mean and worst |
|---|---:|---:|---:|---:|
| *Germantown* | 0.74 s | 3.7 s (6.3 on one core) | 19 s | 0.8, 1.4 ms |
| *Italy* | 0.40 s | 2.1 s (3.5) | 9 s | 0.4, 0.6 ms |
| *Russia* | 0.92 s | 4.4 s | not measured | 0.7, 1.4 ms |

Reading the map adds 0.15 s. So thirty years of *Germantown* open in about 5 seconds
there. Storing the freight in the checkpoint was not needed; it would take about 5 MB for
the largest maps.

## Missing

- **Passengers, mail and troops are not carried.** Each goes to a place of its own: the
  original keeps groups of them at stations with a destination, a time and a fare, finds
  their way over the network and has hotels and post offices work on them
  (`0x0047e690`, `0x004676a0`, `0x00467a10`). Rules that count one of them stay
  unanswered. A rule that counts all loads gets the freight alone, which is less than
  the original would count.
- Load-miles and speeds, and the medals that ask for them. Loads by territory came with
  [territory-rules-v1.md](territory-rules-v1.md).
- Settings for a stop's cargo and its least and most cars; fuel, breakdowns and service
  towers; the share of other companies' track.
- What events do to prices and production.
- How long loading takes: a train stands for the time its schedule says, 5 ticks, under
  5 days, unless changed. The original takes 13 days for 4 cars.

## Declared

- **Easy's 1.37** in every game, as the start cash is Easy's too. There is no choice of
  level yet.
- Every station is small.
- The number of cars bought is the most a train carries; their kinds do not matter. The
  window's first train has 4 cars in a game with freight, the original's usual maximum.
- A trip that a new schedule ends loses its goods, unpaid. With one train a build does so
  too, and undoing it brings both back.
- Effects of the scenario and of events on prices, times and pay are 1.
- The original's 80-bit sums are done in 64 bits and stored in 32, as elsewhere.
- With one train, a route that does not end where it began starts again at its first stop.
  With several ([several-trains-v1.md](several-trains-v1.md)) the train runs back to it.

## Reproduce

```sh
export RT3_HOME=...           # the installation
cargo test -p engine --test carriage --test freight
cargo test -p engine --lib carriage freight
cargo test -p rt3ctl --test playthrough_loads
cargo test -p rt3play --test window_cargo
cargo run --release -p rt3ctl -- sim session init --map Ireland --months 400 --costs \
  --checkpoint game.json --log game.jsonl
```

`playthrough_loads` wins *Ireland* with 50 loads of clothing at the end of 1890, over a
save with goods aboard, loses it without, and wins *Louisiana*'s bronze with the $5M a
train earned. Breaking the prices, the pay, the count or the memory in the source makes
`carriage` fail.
