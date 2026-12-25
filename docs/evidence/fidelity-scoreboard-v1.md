# The fidelity scoreboard (v1)

2026-12-24 · [#436](https://github.com/diegoami/rt3engine/issues/436) (F1 of
[#434](https://github.com/diegoami/rt3engine/issues/434)). **Claim level: research inventory.** It says
what of the original's simulation is built in the engine and what of that is proven, as two separate things.
It proves nothing itself, and nothing in the engine changes with it.

**Four rows have been compared on the same input**, three by [#438](https://github.com/diegoami/rt3engine/issues/438)
([record](fidelity-first-difference-v1.md)) and one by [#439](https://github.com/diegoami/rt3engine/issues/439) ([record](clock-and-order-v1.md)): two pass, two do not. What is called *observed* below agrees with something the
original once wrote down, which is less than running both from one start.

## How to read it

| Implementation | |
| --- | --- |
| missing | nothing of it is there |
| partial | part of it is there; the row says what is not, or that the engine's own rule stands in |
| implemented | all that the row names is there; that it is right is the other column's to say |
| intentional divergence | the engine does it another way on purpose; the row says which |

| Evidence | |
| --- | --- |
| unknown | the original's rule was not found; a reference then leads to what is known |
| static | the rule was read in the program or its files, and no result of the original was set beside it |
| observed | the rule's results were set beside what the original wrote: a map, a save, a ledger. The fixture is named |
| differentially tested | the original and the engine ran from the same input, and declared fields were compared. The row then has a result |

A row has the level of the **weakest rule it cannot do without**: where one half was checked on saves and the other
only read, it says static. Its records say more, rule by rule. So the board understates and does not overstate.

*Result* is `unmeasured` unless the row was differentially tested. *First shows* says when, in a run from a start, a difference
in the row could first be seen; the gaps are ranked by it, because everything after the first divergence differs
for that reason too. Within one moment what is missing comes first. *Covered by* names the measuring packages of #434; a gap with
**nothing** there is one that no package has taken up. The rank is a judgement, not a measurement.

The rows were surveyed on `main` at `9c583af4`, against the program of GOG 1.05 (`accb099b…`). They name Rust items, not
lines, so that they do not go stale with every edit.

## Update and check

The rows are [fidelity-scoreboard-v1.json](fidelity-scoreboard-v1.json) and are edited by hand. The tables below are
written from them:

```sh
python3 tools/fidelity-scoreboard.py --write    # check the rows, then write the tables of this page
python3 tools/fidelity-scoreboard.py --check    # the rows hold and the page shows them
python3 tools/fidelity-scoreboard-test.py       # the check itself, on a made-up repository
```

The check refuses a reference to a file, a heading, a Rust item or an issue that is not there. It refuses a result on a row
that was not differentially tested, a comparison that does not declare its rule, observation point, fields, units, tolerance
and reason, and **a result that the retained artifact does not itself state**. The test gives it such rows, one at a time;
32 changes made on purpose to the check, each against the test, were all caught.

To enter a comparison, keep its artifact under `docs/evidence/`, set the row's `evidence` to
`differentially-tested`, fill `comparison` (`states` is the path of keys to the result in the artifact) and copy the
result. A mismatch is a result like any other and needs its `first_mismatch`.

What the rows call missing was looked for in the code and not only in the records.

It reads this repository alone. It cannot tell whether a gap is described well, whether a record is right, or
whether an issue's state on GitHub has changed since.

## The board

<!-- scoreboard: begin -->
Denominator: the **50 rows** below, one a mechanic. A row is not a share of the game, and rows are not of equal weight.

| Implementation | Rows | | Evidence | Rows |
| --- | ---: | --- | --- | ---: |
| missing | 6 | | unknown | 5 |
| partial | 23 | | static | 27 |
| implemented | 17 | | observed | 14 |
| intentional-divergence | 4 | | differentially-tested | 4 |

Compared on the same input: **4 of 50**. Of these: 2 pass, 2 mismatch, 0 unstable. Unmeasured: 46 of 50.

### clock-rng

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `calendar` | 28-day months; the date kept in a save<br>`rt3-kit/src/calendar.rs::read`<br>`engine/src/session.rs::date` | partial: a run begun from a save starts at month 0 of its own count; the saved date only labels the reports, if asked | observed (shipped-maps, control-start-105): [gmp-format-v1](gmp-format-v1.md#scenario-calendar), [save-entry-v1](save-entry-v1.md#optional-report-dates), [clock-and-order-v1](clock-and-order-v1.md#the-save-with-a-train) | unmeasured | [#438](https://github.com/diegoami/rt3engine/issues/438) [#439](https://github.com/diegoami/rt3engine/issues/439) |
| `update-order` | What is worked out in which quarter of a day, day, week and month<br>`engine/src/session.rs::step_ticks`<br>`engine/src/freight/mod.rs::advance_quarters` | partial: 30 ticks a month beside the original's 112 quarters, of which only every fifteenth tick ends one; trains are charged with their run and not after the month; the towns' monthly step is missing | observed (control-start-105, track-save): [freight-movement-v1](freight-movement-v1.md#when-it-runs), [scenario-events-v1](scenario-events-v1.md#how-an-event-is-evaluated), [clock-and-order-v1](clock-and-order-v1.md#the-order-at-a-months-turn) | unmeasured | [#439](https://github.com/diegoami/rt3engine/issues/439) |
| `random-draws` | Random numbers: their source and the order they are drawn in<br>`engine/src/rng.rs::SplitMix64` | intentional-divergence: streams of the engine's own, seeded by the game; the original's draws are not reproduced, so an outcome drawn by chance is compared by its spread | static: [freight-model-v1](freight-model-v1.md#declared), [rivals-building-v1](rivals-building-v1.md#in-the-engine), [original-baseline-v1](original-baseline-v1.md#the-runs), [clock-and-order-v1](clock-and-order-v1.md#one-bounded-draw-on-both-sides) | unmeasured | [#439](https://github.com/diegoami/rt3engine/issues/439) |
| `freight-turns` | Which cells of the freight grid act in which quarter of a day, by a table of 256 draws from a constant seed<br>`engine/src/freight/mod.rs::turns`<br>`engine/src/freight/sweep.rs::visits` | implemented | differentially-tested (control-start-105, track-save): [clock-and-order-v1](clock-and-order-v1.md#one-bounded-draw-on-both-sides) | pass; rule: the same cells change in the same quarter | [#439](https://github.com/diegoami/rt3engine/issues/439) |

### cargo

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `freight-prices` | Price, demand and stock of every cargo in every cell, and goods that move without rail<br>`engine/src/freight/mod.rs::Freight`<br>`engine/src/freight/sweep.rs::sweep` | implemented | observed (control-start, owner-save): [freight-model-v1](freight-model-v1.md#against-the-original), [freight-movement-v1](freight-movement-v1.md#movement) | unmeasured | [#141](https://github.com/diegoami/rt3engine/issues/141) [#440](https://github.com/diegoami/rt3engine/issues/440) |
| `cargo-import` | The prices, demands and stocks a save holds, taken over by a run from it<br>`rt3-kit/src/tiles.rs::read` | partial: read, but a run works out its own three years of trade and does not take the saved cells over | differentially-tested (control-start-105): [save-entry-v1](save-entry-v1.md#capability-and-gaps-report), [freight-movement-v1](freight-movement-v1.md#the-grid), [fidelity-first-difference-v1](fidelity-first-difference-v1.md#the-save-itself) | mismatch: prices, demands and stocks at the start; rule: within one step of the original's storage, cell by cell and cargo by cargo | [#438](https://github.com/diegoami/rt3engine/issues/438) [#141](https://github.com/diegoami/rt3engine/issues/141) |
| `station-loading` | What a station draws and holds, and which load a train takes<br>`engine/src/freight/stops.rs::Stops`<br>`engine/src/carriage.rs::Carriage` | partial: the least and most cars at a stop, and a share of other companies' track, are missing | observed (control-start-105): [train-cargo-v1](train-cargo-v1.md#loading), [train-cargo-v1](train-cargo-v1.md#missing), [cargo-trip-v1](cargo-trip-v1.md#result) | unmeasured | [#141](https://github.com/diegoami/rt3engine/issues/141) [#440](https://github.com/diegoami/rt3engine/issues/440) |
| `delivery-pay` | What a delivery of freight pays<br>`engine/src/carriage.rs::unload` | implemented | observed (control-start-105, private-train-saves): [train-cargo-v1](train-cargo-v1.md#what-a-delivery-pays), [train-cargo-v1](train-cargo-v1.md#checks-against-saves), [cargo-trip-v1](cargo-trip-v1.md#result) | unmeasured | [#440](https://github.com/diegoami/rt3engine/issues/440) |
| `express` | Passengers, mail and troops: where they wait, what they pay, which train they take<br>`engine/src/freight/express.rs::Express` | partial: hotels, taverns, restaurants, post offices and dining cars are missing | static: [express-v1](express-v1.md#against-the-original), [express-v1](express-v1.md#missing) | unmeasured | [#440](https://github.com/diegoami/rt3engine/issues/440) |

### industries

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `industry-production` | What each building makes, uses and earns<br>`engine/src/freight/works.rs::BuildingKind`<br>`engine/src/freight/books.rs::Books` | implemented | observed (control-start, owner-save): [industry-recipes-v1](industry-recipes-v1.md#what-a-rule-means), [freight-model-v1](freight-model-v1.md#against-the-original) | unmeasured | [#141](https://github.com/diegoami/rt3engine/issues/141) [#438](https://github.com/diegoami/rt3engine/issues/438) |
| `town-change` | Buildings that come and go after the opening: towns that grow and shrink<br>`engine/src/freight/change.rs::change_towns`<br>`engine/src/session/towns.rs::with_towns_of` | partial: buildings come and go and the density grows; a town's size does not change with the years | observed (control-start-105, track-save): [town-change-v1](town-change-v1.md#what-came-of-the-long-runs), [town-change-v1](town-change-v1.md#what-the-engine-has-of-it), [original-baseline-v1](original-baseline-v1.md#unstable) | unmeasured | [#141](https://github.com/diegoami/rt3engine/issues/141) [#494](https://github.com/diegoami/rt3engine/issues/494) |
| `industry-ownership` | Buying, building and selling an industry, and its profit<br>`engine/src/industry.rs::IndustryRules` | partial: the upgrade for money, hotels and post offices are missing | static: [industry-ownership-v1](industry-ownership-v1.md#the-originals), [industry-ownership-v1](industry-ownership-v1.md#not-here-yet) | unmeasured | [#444](https://github.com/diegoami/rt3engine/issues/444) |

### stations

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `station-placement` | Where a station may stand, what it reaches, how it joins track<br>`engine/src/session.rs::check_station`<br>`engine/src/track.rs::check_trackside_station` | partial: the engine's own rules throughout; the original's refusals and catchment are not recovered | unknown: [m10-stations-v1](m10-stations-v1.md#refusals-in-the-order-checked) | unmeasured | [#137](https://github.com/diegoami/rt3engine/issues/137) [#142](https://github.com/diegoami/rt3engine/issues/142) [#353](https://github.com/diegoami/rt3engine/issues/353) |
| `station-cost` | What a station costs and is worth by its size<br>`engine/src/prices.rs::Prices` | partial: every station a player builds is a small one | static: [costs-v1](costs-v1.md#the-prices), [express-v1](express-v1.md#declared) | unmeasured | [#441](https://github.com/diegoami/rt3engine/issues/441) |

### track

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `track-price` | What a piece of track costs: ground, grade, structure, trees, factors<br>`engine/src/pieces.rs::Rails`<br>`engine/src/pieces.rs::Factors` | implemented | observed (shipped-maps): [track-laying-rules-v1](track-laying-rules-v1.md#against-what-the-maps-record), [locomotives-on-sale-v1](locomotives-on-sale-v1.md#against-what-the-maps-record) | unmeasured | [#142](https://github.com/diegoami/rt3engine/issues/142) [#441](https://github.com/diegoami/rt3engine/issues/441) |
| `building-surcharge` | $2,000 in place of the trees where the cell under a piece's middle is marked in the building grid | missing: the engine always takes the trees' $250 a step; what marks a cell apart from a blocked one is not settled | static: [track-laying-rules-v1](track-laying-rules-v1.md#what-a-piece-costs), [bty-loader-v1](bty-loader-v1.md#the-placement-check-reads-them-on-a-finer-grid-than-the-terrain) | unmeasured | [#137](https://github.com/diegoami/rt3engine/issues/137) [#142](https://github.com/diegoami/rt3engine/issues/142) [#441](https://github.com/diegoami/rt3engine/issues/441) |
| `track-route` | The way a line takes and how it curves<br>`engine/src/route.rs::find_route`<br>`engine/src/curve.rs::bend` | intentional-divergence: the engine looks for a cheap way; the original lays straight to the pointer and bends round what is blocked | static: [track-laying-rules-v1](track-laying-rules-v1.md#the-route-and-its-curves) | unmeasured | [#142](https://github.com/diegoami/rt3engine/issues/142) [#353](https://github.com/diegoami/rt3engine/issues/353) |
| `track-grading` | How high the rail lies, and what a grade is<br>`engine/src/pieces.rs::Rails`<br>`engine/src/track.rs::steepest_grade` | partial: a path is levelled as one line and refused as a whole; the original lays piece by piece and stops where it cannot go on | static: [track-laying-rules-v1](track-laying-rules-v1.md#grade), [building-structures-v1](building-structures-v1.md#declared) | unmeasured | [#142](https://github.com/diegoami/rt3engine/issues/142) [#441](https://github.com/diegoami/rt3engine/issues/441) |
| `track-structures` | Double track, bridges, tunnels and overpasses<br>`engine/src/laying.rs::Laying`<br>`engine/src/bridge.rs::Bridge` | partial: electric track cannot be built; no bridge over a dry valley, no branch from a structure | static: [track-structures-v1](track-structures-v1.md#the-record), [building-structures-v1](building-structures-v1.md#in-the-engine) | unmeasured | [#139](https://github.com/diegoami/rt3engine/issues/139) |
| `track-takedown` | Taking down track and stations, and what comes back for it<br>`engine/src/session/takedown.rs::check_take_down` | implemented | static: [taking-down-v1](taking-down-v1.md#what-the-original-does) | unmeasured | [#353](https://github.com/diegoami/rt3engine/issues/353) |
| `footprints` | The ground a building blocks<br>`engine/src/site.rs::Extents` | partial: the grids are read; a sample's size is bounded by the shipped placements, not known | observed (shipped-maps, control-start): [bty-loader-v1](bty-loader-v1.md#what-it-says-about-the-scale-and-what-it-does-not), [building-extent-bound-v1](building-extent-bound-v1.md#the-declared-extents-are-contradicted) | unmeasured | [#137](https://github.com/diegoami/rt3engine/issues/137) [#441](https://github.com/diegoami/rt3engine/issues/441) |
| `ground` | Water, trees and kinds of ground<br>`rt3-kit/src/cellstate.rs::CellState`<br>`rt3-kit/src/trees.rs::read` | partial: what several of the stored layers mean is open | static: [terrain-cell-state-v1](terrain-cell-state-v1.md#the-originals-water-rule), [locomotives-on-sale-v1](locomotives-on-sale-v1.md#trees) | unmeasured | [#145](https://github.com/diegoami/rt3engine/issues/145) [#441](https://github.com/diegoami/rt3engine/issues/441) |

### trains

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `train-speed` | What a locomotive reaches with its load on slopes, bends and bridges, and how it gathers speed<br>`engine/src/pull.rs::Puller`<br>`engine/src/pull.rs::Slopes` | implemented | observed (private-train-saves): [train-movement-v1](train-movement-v1.md#against-the-saves) | unmeasured | [#140](https://github.com/diegoami/rt3engine/issues/140) [#442](https://github.com/diegoami/rt3engine/issues/442) |
| `train-service` | Water, sand, oil and breakdowns<br>`engine/src/pull.rs::Haul` | intentional-divergence: every station does the work of a tower and a shed, at no cost | static: [train-movement-v1](train-movement-v1.md#water-sand-and-oil), [train-movement-v1](train-movement-v1.md#declared) | unmeasured | [#140](https://github.com/diegoami/rt3engine/issues/140) [#442](https://github.com/diegoami/rt3engine/issues/442) |
| `train-costs` | Upkeep by age, and fuel<br>`engine/src/pull.rs::older`<br>`engine/src/pull.rs::bill` | implemented | observed (control-start-105, private-train-saves): [train-movement-v1](train-movement-v1.md#what-it-costs), [cargo-trip-v1](cargo-trip-v1.md#result) | unmeasured | [#440](https://github.com/diegoami/rt3engine/issues/440) [#444](https://github.com/diegoami/rt3engine/issues/444) |
| `train-traffic` | Trains that meet, pass and wait<br>`engine/src/session/fleet.rs::Fleet` | partial: priorities and trains that meet at a junction are missing | static: [several-trains-v1](several-trains-v1.md#where-two-trains-meet-the-original), [several-trains-v1](several-trains-v1.md#missing) | unmeasured | [#139](https://github.com/diegoami/rt3engine/issues/139) |
| `train-import` | The trains a save holds: consist, stops, place, speed and loads<br>`rt3-kit/src/rail.rs::resolved_train_routes`<br>`engine/src/session.rs::SavedPlacement` | partial: one train's consist, stops and place are taken over when asked for; its speed is read and not applied, and what each car holds is not taken over | observed (track-save): [rail-v1](rail-v1.md#saved-consists), [save-entry-v1](save-entry-v1.md#optional-saved-route) | unmeasured | [#62](https://github.com/diegoami/rt3engine/issues/62) [#140](https://github.com/diegoami/rt3engine/issues/140) [#438](https://github.com/diegoami/rt3engine/issues/438) |
| `locomotive-market` | Which locomotives are on sale, and when<br>`engine/src/market.rs::Market` | implemented | static: [locomotives-on-sale-v1](locomotives-on-sale-v1.md#which-locomotive-is-on-sale-the-original) | unmeasured | [#442](https://github.com/diegoami/rt3engine/issues/442) |

### weather

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `weather-threshold` | A train goes at 0.8 of its speed in bad weather, from some intensity on | missing: left out. The factor is read; the intensity from which it holds (128 is a lead of the 1.06 reference) is not confirmed for 1.05 | static: [train-movement-v1](train-movement-v1.md#what-it-can-reach) | unmeasured | [#442](https://github.com/diegoami/rt3engine/issues/442) |
| `weather-course` | What makes the weather and moves it | missing: not built, and not found in the program | unknown: [train-movement-v1](train-movement-v1.md#what-it-can-reach) | unmeasured | [#442](https://github.com/diegoami/rt3engine/issues/442) |

### rivals

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `rival-founding` | When a chairman founds a company, and with what<br>`engine/src/session/builders.rs::found_a_company` | implemented | static: [rivals-building-v1](rivals-building-v1.md#a-chairman-founds-a-company-0x004073a0) | unmeasured | [#443](https://github.com/diegoami/rt3engine/issues/443) |
| `rival-first-route` | Which two towns a rival joins first: worth, distance, chance<br>`engine/src/builders.rs::first_lines`<br>`engine/src/builders.rs::worth` | partial: a town is worth what its buildings make by their types, not what they made; the way is searched for | static: [rivals-building-v1](rivals-building-v1.md#the-first-line-0x00404ce0), [rivals-building-v1](rivals-building-v1.md#declared) | unmeasured | [#443](https://github.com/diegoami/rt3engine/issues/443) |
| `rival-route-retries` | How many ways a rival tries before it gives up or chooses<br>`engine/src/builders.rs::FIRST_LINES`<br>`engine/src/builders.rs::NEXT_LINES`<br>`engine/src/session/builders.rs::lay_a_first_line` | intentional-divergence: 5 pairs until 3 are found, and 4 towns until 2; the original tries up to 20 until 3, and up to 10 until 2 | static: [rivals-building-v1](rivals-building-v1.md#the-first-line-0x00404ce0), [rivals-building-v1](rivals-building-v1.md#declared) | unmeasured | [#443](https://github.com/diegoami/rt3engine/issues/443) |
| `rival-trains` | How many trains a rival runs, which, and where to<br>`engine/src/session/rivals.rs::see_to_trains` | implemented | static: [rivals-v1](rivals-v1.md#what-the-original-does) | unmeasured | [#443](https://github.com/diegoami/rt3engine/issues/443) |
| `rival-growth` | A second track and industry for rivals | missing: not built: passing trains are not counted, and an industry has no owner but the player | static: [rivals-building-v1](rivals-building-v1.md#a-second-track-and-industry), [rivals-building-v1](rivals-building-v1.md#not-built) | unmeasured | [#443](https://github.com/diegoami/rt3engine/issues/443) [#444](https://github.com/diegoami/rt3engine/issues/444) |

### finance

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `company-import` | The money, shares and debts a save holds, taken over by a run from it<br>`rt3-kit/src/companies.rs::Finance` | partial: read. `sim boot` starts from declared cash; read as a map, a save gives the company its own money, and the player the map's opening cash | observed (control-start, track-save): [company-finance-v1](company-finance-v1.md#checks-against-the-saves), [save-entry-v1](save-entry-v1.md#capability-and-gaps-report), [fidelity-first-difference-v1](fidelity-first-difference-v1.md#the-save-itself) | unmeasured | [#438](https://github.com/diegoami/rt3engine/issues/438) [#444](https://github.com/diegoami/rt3engine/issues/444) |
| `monthly-charges` | Overhead, salary, maintenance and interest on cash at each month's turn<br>`engine/src/session/money.rs::charge_month` | implemented | differentially-tested (control-start-105): [money-and-shares-v1](money-and-shares-v1.md#the-companys-year), [company-finance-v1](company-finance-v1.md#what-is-charged), [fidelity-first-difference-v1](fidelity-first-difference-v1.md#the-save-itself) | pass; rule: within the tolerance of what three runs of the original agree on, with three seeds | [#444](https://github.com/diegoami/rt3engine/issues/444) [#438](https://github.com/diegoami/rt3engine/issues/438) |
| `bonds-dividends` | Interest on bonds and the dividend, each quarter<br>`engine/src/session/money.rs::charge_month`<br>`engine/src/money.rs::interest` | implemented | static: [money-and-shares-v1](money-and-shares-v1.md#the-companys-year) | unmeasured | [#444](https://github.com/diegoami/rt3engine/issues/444) |
| `rival-finance` | When a rival borrows, repays, pays a dividend or goes bankrupt<br>`engine/src/session/rivals.rs::review_rivals` | implemented | static: [rivals-v1](rivals-v1.md#what-the-original-does) | unmeasured | [#444](https://github.com/diegoami/rt3engine/issues/444) |
| `shares-mergers` | Shares of other companies, votes and mergers, the end of a bad company<br>`engine/src/dealing.rs::best_deal` | partial: selling short, and becoming chairman of another company, are missing | static: [mergers-v1](mergers-v1.md#what-the-original-does), [money-and-shares-v1](money-and-shares-v1.md#not-built) | unmeasured | [#433](https://github.com/diegoami/rt3engine/issues/433) |

### events

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `event-conditions` | When a map's event holds<br>`engine/src/rules.rs::Rules` | partial: electricity and seeded land are not among the facts, so what asks for them stays unanswered: every medal of France and Greenland Growing | static: [scenario-events-v1](scenario-events-v1.md#how-an-event-is-evaluated), [scenario-rules-v1](scenario-rules-v1.md#what-can-be-judged) | unmeasured | [#445](https://github.com/diegoami/rt3engine/issues/445) |
| `event-effects` | What an event does: news, choices, standing effects<br>`engine/src/session/events.rs::take_answer`<br>`engine/src/effects.rs::Standing` | partial: human control, damage to the player's railway, confiscation and earthquakes are not applied; kind 29 is unknown | static: [scenario-effects-v1](scenario-effects-v1.md#how-the-original-applies-them), [scenario-effects-v1](scenario-effects-v1.md#not-applied-and-why) | unmeasured | [#445](https://github.com/diegoami/rt3engine/issues/445) |
| `economic-state` | The economy between depression and boom, and the prime rate<br>`engine/src/effects.rs::Economy` | implemented | static: [scenario-effects-v1](scenario-effects-v1.md#how-the-original-applies-them), [money-and-shares-v1](money-and-shares-v1.md#the-companys-year) | unmeasured | [#439](https://github.com/diegoami/rt3engine/issues/439) |

### objectives

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `medals` | Bronze, silver, gold and loss by the map's own events<br>`engine/src/rules.rs::medal_name`<br>`engine/src/session.rs::Objective` | partial: the medals of France and Greenland Growing cannot be judged | static: [scenario-rules-v1](scenario-rules-v1.md#what-can-be-judged), [scenario-events-v1](scenario-events-v1.md#the-medal-rules-of-the-three-scenarios) | unmeasured | [#445](https://github.com/diegoami/rt3engine/issues/445) |
| `connections` | Whether two towns are joined, by track or by a train<br>`engine/src/session.rs::connected_cities` | implemented | static: [scenario-events-v1](scenario-events-v1.md#how-a-connection-is-tested) | unmeasured | [#445](https://github.com/diegoami/rt3engine/issues/445) |
| `progress-import` | The progress of a campaign or scenario that a save holds | missing: not decoded | unknown: [save-entry-v1](save-entry-v1.md#capability-and-gaps-report) | unmeasured | [#62](https://github.com/diegoami/rt3engine/issues/62) [#445](https://github.com/diegoami/rt3engine/issues/445) |

### save-continuity

| Row | Mechanic | Implementation | Evidence | Result | Issues |
| --- | --- | --- | --- | --- | --- |
| `building-import` | The buildings a save holds: type, place, heading<br>`rt3-kit/src/buildings.rs::read_markers`<br>`engine/src/site.rs::site_from_save` | partial: the saved buildings are read, and a run then puts up more, as the opening of a new game does | differentially-tested (control-start-105): [gmp-building-markers-v1](gmp-building-markers-v1.md#validation), [fidelity-first-difference-v1](fidelity-first-difference-v1.md#the-save-itself) | mismatch: 25 to 33 buildings too many at the start, by the seed; the saved 530 are all there; rule: every place has a building in both or in neither | [#438](https://github.com/diegoami/rt3engine/issues/438) |
| `save-entry` | A run that begins from a save of the original<br>`rt3-kit/src/save.rs::from_bytes`<br>`engine/src/session.rs::from_save` | partial: ten named gaps, each reported; only version 9701 is read | observed (track-save, control-start): [save-entry-v1](save-entry-v1.md#capability-and-gaps-report), [gmc-save-v1](gmc-save-v1.md#shared-parser-checks) | unmeasured | [#62](https://github.com/diegoami/rt3engine/issues/62) [#438](https://github.com/diegoami/rt3engine/issues/438) |
| `checkpoint-resume` | A game of the engine saved and gone on with<br>`engine/src/session.rs::replay`<br>`engine/src/session.rs::state_digest` | implemented | unknown: [session-checkpoint-v1](session-checkpoint-v1.md#resume), [session-digest-v1](session-digest-v1.md#session-orders-and-replay) | unmeasured | [#445](https://github.com/diegoami/rt3engine/issues/445) |
| `original-save-export` | Writing a save the original can open | missing: not claimed by any release so far | unknown: [gmc-save-v1](gmc-save-v1.md#open-in-the-original-inventory-record) | unmeasured | [#62](https://github.com/diegoami/rt3engine/issues/62) |

### Gaps, by when a difference first shows

| | First shows | Row | Implementation | Evidence | Covered by | Next test |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | import | `progress-import` | missing | unknown | [#445](https://github.com/diegoami/rt3engine/issues/445) | #445: a save before and one after an objective is met |
| 2 | import | `calendar` | partial | observed | [#438](https://github.com/diegoami/rt3engine/issues/438) [#439](https://github.com/diegoami/rt3engine/issues/439) | #488: a run that begins at the saved minute |
| 3 | import | `cargo-import` | partial | differentially-tested | [#438](https://github.com/diegoami/rt3engine/issues/438) | a run that begins with the save's own cells, then this comparison again |
| 4 | import | `building-import` | partial | differentially-tested | [#438](https://github.com/diegoami/rt3engine/issues/438) | a run that begins with the save's own buildings, then this comparison again |
| 5 | import | `train-import` | partial | observed | [#438](https://github.com/diegoami/rt3engine/issues/438) | #438 on the populated save: what is missing at time zero |
| 6 | import | `company-import` | partial | observed | [#438](https://github.com/diegoami/rt3engine/issues/438) [#444](https://github.com/diegoami/rt3engine/issues/444) | a run that begins with the saved player's cash and every saved company |
| 7 | import | `save-entry` | partial | observed | [#438](https://github.com/diegoami/rt3engine/issues/438) | #438: the same start in both, with every gap reported at time zero |
| 8 | first-day | `update-order` | partial | observed | [#439](https://github.com/diegoami/rt3engine/issues/439) | the order of the steps between two draws, which no watch from outside can tell |
| 9 | first-day | `event-conditions` | partial | static | [#445](https://github.com/diegoami/rt3engine/issues/445) | a fresh British Isles, which ends two companies on its first day: saved before and after it |
| 10 | first-day | `event-effects` | partial | static | [#445](https://github.com/diegoami/rt3engine/issues/445) | #445: one dated event in each of two scenarios |
| 11 | first-day | `random-draws` | intentional-divergence | static | [#439](https://github.com/diegoami/rt3engine/issues/439) | outcomes by their spread, over many runs of the original |
| 12 | first-day | `freight-prices` | implemented | observed | [#440](https://github.com/diegoami/rt3engine/issues/440) | #438: the saved cells of one start beside the engine's at each month boundary |
| 13 | first-month | `town-change` | partial | observed | **nothing** | the size of each town before and after a year's end, by the rule as read |
| 14 | first-month | `industry-production` | implemented | observed | [#438](https://github.com/diegoami/rt3engine/issues/438) | #438: the saved books of the industries at two month boundaries |
| 15 | first-month | `economic-state` | implemented | static | [#439](https://github.com/diegoami/rt3engine/issues/439) | #437: how the state moves over the first months, twice |
| 16 | first-build | `building-surcharge` | missing | static | [#441](https://github.com/diegoami/rt3engine/issues/441) | #441: an empty, a wooded and a marked cell, or the refusal that keeps it from being reached |
| 17 | first-build | `station-placement` | partial | unknown | **nothing** | read the placement tool's refusals, then one site refused and one admitted in the original |
| 18 | first-build | `station-cost` | partial | static | [#441](https://github.com/diegoami/rt3engine/issues/441) | the debit for one small station in the original |
| 19 | first-build | `track-grading` | partial | static | [#441](https://github.com/diegoami/rt3engine/issues/441) | #441: the heights the original stores along one surveyed line |
| 20 | first-build | `track-structures` | partial | static | **nothing** | one bridge over one river: kind, pieces and debit |
| 21 | first-build | `footprints` | partial | observed | [#441](https://github.com/diegoami/rt3engine/issues/441) | one line laid ever closer to one building until the original refuses |
| 22 | first-build | `ground` | partial | static | [#441](https://github.com/diegoami/rt3engine/issues/441) | #441 for the trees; a painted cell in the original's editor for the rest |
| 23 | first-build | `track-route` | intentional-divergence | static | **nothing** | none for the search itself; the pieces and the price of one straight line in #441 |
| 24 | first-build | `track-price` | implemented | observed | [#441](https://github.com/diegoami/rt3engine/issues/441) | #441: one line on open and on wooded ground, preview and debit |
| 25 | first-train | `weather-threshold` | missing | static | [#442](https://github.com/diegoami/rt3engine/issues/442) | #442: 127, 128 and 129 if it can be set, else the observed values on either side |
| 26 | first-train | `weather-course` | missing | unknown | [#442](https://github.com/diegoami/rt3engine/issues/442) | #442: find where the intensity is written; then its course over one month |
| 27 | first-train | `station-loading` | partial | observed | [#440](https://github.com/diegoami/rt3engine/issues/440) | #488, then the engine beside docs/evidence/cargo-trip-v1.md: one trip from the station's stock on |
| 28 | first-train | `express` | partial | static | [#440](https://github.com/diegoami/rt3engine/issues/440) | after #440: the same trip with a passenger car |
| 29 | first-train | `train-service` | intentional-divergence | static | [#442](https://github.com/diegoami/rt3engine/issues/442) | #442: keep it out of the comparison by a train that is full |
| 30 | first-train | `train-speed` | implemented | observed | [#442](https://github.com/diegoami/rt3engine/issues/442) | #442: one train on a straight, dry section, by the saved minute |
| 31 | first-train | `train-costs` | implemented | observed | [#440](https://github.com/diegoami/rt3engine/issues/440) [#444](https://github.com/diegoami/rt3engine/issues/444) | #488, then the engine beside docs/evidence/cargo-trip-v1.md: the week's charges in two months with one train |
| 32 | first-train | `locomotive-market` | implemented | static | [#442](https://github.com/diegoami/rt3engine/issues/442) | the original's purchase list on one date |
| 33 | first-delivery | `delivery-pay` | implemented | observed | [#440](https://github.com/diegoami/rt3engine/issues/440) | #488, then the engine beside docs/evidence/cargo-trip-v1.md: quantity and money of one delivery |
| 34 | first-quarter | `bonds-dividends` | implemented | static | [#444](https://github.com/diegoami/rt3engine/issues/444) | #444: a company with a bond and a dividend, over a March |
| 35 | first-year | `rival-first-route` | partial | static | [#443](https://github.com/diegoami/rt3engine/issues/443) | #443: the ranking of the pairs from one start |
| 36 | first-year | `rival-route-retries` | intentional-divergence | static | [#443](https://github.com/diegoami/rt3engine/issues/443) | #443: a start whose first five pairs fail and a later one can be laid |
| 37 | first-year | `rival-founding` | implemented | static | [#443](https://github.com/diegoami/rt3engine/issues/443) | #443: one founding, its date and its money. The engine founds within a month of a new British Isles; no run of the original had by March |
| 38 | first-year | `rival-trains` | implemented | static | [#443](https://github.com/diegoami/rt3engine/issues/443) | after #443: the first two trains of the founded company |
| 39 | first-year | `rival-finance` | implemented | static | [#444](https://github.com/diegoami/rt3engine/issues/444) | #444: one repayment or one dividend at its threshold |
| 40 | later | `rival-growth` | missing | static | [#443](https://github.com/diegoami/rt3engine/issues/443) [#444](https://github.com/diegoami/rt3engine/issues/444) | a November of an original rival with $300,000 and two stations |
| 41 | later | `original-save-export` | missing | unknown | **nothing** | none before the reader knows what every section means |
| 42 | later | `industry-ownership` | partial | static | [#444](https://github.com/diegoami/rt3engine/issues/444) | a purchase and a year's profit from one save, in both ledgers |
| 43 | later | `train-traffic` | partial | static | **nothing** | two trains on one single line, who waits and for how long |
| 44 | later | `shares-mergers` | partial | static | **nothing** | one offer to merge in the original, its votes and its price |
| 45 | later | `medals` | partial | static | [#445](https://github.com/diegoami/rt3engine/issues/445) | #445: one objective reached in the original, and its date |
| 46 | later | `track-takedown` | implemented | static | **nothing** | the refund for one piece and one station in the original |
| 47 | later | `connections` | implemented | static | [#445](https://github.com/diegoami/rt3engine/issues/445) | #445: *Go West!* with its first pair of towns joined |
| 48 | later | `checkpoint-resume` | implemented | unknown | [#445](https://github.com/diegoami/rt3engine/issues/445) | #445: an uninterrupted run beside one resumed; that the original goes on alike from its own save is another question |

### Issues reconciled

| Issue | State | What became of it here |
| --- | --- | --- |
| [#62](https://github.com/diegoami/rt3engine/issues/62) | open | the rail sections are read; speed, loads and progress are not: rows train-import, save-entry, progress-import, original-save-export |
| [#137](https://github.com/diegoami/rt3engine/issues/137) | open | the grid is read, a sample's size only bounded: rows footprints, building-surcharge, station-placement |
| [#139](https://github.com/diegoami/rt3engine/issues/139) | open | the records and the building of structures are done; row track-structures. Trains at a junction: train-traffic |
| [#140](https://github.com/diegoami/rt3engine/issues/140) | open | the rules are checked on saved trains; the saved run state is not all read: rows train-import, train-speed, train-service |
| [#141](https://github.com/diegoami/rt3engine/issues/141) | open | cells and industries are read and modelled; no paired run: rows freight-prices, cargo-import, industry-production, town-change, station-loading |
| [#142](https://github.com/diegoami/rt3engine/issues/142) | open | price, grade and curves are read; no line was laid in the original beside ours: rows track-price, track-grading, track-route, station-placement, building-surcharge |
| [#145](https://github.com/diegoami/rt3engine/issues/145) | open | the water rule and the trees are read, other layers are open: row ground |
| [#353](https://github.com/diegoami/rt3engine/issues/353) | open | the owner's own to judge; what is compared with the original is in rows track-route, track-takedown and station-placement |
| [#433](https://github.com/diegoami/rt3engine/issues/433) | closed | built by #471 on static reading; no vote of the original was seen: row shares-mergers |
| [#438](https://github.com/diegoami/rt3engine/issues/438) | open | the first paired run: rows monthly-charges, building-import, cargo-import, and the gaps at the start in company-import and save-entry |
| [#439](https://github.com/diegoami/rt3engine/issues/439) | open | the clock, the order at a month's turn and one bounded draw: rows freight-turns, update-order, random-draws, calendar |
| [#440](https://github.com/diegoami/rt3engine/issues/440) | open | rows delivery-pay, station-loading, freight-prices, express, train-costs |
| [#441](https://github.com/diegoami/rt3engine/issues/441) | open | rows building-surcharge, track-price, station-cost, footprints |
| [#442](https://github.com/diegoami/rt3engine/issues/442) | open | rows weather-threshold, weather-course, train-speed, train-service, locomotive-market |
| [#443](https://github.com/diegoami/rt3engine/issues/443) | open | the rows of the area rivals |
| [#444](https://github.com/diegoami/rt3engine/issues/444) | open | rows monthly-charges, bonds-dividends, rival-finance, company-import, industry-ownership |
| [#445](https://github.com/diegoami/rt3engine/issues/445) | open | rows event-conditions, event-effects, medals, connections, progress-import, checkpoint-resume |
| [#494](https://github.com/diegoami/rt3engine/issues/494) | open | the towns' month is built and held against long runs; a town's size by the year is not: row town-change |

### Outside the first simulation run

| | Why |
| --- | --- |
| rendering | what is drawn changes no state that a run compares; its own records are raster3d-v1.md and m10-assets-v1.md |
| ui | orders are compared, not how they are given; the catalog is docs/ui/README.md |
| multiplayer | not built, and no fixture has it; the original's network clock and draws are another path of its program |
<!-- scoreboard: end -->
