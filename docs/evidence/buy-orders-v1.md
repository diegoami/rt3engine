# Buying a train in the session, version 1 (milestone 9, claim C5, fourth slice)

The session buys a train with an order ([design](../m9-client-ui.md),
section 4, *Dispatch* and *End-to-end sequences*, step 2; issue
[#173](https://github.com/diegoami/rt3engine/issues/173)). Everything here is
the engine's **declared** model, not the original's: the original's train
prices and purchase rules are not decoded.

> Since 2026-12-23 ([#383](https://github.com/diegoami/rt3engine/issues/383)) a new game of
> a map judged by its own rules has several trains: a purchase adds one and
> clears nothing.
> See [several-trains-v1.md](several-trains-v1.md). *Go West!* and older games do as below.

## One player train (owner decision)

The session runs exactly one player train. The owner decided on #173 that
`BuyTrain` **replaces** it:

- the bought train takes the next id (1, then 2, and so on);
- the old train is retired;
- the schedule is cleared, as the M6 order model's `BuyTrain` clears it
  (`orders-v1.md`).

This matches the design's sequence, which dispatches the bought train as
`AssignSchedule {train: 1, …}`. Several player trains were the option not
taken.

## `SessionOrder::BuyTrain {locomotive, cars}`

The session checks, in order, and refuses with `Refusal::Buy(reason)`,
changing nothing. These are the M6 name rules (`clean_name`), also exposed as `check_purchase` for the client core (#178):

| reason | when |
|---|---|
| `BadLocomotiveName` | the locomotive's name is empty or has a control character |
| `BadCarName {index}` | car `index`'s name is empty or has a control character (the first such car) |

When accepted:

- **Consist.** The player's consist becomes the bought one
  (`Session::player_consist`). The competitor keeps the boot consist
  (`Session::consist`); until this slice both companies ran it. A car list
  may be empty, as in M6.
- **Id.** The player's train id becomes the next one
  (`Session::player_train_id`). `AssignSchedule` refuses any other id with
  `UnknownTrain`, and `TrainOnTrack` names the current id.
- **Trip and route.** The current trip ends without credit. The route and
  the dispatched stops are cleared, as a build clears them. The train runs no
  trip until an `AssignSchedule` names the new id.
- **Undo.** What earlier builds kept for `RemoveLastBuild` was the retired
  train's, so the buy empties it. Undoing such a build removes the path and
  gives back no route ([undo-orders-v1.md](undo-orders-v1.md)).
- **Credit.** A trip's revenue counts the train's own cars: the fare per car
  times the bought consist's car count. Costs are per tick and per unit of
  distance, as before.
- **No price.** Buying costs nothing (declared), because the original's
  prices are not decoded.

The consist and the id are a function of the boot state and the order list,
so they add no line to the session text. The canonical order text, hashed
with the other order lines ([session-digest-v1.md](session-digest-v1.md)),
is the following, with names escaped as in the session text (a space is
`\s`):

```text
buy-train <locomotive> <n> <car₁> … <carₙ>
```

`Session::replay` applies each order through `Session::apply`, so a
replayed log re-validates every purchase at its tick.

## Checks

`crates/engine/tests/buy_orders.rs` uses the synthetic grid, site, saved
chain and helpers of the dispatch tests.

- `the_design_sequence_dispatches_the_bought_train`: `BuildTrackPath
  A₁ → V → B₀`, then `BuyTrain {"Big Boy", [Box, Box, Tank]}`, then
  `AssignSchedule {train: 1, [A, B], 5}`.
  - The log holds exactly those three orders, in order, and the buy's line
    is `buy-train Big\sBoy 3 Box Box Tank`.
  - The trip's train has the bought consist.
  - The first trip and the next one the session starts are each credited
    three cars' fare, and the trip after them still has the bought consist.
- `ids_follow_the_purchases_and_refusals_change_nothing`:
  - after one purchase, train 0 is `UnknownTrain`;
  - after a second purchase (no cars), the id is 2 and train 1 is
    `UnknownTrain`;
  - an empty or tabbed locomotive name and an empty or newline car name are
    refused, with the text, route, network, train, consist and id
    unchanged.
- `a_purchase_ends_the_trip_and_leaves_the_competitor_alone`: a purchase at
  tick 15 ends the boot trip and clears the route. In 500 ticks the player
  runs no trip, while the competitor's company, train and consist equal
  those of a session without the purchase.
- `undo_after_a_purchase_gives_back_no_route`: a build that cleared the boot
  trip, then a purchase, then the build's undo. This gives the empty network
  and no route or trip. Under the bought train's route on the path, the undo
  is `TrainOnTrack {train: 1}`.
- `the_digest_covers_the_purchase_and_replay_revalidates_it`: purchases that
  differ only in the locomotive, one car, or the car order leave every other
  line of the text equal and change the digest. A log with a build, a
  purchase and a schedule replays to the same digest and consist. With the
  purchase altered to an empty car name, it is refused at its index. Car
  names are escaped: `["A B", "C"]` and `["A", "B C"]` have different
  digests.
- `no_undo_gives_back_the_retired_train`: two builds (the first cleared the
  boot trip), a purchase, then both undos. Neither gives back a route or a
  trip, and the network is empty.
- `a_kept_route_of_the_bought_train_is_relabelled`: the undo tests' bridge
  case with train 1. Its route kept through the bridge's undo, and its trip,
  name B by the surviving path's id, with the bought consist.
- `reset_restores_the_boot_train`: after a purchase, a reset gives id 0, the
  boot consist and the boot text, and train 0 can be scheduled again.
- `a_purchase_is_free`: the player's company is unchanged by a purchase and
  by 200 ticks without a route.

Each of these mutations fails a test:

- the player's later trips started with the boot consist;
- revenue from the boot consist's cars;
- an older id accepted;
- the id not advanced past 1;
- the trip and route kept through a purchase;
- what builds kept left after a purchase;
- only empty car names refused;
- the cars left out of the order text, or sorted in it;
- `TrainOnTrack` naming train 0;
- only the last build's kept route emptied by a purchase;
- train 0 used to relabel a kept route;
- the id kept on reset;
- car names unescaped in the order text;
- one unit charged for a purchase.

## Not in this slice

- `NoCompany`. Every session boots with a player company, so the refusal
  cannot arise until a session can start without one: a save whose player
  has no company, which is not decoded.
- Footprints and station points from the save's markers, with the one-graph
  agreement.
The client core drafts the purchase since #178
([client-core-v1.md](client-core-v1.md)), and the CLI's session log holds it
since #181 (`sim session order`,
[session-checkpoint-v1.md](session-checkpoint-v1.md)).
