# Industry a company owns (v1)

2026-12-23 · [#393](https://github.com/diegoami/rt3engine/issues/393) · step 10b-5 of the
[capability matrix](../scenario-capability-matrix.md). Implemented as `engine::industry`,
`engine::session` (`session/industry.rs`) and `engine::freight` (`freight/books.rs`); in the
window as `rt3play::host` (`host/works.rs`).

Claim level: the rules are **read from the executable** (addresses of the image, base
`0x00400000`) and from its strings. Three are **corroborated** by files the original wrote
and by the *GermanTown* guide, as said at each. **No original game was run.** What an
industry makes is in [industry recipes](industry-recipes-v1.md), and the market it works in
in [freight movement](freight-movement-v1.md).

## The original's

### An industry's books

Every industry keeps ten years of revenue (object `+0x310`), of material (`+0x338`) and of
overhead (`+0x360`), whoever owns it (`0x004101e0`; the difference is `0x0040cac0`). The
rules of the overhead are in
[freight movement](freight-movement-v1.md#production); two things were added here: an
upgrade adds its cost to the fixed part, and the books are kept for mines and farms too,
whose overhead is about 70 % of what they sell.

**Corroborated.** The *British Isles* save made as the game opened holds the books of 1827
and 1828. The model with the save's buildings gives, for 118 industries over both years, the
same yearly profit: correlation 0.9992, off by a median of $29, and by $2,281 at 90 %.

| A building's mean, 1828 | Revenue: original, model | Material | Overhead |
| --- | --- | --- | --- |
| Textile Mill | $321,634, $319,577 | $122,448, $121,974 | $105,084, $104,690 |
| Tool and Die | $370,906, $369,611 | $80,845, $80,522 | $177,848, $177,377 |
| Meat Packing Plant | $958,875, $971,750 | $629,838, $633,545 | $147,862, $149,103 |
| Coal Mine | $136,857, $135,699 | none | $95,629, $95,185 |
| Dairy Farm | $401,166, $395,603 | none | $258,042, $255,570 |

### What one costs that stands

`0x0040d540`, shown by the Buy button and taken by the purchase (`0x004b74e0`,
`0x004269b0`):

```text
age    = this year − the year it was put up + 1
earned = mean of the last min(age, 5) years' profits, weighing 6, 5, 4, 3, 2
         (this year by its months that are over: ×12/m, and its weight × m/12) / 0.09
part   = min(age × 0.2, 1)
price  = part × earned + (1 − part) × cost       at least 0.7 × cost
```

`cost` is the type's base cost, with the upgrade's where it has one. The price is rounded
to $10,000 below $400,000, to $50,000 below $1,000,000 and else to $100,000. So one of five
years or more is sold at eleven times its yearly profit, and one that earns nothing at 70 %
of its cost.

**Corroborated.** *Tutorial 2* has the one industry a company owns in the original's files:
a grain farm of 1873. From its profits in its owner's ledger it was bought in November 1876,
and the rule gives $500,000; the ledger carries it at $500,000 (line 17).

### What a new one costs, and which may be built

- Its base cost and about an eighth more
  ([costs](industry-recipes-v1.md#costs)). **Corroborated** by the guide: a Textile Mill for
  $1,200K takes the cash from $1,342K to $142K.
- The list (`0x00509d80`) has the types that a company can build (`.bca` trailer 0: factories,
  never a mine, a farm, a port or a warehouse), that the scenario has (`+0x7ac`, from the
  collection behind tag `0x332e`) and whose first year has come (`0x00412510`).
- **A scenario can forbid it**: two of its special conditions (`RT3.lng` 2551 and 2552) are
  words of the scenario object, `+0x4abf` for building and `+0x4ac3` for buying. *Eastern
  China*, *Greenland Growing* and *War Effort* have both; no other map has either.
- **Where** (`0x004197e0`, `0x00415020`): not in water; in a territory the company has the
  rights in (from version 1.03 also to buy one, `0x004b74e0`); clear of track, stations and
  other buildings, by the squares of its footprint; and on ground that lies within 40 of the
  mean height under it, which is then levelled. A port also needs water and land about it.
- One too far from a station may be built; the original only warns (`RT3.lng` 668).
- A new one has its first run at once and asks for ten months of what it takes in.

### Profit, sale and upgrade

- **Paid with each run**: a quarter of the buildings on days 7, 14, 21 and 28, so each once a
  month (`0x00413580`, `0x004101e0`). Revenue less material and overhead goes to the owner's
  line 3, *Industry profits*, and to cash; a loss is taken. **Corroborated**: the farm's books
  in *Tutorial 2* give $7,064 this year and $31,221 last, and its owner's ledger has $7,064
  and $31,221 in line 3.
- It is **revenue** in the ledger's sums (`0x00429c70`: total revenue is lines 1 to 4), and an
  industry stands in the book value at what was paid for it (line 17, object `+0x27a`).
- **Sold for half** of what was paid, whatever it earns (`0x004b74e0`, `0x00426a10`). It leaves
  line 17 at its full value, and the other half is a loss in line 3 that takes no cash.
- **An upgrade** costs 65 % of the base cost, doubles what it makes and adds to line 17
  (`0x00426aa0`). An industry nobody owns upgrades itself; one that is owned does not.

  Its price is that part cut down to whole $5,000, $5,000 at the least, times what events do to the
  price of industry. It may leave the cash $500 under nothing. There is one upgrade, for good.
  *In a session* it is an order of its own that no older game has, so it needs no version.

### Upgraded on the map

Ten industries stand upgraded on the map of *War Effort* (`+0x246` of the building's record is not 0), and on no other map of the three installations. **Seen (2026-12-28, Track C):** a new game of it in the original 1.05, saved on its first day before the clock ran, has the word in the same ten records and in no other of 58 industries: *DairyProcessor*, *Meat Packing Plant*, *Munitions Factory*, *Oil Refinery*, *Port02*, *Port07*, *Steel Mill*, *Textile Mill*, *Warehouse01*, *Weapons Factory*. The word itself is another one in the save, so only whether it is 0 means something. One game, one map. The save is `weg-start.gms`, 11,936,396 bytes, sha256 `16336adab2d3fa057be8e172f1c5a81fe95de69d7d5af97ac5547f3f3568cef2`: private, not on Drive.

**Here** a new game of that map has them so, from the three years before it on, and names it as `boot.map_upgrades` 1. A game that was kept without goes on without. A game of any other map has no such entry and is as before.

### Closing

A town that shrinks takes away one of its buildings, never one that a company owns
(`0x00422be0`): of the industries the one that did worst in the last three full years, with a
part of chance. An owned industry stands until it is sold and that happens, or it is
bulldozed. A rival buys the best yield above 9 % once in some years (`0x004014b0`).

### What the maps' rules read

`CompanyIndustryProfit` (kinds 51 and 52, `0x0042e580`) is line 3 of the ledger, this year's
or since the founding: profits **less the losses of sales**. Revenue and profit of the
company (18 to 21) contain it.

## In a session

New games of maps judged by their own rules have `boot.industry: 1` and version 5 of the
rules' facts. *Go West!* (which keeps version 4) and every older game have none, refuse the
orders as `NoIndustry`, and replay to their digests.

| Order | In the log | Refused as |
| --- | --- | --- |
| `BuyIndustry {works}` | `{"buy-industry":{"works":41}}` | `UnknownIndustry`, `IndustryBuyingBarred`, `IndustryNotForSale`, `IndustryAlreadyOwned`, `IndustryNoRights`, `IndustryTooExpensive` |
| `BuildIndustry {kind, at, heading}` | `{"build-industry":{"at":[x,z],"heading":0.0,"kind":"Textile Mill"}}` | `IndustryBuildingBarred`, `UnknownIndustryType`, `IndustryNotOffered`, `IndustryNotYet`, `IndustryOutsideMap`, `IndustryInWater`, `IndustryNoRights`, `IndustryTooSteep`, `IndustryInTheWay`, `IndustryTooExpensive` |
| `SellIndustry {works}` | `{"sell-industry":{"works":41}}` | `UnknownIndustry`, `IndustryNotOwned` |
| `UpgradeIndustry {works}` (2026-12-27) | `{"upgrade-industry":{"works":41}}` | `UnknownIndustry`, `IndustryNotOwned`, `IndustryNoUpgrade`, `IndustryAlreadyUpgraded`, `IndustryTooExpensive` |

- `works` is the industry's place among the map's buildings: those of the map, those a new game
  draws, then those that are built. It does not change.
- **`RemoveLastBuild` does not take an industry back**, built or bought. As in the original it
  can only be sold, for half; so the window asks before it is paid.
- A built industry is a building of the freight model like any other, and stands in the way of
  track and stations.
- **Digest**: at the boot the types and the two bans; then what is owned and its value, the
  profits of this year and before, and the industries' books.

## In the window

- **Pointing** at an industry names it, what it makes and of what, whether it is yours or
  nobody's, what it earned last year and its price. A click opens a sheet with its last three
  years, and **Buy** or **Sell**, which asks once more with the cost and what is left.
- **Finding** what is for sale (#416, declared: how the original lists it is not known here): *Industry* in the
  objective's pane opens a list, what can be paid first and then by last year's earnings for the price.
  A row goes to the place and opens its sheet. On the map each has a coin over it, dim where it is too
  dear, green where it is yours. Where the scenario bars buying there is neither.
- **Upgrade** stands beside **Sell** on the sheet of one's own, and asks once more with the cost and what is left. Where it cannot be paid, the sheet says what it costs.
- **Building**: the station hammer, then the list button at the lower right of the six, which is
  where the original has it (the guide's chapter 6; `StationPlace` 27009). A row is chosen, the
  pointer shows the place, the dial turns it, a click asks, and *Build* pays.
- The map's industries are drawn with the installation's own models.
- The goal counts the industry profit a medal asks for.

## Declared

- **The effects of events were 1.** Since #397 new games multiply prices and output by them, as the original
  does (entry `0x3c` for industry; [scenario-effects-v1.md](scenario-effects-v1.md)).
- **A map's own industries give way to track and stations**, as the houses of the towns do: they
  stand where the engine's own drawing put them, not where the original's would. A *new industry*
  keeps clear of them.
- Its site is judged by a rectangle about its footprint, and the ground is not levelled where it
  is drawn.
- In a **sandbox** an industry costs nothing, brings nothing when it is sold, and pays its
  profits. The original's makes nothing at all in a sandbox (`0x004101e0`).
- The industries of a new game were put up three years before it opens. One that stands on the
  shipped map itself, a port as a rule, is taken for the same age.
- Buying and building by the scripted player are its own rules
  ([scenario-plays-v1.md](scenario-plays-v1.md#with-industry-393)).

## Not here yet

- Hotels, taverns, restaurants and post offices are here since 2026-12-28 ([hotels-v1.md](hotels-v1.md)).
- Towns whose size changes. Since #494 industries close and others come, but none that a company owns ([town-change-v1.md](town-change-v1.md#what-the-engine-has-of-it)). Rivals that buy ([what the original's do](rivals-building-v1.md#a-second-track-and-industry)).
- Events that destroy or confiscate industries. Those that build them or change their prices came with #397.
- The original's list of the company's industries (`RT3.lng` 1199).

## Checks

- `crates/engine/tests/industry.rs`, over authored ground: a purchase at the price of the books;
  profits from the day of the purchase, over a year's end; the sale; a factory that turns a
  mine's ore into tools; the footprint and the undo; every refusal; water and slopes; rights; a
  map's bans; a sandbox; replay, watched and unwatched, and a new start; an older game; and a
  medal for each period, unanswered by the version before.
- `crates/engine/src/freight/books.rs`: the price of the farm in *Tutorial 2*.
- `crates/rt3ctl/tests/playthrough_eastern_canada.rs`: the digests of *Germantown* as the version
  before made it, taken before anything was changed, and of the five older kinds.
- `crates/rt3play/tests/window_industry.rs`: all of the window's part by mouse at 800 × 600, and
  *Germantown* with the installation's art, a year of it, and the pair opened again.

```sh
cargo test -p engine --test industry && cargo test -p rt3play --test window_industry
cargo run --release -p rt3ctl --example freight_against_save -- \
  "$RT3_HOME" "$RT3_HOME/maps/British Isles.gmp" "$RT3_CONTROL_SAVE"      # the books
RT3_INDUSTRY_SHOTS=<a private directory> cargo test -p rt3play --test window_industry
```
