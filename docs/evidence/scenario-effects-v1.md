# What the maps' events do: news, choices and effects (v1)

2026-12-23 · [#397](https://github.com/diegoami/rt3engine/issues/397) · step 10b-1 of the
[capability matrix](../scenario-capability-matrix.md). Implemented in `engine::effects` (standing sums,
the economy), `engine::rules` (`Course`), `engine::session` (news, the open question),
`rt3_kit::events::text`, and `rt3play::news`. When an event holds is in
[scenario-events-v1.md](scenario-events-v1.md); how the engine tests it in
[scenario-rules-v1.md](scenario-rules-v1.md).

Claim levels, for all that follows unless a line says otherwise:

- **What the maps hold** is measured over the 40 shipped version-9701 maps.
- **What the original does with it** is *inferred*: read in the original 1.05 program by static
  analysis, addresses given. No original game was run, so none of it is corroborated in play.
- What this engine declares for itself is under [*Declared*](#declared).

## Every effect the maps use

Events of games for one player. *For a time*: the effect ends after some years and months. *By a choice*:
of a choice, or of the events after one. *Applied* is this engine's. The families of cargoes, locomotives,
buildings and variables stand at their first kind.

| Kind | What | Effects | Maps | For a time | By a choice | For | Applied |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | PlayerCash | 12 | 8 | 0 | 3 | players, tested | yes |
| 2 | CompanyCash | 64 | 25 | 0 | 31 | companies, tested | yes |
| 3 | TerritoryAccess | 43 | 11 | 0 | 11 | tested | yes |
| 4 | Win(Bronze) | 40 | 40 | 0 | 0 | players, tested | yes |
| 5 | Win(Silver) | 39 | 39 | 0 | 0 | players, tested | yes |
| 6 | Win(Gold) | 41 | 40 | 0 | 0 | players, tested | yes |
| 7 | Lose | 44 | 40 | 0 | 0 | players, tested | yes |
| 8 | EconomyState | 47 | 13 | 0 | 0 | game, tested | yes |
| 10 | Confiscate(Track) | 2 | 1 | 0 | 1 | tested | since `events` 3 |
| 11 | Confiscate(Stations) | 2 | 1 | 0 | 1 | tested | since `events` 3 |
| 13 | DeactivateCompany | 7 | 4 | 0 | 3 | tested | no |
| 14 | DeactivatePlayer | 5 | 3 | 0 | 3 | tested | no |
| 16 | CompanyTrackPiecesBuildable | 59 | 5 | 0 | 5 | companies, tested | since #427, for the player, in games with costs on maps with the word for it ([building-structures-v1.md](building-structures-v1.md)) |
| 17 | Destroy(All) | 2 | 2 | 0 | 0 | territories, tested | since `events` 2; of a rival since #429 |
| 18 | Destroy(Track) | 13 | 4 | 0 | 0 | territories, tested | since `events` 2; of a rival since #429 |
| 19 | Destroy(Trains) | 13 | 4 | 0 | 2 | territories, tested | since `events` 2; of a rival since #429 |
| 20 | Destroy(Stations) | 3 | 2 | 0 | 0 | territories, tested | since `events` 2; of a rival since #429 |
| 23 | Confiscate(Trains) | 6 | 3 | 0 | 4 | tested | since `events` 3 |
| 24 | HumanControl | 3 | 1 | 0 | 3 | tested | no |
| 25 | Earthquake(0) | 4 | 2 | 0 | 0 | territories | nothing to apply |
| 26 | Earthquake(1) | 4 | 2 | 0 | 0 | territories, tested | nothing to apply |
| 27 | Earthquake(2) | 2 | 2 | 0 | 0 | territories, tested | nothing to apply |
| 28 | Earthquake(3) | 2 | 2 | 0 | 0 | tested | nothing to apply |
| 29 | Unknown(29) | 1 | 1 | 0 | 0 | game | no |
| 39 | variables: Game | 118 | 25 | 9 | 39 | companies, game, players, territories, tested | yes |
| 43 | variables: Company | 194 | 30 | 10 | 48 | companies, tested | yes |
| 47 | variables: Player | 40 | 12 | 0 | 20 | players, tested | yes |
| 51 | variables: Territory | 47 | 1 | 0 | 0 | territories, tested | yes |
| 55 | stock-price | 5 | 4 | 1 | 0 | game | yes |
| 56 | credit-rating | 9 | 8 | 0 | 2 | game, tested | yes |
| 57 | prime-rate | 7 | 4 | 3 | 2 | game, players, tested | yes |
| 58 | merger-premium | 1 | 1 | 0 | 0 | tested | yes |
| 59 | station-build-cost | 3 | 3 | 0 | 2 | game, tested | yes |
| 60 | industry-buy-build-cost | 6 | 6 | 0 | 2 | companies, game, tested | yes |
| 61 | track-cost | 20 | 12 | 3 | 7 | companies, game, players, tested | yes |
| 63 | electric-track-cost | 3 | 3 | 0 | 2 | game, tested | nothing to apply |
| 64 | bridge-cost | 1 | 1 | 0 | 0 | tested | yes |
| 65 | tunnel-cost | 3 | 3 | 0 | 0 | game | since #427 |
| 66 | track-maintenance | 7 | 6 | 1 | 2 | companies, game, tested | yes |
| 67 | station-maintenance | 6 | 5 | 1 | 2 | companies, game, tested | yes |
| 68 | company-overhead | 8 | 7 | 3 | 3 | game, tested | yes |
| 69 | engine-cost | 6 | 6 | 0 | 3 | game, tested | yes |
| 70 | steam-engine-cost | 5 | 4 | 1 | 3 | game, tested | yes |
| 71 | diesel-engine-cost | 1 | 1 | 0 | 0 | game | yes |
| 72 | electric-engine-cost | 4 | 3 | 1 | 1 | game, tested | yes |
| 73 | fuel-cost | 3 | 3 | 0 | 2 | tested | kept, and does nothing, as there |
| 74 | steam-fuel-cost | 4 | 4 | 0 | 3 | game, players, tested | kept, and does nothing, as there |
| 75 | diesel-fuel-cost | 4 | 3 | 0 | 1 | companies, game, tested | kept, and does nothing, as there |
| 76 | electric-fuel-cost | 2 | 1 | 1 | 1 | tested | kept, and does nothing, as there |
| 77 | engine-maintenance | 3 | 2 | 0 | 1 | tested | yes |
| 78 | steam-maintenance | 3 | 2 | 1 | 1 | tested | yes |
| 80 | electric-maintenance | 2 | 2 | 1 | 0 | game, tested | yes |
| 81 | engine-speed | 6 | 4 | 1 | 2 | game, tested | yes |
| 82 | steam-speed | 2 | 2 | 0 | 2 | tested | yes |
| 83 | diesel-speed | 20 | 1 | 0 | 0 | companies, tested | yes |
| 85 | engine-reliability | 7 | 6 | 0 | 4 | companies, game, tested | yes |
| 87 | diesel-reliability | 1 | 1 | 0 | 0 | tested | yes |
| 88 | electric-reliability | 1 | 1 | 0 | 0 | game | yes |
| 89 | engine-power | 2 | 2 | 0 | 1 | tested | yes |
| 90 | steam-power | 1 | 1 | 0 | 1 | tested | yes |
| 91 | diesel-power | 14 | 1 | 0 | 0 | companies | yes |
| 93 | engine-acceleration | 3 | 3 | 0 | 1 | game, tested | yes |
| 94 | steam-acceleration | 2 | 2 | 0 | 2 | players, tested | yes |
| 96 | electric-acceleration | 1 | 1 | 0 | 0 | tested | yes |
| 97 | load-unload-time | 6 | 6 | 0 | 5 | companies, game, tested | yes |
| 98 | oil-use | 1 | 1 | 0 | 0 | game | yes |
| 99 | sand-use | 1 | 1 | 0 | 0 | game | yes |
| 100 | water-use | 1 | 1 | 0 | 0 | game | yes |
| 102 | hotel-revenue | 1 | 1 | 0 | 0 | tested | yes |
| 103 | tavern-revenue | 1 | 1 | 0 | 0 | tested | yes |
| 104 | restaurant-revenue | 1 | 1 | 0 | 0 | tested | yes |
| 105 | all-cargo-prices | 17 | 11 | 6 | 1 | game, tested | yes |
| 106 | a cargo's price | 104 | 22 | 58 | 13 | companies, game, tested | yes; 9 of passengers, mail or troops change nothing, as there |
| 177 | all-cargo-production | 32 | 12 | 11 | 3 | game, tested | yes |
| 178 | factory-production | 19 | 7 | 14 | 0 | game, tested | yes |
| 179 | farm-mine-production | 7 | 4 | 5 | 0 | game, tested | yes |
| 180 | a cargo's production | 101 | 27 | 50 | 3 | companies, game, players, territories, tested | yes |
| 251 | a locomotive on sale | 24 | 6 | 0 | 17 | companies, tested | yes |
| 352 | a locomotive's price | 3 | 3 | 0 | 1 | tested | yes |
| 453 | territory-access-cost | 5 | 3 | 0 | 1 | territories, tested | yes |
| 454 | steam-available | 4 | 3 | 0 | 4 | tested | yes |
| 455 | diesel-available | 4 | 3 | 0 | 3 | tested | yes |
| 456 | electric-available | 2 | 1 | 0 | 1 | tested | yes |
| 503 | new buildings | 21 | 5 | 0 | 3 | game, territories, tested | yes |

*Applied* above is of the games of now, with costs: the player's cash, stock price, credit, prime rate and overhead
came with #403 ([money-and-shares-v1.md](money-and-shares-v1.md)). A sandbox and an older game leave them out and name them. So do games before #413 with those on trains: power, acceleration,
reliability, fuel, oil, sand, water and time at stations ([train-movement-v1.md](train-movement-v1.md)).

Passengers, mail and troops travel since #399, and 61 of these effects make more or fewer of them set out.
Nothing asks for a price of theirs, in the original either ([express-v1.md](express-v1.md)). In games made before they
are left out and named.
The maps' texts shown in these games: 306 dialogs, 355 newspapers, 66 choices, 7 messages; and the lines of
the status page.

```sh
cargo run --release -p engine --example scenario_effects -- "$RT3_HOME"/maps/*.gmp
```

## How the original applies them

**When.** `0x00432f40` goes through the events of a moment in their order, and `0x004323a0` tests one. For
all but a choice the effects come first and then the text. A choice is asked, and waits
(`0x004317c0`, `0x004c98a0`); then the list of its answer is applied. If anything was asked, the events of
trigger 10 (*after a choice*) follow once the list is through.

**To whom.** `0x00432130` gives the objects of a list. *Tested* is the company, else the player, else the
territory, else the game: the first the kind can have, by the mask at `+0x61` of its row in the table at
`0x0061039c`. A price of cargo has the game alone; output, building costs and maintenance have all four;
locomotives have the game, companies and territories.

**At once** (`0x00431b20`): cash, rights, variables, medals, the economy's state, new buildings. Cash goes
through `0x0042a040` and the ledger's own line; it is neither revenue nor a cost. New buildings
(`0x00430270`) take up to 200 tries within the radius, thicker towards the middle.

**As a standing sum** (`0x004315d0`): a modifier is added to a sum of its object. What is asked later is
multiplied (`0x00436590`) by *1 + sum/100* of the game, the company, the player and the territory, each sum
at least -99 and the product at least 0.01. For what is on or off the sums are added (`0x00436710`).

| Sum | Read at | On |
| --- | --- | --- |
| prices | `0x00437d20`, from `0x0042c960`, `0x0042cab0`, `0x0042cbb0`, `0x0042cc50` | all goods × the cargo, **of the game only**, wherever a price is read; not where goods drift |
| output | `0x004101e0` | all × factories or farms and mines × the cargo, by the building's owner and its territory |
| station and industry cost | `0x0040ef10`, `0x0040d540` | the price asked |
| track, grading, bridges | `0x0048abf0` | the price of track |
| maintenance of track and stations | `0x004276d0` | the month's cost |
| price of a locomotive | `0x004619c0` | all × its power × the type |
| its maintenance, speed | `0x004ac250`, `0x004a7c10` | all × its power |
| rights | `0x004879f0` | the price, to the nearest $1,000 |

**For a time** (`0x00430b50`). The list's end makes an event that takes the effect back so many months
later: as the month begins, or as it ends when the effect came after the 13th. A sum is taken off again. A
value that was *set* becomes 0, not what it was.

**The economy** has five states, 0 to 4. An event sets one (`0x004339b0`). It also moves by itself, as February
and August end, from the tenth month on (`0x00434aa0`), and the papers say so. It moves prices, output and
the cost of track, by 0.8 to 1.2 (`0x005f3390`).

**Texts** (`0x00430560`). `[10014]` is the value of measure 14; `~~20001` and so on give it as money, *yes*,
*true*, *connected* or *complete*. A line that asks nothing of a company speaks of the player's. The two
texts of a newspaper are its headline and its article. Dialogs and newspapers are shown one after another
from the main loop (`0x00439140`), and **the clock waits**: this follows from the loop, and was not seen in
play. A message (`0x004554e0`) stands in the upper left corner and stops nothing. The last 25 newspapers
can be read again.

**Slips of the original, kept.** An effect *once for each object* remembers only the last change of the
object, so a list with two such kinds is applied again. A company's effect on a price does nothing.
A timed yes or no stays when its time is over; no shipped map has one.

## In this engine

- **A question is part of the game.** `Session::asked` names the event. The answer is the order
  `answer-choice` with the event and the answer from 1; it is kept, replayed and refused if it is wrong.
  Until then the moment stands still where it is, every other order but a longer horizon is refused
  (`ChoiceOpen`), and what follows the question in the same moment comes after it.
- **A headless step stops at a question**, with the ticks done, and `rt3ctl` says so. It never answers and
  never hangs. The report has `asked` with the text and the answers.
- **What was said is kept** with its date and its values (`Session::news`).
- **What cannot be applied is named**: `not_applied` in the report counts it by name, and the sheet says
  *Not in this version* with it, under each answer before one is chosen.
- **Rights that a choice gives back are taken now**: *Coast to Coast* closes three countries at its founding.
- **New games only.** The checkpoint has `events: 1` and `rules: 6`. A game without them is asked nothing and
  keeps its digests; so does *Go West!*, with `rules: 4`.

**In the window**, by mouse: a sheet for each dialog, newspaper and choice, with arrows and the wheel for a long
text; the clock waits while one is open; a message in the corner. *News* at the foot of the objective lists all
that was said, and *How the game stands*, the map's own status page. A game opened at a question asks it again.

## Declared

- The sheet is the default dialog's. The original has frames of its own for a newspaper and a message;
  [the interface notes](../ui/README.md) do not identify their art.
- The company is called *Your Railroad* and its player *The Chairman*, since neither has a name here.
- All that was said can be read again, not only the last 25 newspapers.
- The economy moves only in games with costs. Its two running values start at 0.
- New buildings are placed with the engine's own stream of random numbers and must stand where the engine lets a
  building stand.
- The month's maintenance is taken before the events of the month's end.
- A station's cost follows the game and the company, not the territory.
- A price the window has shown can be multiplied again when it is written back, as in the original; the
  highest price kept is bounded.

## Not applied, and why

| Effect | What is missing |
| --- | --- |
| human control | a choice of company. What a merger's premium is multiplied by is applied since #433 ([mergers-v1.md](mergers-v1.md)). Other companies and players are ended, and their track, stations and trains destroyed, since #429 ([rivals-v1.md](rivals-v1.md)). The player's cash, the price of shares, credit and the prime rate are applied since #403 |
| *Confiscate* of all, of buildings, and of track or stations alone | no map asks for it. Trains, and track with its stations, are handed over since `events` 3, and what is destroyed is since `events` 2 ([event-property-v1.md](event-property-v1.md)) |
| kind 29 | nothing in the original's program either, as far as it was read: two texts are fetched for it |

*Earthquake* and *electric-track-cost* have nothing to apply: the original changes nothing by them ([event-property-v1.md](event-property-v1.md), #585, #586).

## Checks

`crates/engine/tests/events.rs` (authored events: each effect, one for a time, a choice asked, kept while open,
answered and replayed, wrong answers, older games), `crates/rt3play/tests/window_news.rs` (all by clicks at
800 × 600, and *South East Australia* and *Coast to Coast* with their own art),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (a question in a pair; two games of the version before with
their digests), and `crates/rt3-kit/src/events/scenario_tests.rs` (the masks against the program).
What a script reached with all this is in [scenario-plays-v1.md](scenario-plays-v1.md).
