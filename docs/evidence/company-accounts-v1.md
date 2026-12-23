# The company's accounts in a session (v1)

2026-12-23 · [#375](https://github.com/diegoami/rt3engine/issues/375) · step 10b-2 of
the [capability matrix](../scenario-capability-matrix.md). Implemented as
`Session::assets`. The original's ledger is in
[company-finance-v1.md](company-finance-v1.md); this is what the engine keeps of it.

## Book value

`cash + stations + track + trains + industry`, as `0x00429c70` adds them, less bonds, which
new games beside *Go West!* have since #403 ([money-and-shares-v1.md](money-and-shares-v1.md)). Industry came with #393 ([industry-ownership-v1.md](industry-ownership-v1.md)): it
stands at what was paid, and what it earns is revenue of the company. Each thing stands at **what was paid for it**:

- **Stations and track** change only when something is built or taken away. In the
  executable the two lines are booked by building (`0x0049ae00`, `0x0040ef10`) and by
  removing (`0x004a3ec0`), and nothing wears them down.
- **A train** is booked at its price (`0x004b0140`). When it is replaced its value
  goes from the books and the new one's is added (`0x004aefb0`). The engine's
  `BuyTrain` does the same where it replaces the train. With several trains each stands
  in the books until it is retired ([several-trains-v1.md](several-trains-v1.md)).

So building changes cash into assets and leaves the book value alone. It grows by
what trains earn and falls by upkeep. The rights in a territory are no asset: buying them
takes their price from cash and book value, and is no cost of the year
([territory-rules-v1.md](territory-rules-v1.md)).

Also given to a map's rules: the debt (0 in a game without bonds), and revenue and profit since the
start. Revenue is what the goods gained ([train-cargo-v1.md](train-cargo-v1.md)), or the
declared fare ([costs-v1.md](costs-v1.md)) in *Go West!* and in older games. Passengers and
mail earn too since #399 ([express-v1.md](express-v1.md)), in new games beside *Go West!*.

In a sandbox building is free and nothing is booked, so a medal that asks for money
is out of reach there.

## Versions

A game keeps the facts it was started with: `boot.rules` is 1 for connections and
cash and 2 since the accounts. Otherwise a medal that could not be judged when a game
was saved would be given when it is opened by a later version, and its log would not
replay. A digest of version 1, two of version 2 and one of a game without rules are pinned.
Version 3 adds loads hauled and cities connected, version 4 territories, version 5 the profit of
industry, version 8 the player's own money, total assets, debt, and the year's revenue and profit.

## What it opens

| Scenario | Judged now |
| --- | --- |
| *Italy*, *Rhodes Unfinished* | every medal |
| *Central Pacific*, *Crossing the Alps* | silver and bronze |
| *Germantown* | bronze |

**Judged is not the same as within reach.** The route search finds a way over land for
27 of the 29 lines the offered scenarios ask for. *Italy*'s Venice and Palermo take a
bridge, which a new game has ([bridges-v1.md](bridges-v1.md)), so all its lines can be
laid; its gold and silver also ask for a book value.

## Checks

`crates/engine/tests/session_rules.rs`: the same railway passes a rule on book value
and fails it on cash, and the reverse before it is built; a replaced engine is written
off; an older game does not learn a new fact. `playthrough_eastern_canada.rs`: both
pinned digests. `crates/rt3play/tests/other_scenarios.rs`: the launcher's list.
