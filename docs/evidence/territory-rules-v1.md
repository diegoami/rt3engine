# Who may build where, and loads by territory (v1)

2026-12-23 · [#385](https://github.com/diegoami/rt3engine/issues/385) · step 10b-4 of
the [capability matrix](../scenario-capability-matrix.md). Implemented as
`engine::territory`, with the session, `engine::carriage` and `engine::route`. The
records and the cells are in [territories-v1.md](territories-v1.md).

Claim level: the rules under *The original's* are **read from the executable**
(addresses of the image, base `0x00400000`) and from its own strings. **No original
game was run**, so none of this was compared in play.

## The original's

**Whose land a place is.** Two readings of the same cell:

- for **rights**, the territory it is *drawn as* (`0x0044e270`, `0x0044ade0`): a region
  with no border of its own is as open as the country round it;
- for **counting** and for **connections**, the cell's own (`0x0047f0e0`, `0x0047f170`).

**What is tested for rights.**

| What | Where | Address |
| --- | --- | --- |
| a station or another building | its own place, before and after it is moved to fit; not on water, nor in a sandbox | `0x004197e0` |
| track | the middle of every piece, some 33 units long. No exception for a sandbox | `0x0049d380`, `0x0048aa70` |
| the track tool before its first click | the point under the pointer | `0x0049b180` |
| the search for a way for track | a step from one territory to another needs the rights in both | `0x004a2640` |
| **a train's way** | every piece must be in a territory its own company has the rights in | `0x004a5280`, `0x004a5900` |

`RT3.lng` 739 says the last two together: no rights to lay track or run trains.

**Buying** (`0x004c56a0`, `0x004c6a00`). Offered in Company Detail, after a question,
for a territory that is restricted and not yet open to the company (`0x00426be0`); refused
when cash is less than the price. The price is the record's, times the effects of events,
to the nearest $1,000 (`0x004879f0`). Only cash changes, so the book value falls by the
price and the year's profit does not.

**By event** (`0x00431b20`, effect 3). The right is given or taken for the company and the
territory the event is tested for, if it is about both. A right taken so from an
unrestricted territory is not for sale.

**Counting** (`0x004abf00`). As a car is emptied on arrival its load and pay go once to the
territory of the train's last stop and once to that of the arrival, for the game and for
the company, of all cargo and of its own. An empty car counts nothing.

**Connections with a territory** (`0x004815d0`). A station that stands in the territory
tested and *another* one, in the second territory or serving the city, joined by track.
Rights play no part, nor do trains. A territory is not connected with itself.

## In a session

New games of maps judged by their own rules have `boot.territories: 1` and version 4 of the
rules' facts. *Go West!* and every older game build anywhere, and replay to their digests.

- **Refusals.** `NoRights` (track), `StationNoRights`, `TrainNoRights`: each has the
  territory, its name and its price, or none where it is not for sale.
- **Order.** `BuyAccess {territory}`, in the log
  `{"buy-access":{"territory":2}}`. Refused as `UnknownTerritory`, `HasAccess`,
  `NotForSale` or `AccessTooExpensive`; the command line says `AccessRefused`.
- **Route** keeps out of closed territories. Where there is no other way it takes the one
  that needs the rights, and the session refuses that by name.
- **Facts of version 4:** loads (of one cargo or all) and revenue to and from a territory,
  this year and since the start; `CompanyHasAccess`; `TerritoryToTerritory` and
  `TerritoryToCity`, by the company and by anyone.
- **Effects.** Of what events do beyond medals and variables, the right to a territory is
  the one that was applied here. The others, and the answers of choices, came with #397
  ([scenario-effects-v1.md](scenario-effects-v1.md)).
- **Digest.** The map's territories at the boot; the rights held, the counters, and the
  territory each train last stopped in.

## Declared

- **In a sandbox** the rights are still asked for and cost nothing. The original asks for
  them there too, but for track only.
- Effects of events on the price were 1; they are applied since #397.
- A station's own track is asked about like any other, piece by piece.
- A path is refused whole. The original lays it as far as the border.
- In games of before #397 an event's right holds once the moment it fired in is over, not for the next
  event of the same moment.
- **A right that only a choice would give back is not taken** in games of before #397. *Coast to Coast* closes three
  countries at the founding and opens them by its choices, which were not applied; it
  could not be won. *War Effort*'s three depots stayed open for the same reason. Now they are closed
  until the answer.
- A train that runs when an event closes a country runs on; new stops through it are
  refused. The original's train finds no way. No offered map does this in play.
- The company is the only one, so what anybody hauled is what it hauled.
- **The window's place for it.** Company Detail is not built. A refused build offers the
  rights on a strip over the tool's pane; the objective's pane has a *Rights* button with the
  list of all for sale. Both ask once more.
- **The border** is a pale line along the cells with its corners cut, on the ground, in the
  plan and on the radar, not drawn at sea. The original's shape and colour were not read.
- **Regions the goal asks about** (*USRA Port*, *Seattle*) are outlined and named too,
  although the map gives them no border: nothing else shows where they are.

## What can be won

[*What can be judged*](scenario-rules-v1.md#what-can-be-judged) has the list. New: every
medal of *Crossing the Alps*, *Eastern China*, *Japan Trembles*, *Pacific NW*, *Dutchlantis*
and *War Effort*; silver of *Texas Tea*; bronze of *Tex-Mex*. **Judged, not shown to be within
reach:** of these only *Texas Tea*'s coffee was hauled, its 30 loads from Monterrey in ten
years by one train of 8 cars.

**The British Isles.** An event at the founding gives every company every right. That
answers what [territories-v1.md](territories-v1.md) left open about the two saves.

## Checks

- `crates/engine/tests/territories.rs`, over authored ground: a load at home, one each way
  over the border, one carried on from a stop on the way, an empty train, a save on the way
  and a year's end; each refusal, a line that ends or only cuts a corner abroad, rights
  bought, a dollar short, not for sale, a sandbox; Route round a closed country and through
  it; every measure on both sides; events that give and take.
- `crates/rt3ctl/tests/playthrough_loads.rs`: *Texas Tea* from the installation. Monterrey is
  refused, the rights cost $1,000,000, its coffee counts, and what goes on from Laredo does
  not.
- `crates/rt3ctl/tests/playthrough_eastern_canada.rs`: digests of the version before, on
  *Texas Tea* with two trains into Mexico, and of the four older kinds.
- `crates/rt3play/tests/window_territories.rs`: all of the window's part by mouse at
  800 × 600. `other_scenarios.rs`: every offered scenario starts and says its goal and what
  to do next.

```sh
cargo test -p engine --test territories
cargo test -p rt3ctl --test playthrough_loads --test playthrough_eastern_canada
RT3_TERRITORY_SHOTS=<a private directory> cargo test -p rt3play --test window_territories
```

**Speed.** *Germantown*, thirty years with ten trains: runs in 5.2 s and opens in 6.6 s
(5.1 and 6.2 before, [several-trains-v1.md](several-trains-v1.md)).

## Missing

- Track pieces by territory and how many territories are connected came with #411
  ([speeds-and-lines-v1.md](speeds-and-lines-v1.md)).
- Other companies' rights, and the union of both at a takeover.
- Medals that hang on choices, on net worth or on industry.
- How long Route takes to find that there is no way was not measured for a closed country.
