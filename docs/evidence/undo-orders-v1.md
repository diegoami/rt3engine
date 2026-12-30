# Undo in the session, version 1 (milestone 9, claim C5, third slice)

The session undoes the last build with an order
([design](../m9-client-ui.md), section 4, *Laying track*, item 5, and the
*Undo* row of the C2/C5 checks; issue
[#170](https://github.com/diegoami/rt3engine/issues/170)). The original
offers undo for track laying (`RT3.lng` 2044, 3451) and refuses to bulldoze
under a train (423); everything below is the engine's **declared** model.

> Since 2026-12-23 ([#383](https://github.com/diegoami/rt3engine/issues/383)) a new game of
> a map judged by its own rules has several trains: an undo brings no route
> back, and is refused if any of them stands on what was built last or needs it to reach a stop.
> See [several-trains-v1.md](several-trains-v1.md). *Go West!* and older games do as below.

> Since 2026-12-24 ([#425](https://github.com/diegoami/rt3engine/issues/425)) track and stations can be
> taken down. No undo takes that back, nor reaches anything built before it: `NothingToRemove`
> until something is built again ([taking-down-v1.md](taking-down-v1.md)).

> Since 2026-12-24 ([#427](https://github.com/diegoami/rt3engine/issues/427)) an undo also takes back a line
> laid double, on another bridge, through a hill or over a line, and a second track laid beside one that was there:
> that alone goes, and its price comes back ([building-structures-v1.md](building-structures-v1.md)).

## `SessionOrder::RemoveLastBuild`

It removes the most recent committed path still in the session's network.
The log stays append-only: undo is an order, not a truncation, and the
build's order line stays in the log.

`Network::without_last` rebuilds the network by recording the remaining
paths in commit order. `Network::record` depends only on the network so far
and the path, so the result equals the network as it was before that build.

The session checks, in order (`Session::check_undo` runs the same checks without applying, for the client core, #178), and refuses with `Refusal::Undo(reason)`,
changing nothing:

| reason | when |
|---|---|
| `NothingToRemove` | no path is left in the network; added to the design's reasons |
| `TrainOnTrack {train}` | the train's dispatched route runs along the last path (`RT3.lng` 423) |

**Runs along.** A dispatched route covers its chain from its lowest stop
point to its highest, in chain order: it runs through its stops and
reverses at stops, so a middle stop can be the farthest. The route runs
along the path if that span shares at least one segment with the path's
points on the chain. A route that only touches the path, at either of its
ends, does not.

The boot route runs on the saved chain only, and so does the competitor, so
neither blocks an undo. Every build clears the player's route, so a route
present at an undo was dispatched on the current network, or kept by an
earlier undo from a larger one. Either way it runs on the current track:
its stops are placed on the current chains.

**What undo gives back.** A build clears the player's route and trip
([dispatch-orders-v1.md](dispatch-orders-v1.md)) and keeps what it cleared:
the route, the trip in progress and the dispatched stops. When the build is
undone:

- If the player has no route, the route and trip come back exactly as the
  build found them, unless a `BuyTrain` came since. A purchase retires the
  train and empties what every earlier build kept, so then nothing comes
  back ([buy-orders-v1.md](buy-orders-v1.md)). A trip in progress resumes from where it stopped. The AI
  start counters are unchanged: a build never moves them.
- If an `AssignSchedule` came after the build, and its route does not run
  along the path, that route stays and what the build cleared is dropped.
  Where the route touches the removed path, the shared point may carry that
  path's id, because the chain walk keeps the id of the part it walks
  first. The route's stops are dispatched again on the reduced network,
  which gives the same points. Their ids replace those of the route and
  of the trip in progress, and the trip keeps its progress.

So build followed by undo at the same tick restores everything except the
log. The session digest covers the order count and lines, so the two
digests differ. As the design allows, the check asserts that the text
differs only there.

What a build cleared is a function of the boot state and the order list, so
it adds no line to the session text. The canonical order text, hashed with
the other order lines ([session-digest-v1.md](session-digest-v1.md)), is

```text
remove-last-build
```

`Session::replay` applies each order through `Session::apply`, so a
replayed log re-validates every undo at its tick.

## Checks

`crates/engine/tests/undo_orders.rs` uses the synthetic grid, site, saved
chain and helpers of the dispatch tests.

- `build_then_undo_restores_all_but_the_log`: at tick 7, the design's path
  and then an undo. The network, the route, the trip and the text without
  its order lines equal those before the build. The order lines are
  `orders 2`, the build and `order 7 remove-last-build`, and the digest
  differs.
- `undo_gives_back_the_interrupted_trip`: a path at tick 5 interrupts the
  boot trip, and a second path follows 30 ticks later; no trip runs.
  Undoing the second path gives back the first path's network and no route,
  since the second build found none. Undoing the first gives back the empty
  network and the trip as it was at tick 5, which then completes.
- `a_route_along_the_last_path_refuses_undo`: a schedule from A to B on the
  path refuses the undo with `TrainOnTrack`. The text, route, network and
  both trains are unchanged.
- `a_route_beside_the_last_path_allows_undo`: on the saved chain extended
  from piece 3 to B, with saved stations on pieces 1, 2 and 3:
  - routes `[5, 6]`, `[7, 5]` (ending where the extension starts) and
    `[6, 7, 5]` allow the undo, keep their route and trip, and complete a
    trip;
  - routes `[5, 1]`, `[1, 7]` and `[5, 1, 6]` (onto the extension only
    between its middle stops) refuse it with `TrainOnTrack`.
- `a_kept_route_names_only_surviving_track`: a bridge from the saved
  chain's end joins B's end of the path between the stations, and the
  chain walk gives B the bridge's id. A route from B to A survives the
  bridge's undo. Its route and trip then name B by the path's id, at the
  same progress. The route equals one dispatched without the bridge, and
  the trip completes.
- `a_given_back_route_keeps_its_track`: a route B, A, B is cleared by a
  second build, and that build's undo gives it back. Two more undo attempts,
  ticks apart, are each `TrainOnTrack`.
- `a_route_across_a_built_bridge_refuses_undo`: chains from A and from B,
  each a path to a free point, then a two-vertex bridge joining the free
  ends. The chain walk names one bridge end by the older path's id, so the
  bridge is found partly by merged ids. A route B, A, B crosses it, and the
  bridge's undo is `TrainOnTrack`, in both commit orders of the two chains.
- `undo_without_a_path_is_refused`: `NothingToRemove` at boot, and again
  after two paths are undone.
- `the_digest_covers_the_undo_and_replay_revalidates_it`: a log with a
  build and an undo replays to the same digest and network. Without the
  undo it replays to another digest. Two histories that differ only in the
  undo's tick, with the network and every other line of the text equal,
  have different digests. With a schedule inserted between the build and
  the undo, the undo is refused at its index with `TrainOnTrack`.

Each of these mutations fails a test:

- no route given back;
- the cleared route given back even when a route was assigned since;
- the trip not given back;
- no `TrainOnTrack` check;
- a touching route counted as running along the path;
- the span taken from the first and last stops only;
- the first path removed instead of the last;
- the order text left empty;
- a kept route's ids left as they were;
- the stops not given back;
- the stops cleared by a refused undo;
- the undo line left out of the hash;
- the last path looked up by its own ids only, without merged ids.

## Not in this slice

- `BuyTrain` (since the fourth slice, [buy-orders-v1.md](buy-orders-v1.md):
  a purchase empties what builds kept) and `NoCompany`;
- footprints and station points from the save's markers, with the one-graph
  agreement.

The client core drafts the undo since #178
([client-core-v1.md](client-core-v1.md)), and the CLI's session log holds it
since #181 (`sim session order`,
[session-checkpoint-v1.md](session-checkpoint-v1.md)).
