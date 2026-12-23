# Dispatch orders in the session, version 1 (milestone 9, claim C5, second slice)

The session dispatches the player's train on the chains of its saved and
built track ([design](../m9-client-ui.md), section 4, *Supported topology*
and *Dispatch*; issue [#167](https://github.com/diegoami/rt3engine/issues/167)).
Everything here is the engine's **declared** model, not the original's.

> Since 2026-12-23 ([#383](https://github.com/diegoami/rt3engine/issues/383)) a new game of
> a map judged by its own rules has several trains: a schedule may name any of
> them, and a build stops none.
> See [several-trains-v1.md](several-trains-v1.md). *Go West!* and older games do as below.

## The session's chains

`Network::chains` (and `Session::chains`) turns the saved chain and the
committed paths into simple chains. The topology has no junctions or loops
([track-orders-v1.md](track-orders-v1.md)), so each connected part is one
ordered polyline.

- **Links.** A path end that joined a chain end links to that end of the
  saved chain. A path end that joined a committed end links to that end. A
  station join links nothing by itself. The station's end stays a live end,
  so a later path can continue it (a committed-end join), and the station
  is then inside the chain.
- **Order.** Each chain runs from its first terminal end, in this order:
  the saved chain, then paths by commit; end 0 before end 1. The result is a
  function of the saved chain and the orders.
- **Shared points.** Where two parts join, their shared point appears once.
  It keeps the saved piece's id if one part is the saved chain. Otherwise it
  keeps the id of the part walked first. The other part's id is kept as
  merged into that point (`Chain::merged`), and `Chain::position` finds a
  point under either id. So every station stays on the chain at the shared
  point: a saved station on an extended end piece, and a station at a path
  end that a later path continued, whichever part the walk takes first.

**Movement geometry (declared).** A dispatched train runs on the chain's
world-space centre line: saved pieces' anchors `(+12, +16)` and built
vertices, joined by straight segments, as points `[x, z, 0]`. Distance is 2D
world distance. The legacy origin tuple's third value is a corner's `x`,
not a height (#149), so a dispatched train does not use it.

The boot path keeps the legacy tuple. A session with none of
`BuildTrackPath`, `AssignSchedule` and `BuyTrain` (since #173) runs exactly
as before. An accepted build clears the player's route (below), and so does
a purchase ([buy-orders-v1.md](buy-orders-v1.md)), so a session that builds
or buys but never dispatches runs differently from then on, unless an undo
of the build gives the route and trip back
([undo-orders-v1.md](undo-orders-v1.md)). Movement-path ids: a saved piece keeps its graph index;
a built vertex is `BUILT_PIECE_BASE` (1 000 000) plus its index among all
committed vertices, in commit order.

## Stations on a chain

`Session::station_places` lists two kinds of station (design: *A station is
on a chain*). The first place wins if a station has two.

- **A saved station** whose decoded track link names a piece of the saved
  chain, placed at that piece. A save session derives these from the save:
  `station_links` gives the track slot, the slot gives the graph piece, and
  `station_name` gives the label (`StationAttachment`). A synthetic session
  declares them with `Session::with_station_attachments`, a boot input like
  the site.
- **A station whose connection point a committed path joined**, at that end.
  `TrackSite` station ids are station-record slots.

## `SessionOrder::AssignSchedule {train, stops, dwell_ticks}`

`stops` are station slots. The session checks, in order, and refuses with
`Refusal::Dispatch(reason)`, changing nothing (`Session::check_schedule` runs the same checks without applying, for the client core's Train tool, #178) (text, network, route and
trains). Each check runs over all the stops before the next: every stop is
looked up before any two chains are compared, so a stop on no chain is
`StopNotOnChain` wherever it is in the order.

| reason | when |
|---|---|
| `UnknownTrain {train}` | `train` is not the player's one train's id: 0 at boot, the next after each `BuyTrain` (since #173, [buy-orders-v1.md](buy-orders-v1.md)) |
| `TooFewStops {count}` | fewer than two stops |
| `StopNotOnChain {station}` | the station is on no chain |
| `StopsOnDifferentChains {station}` | the station is on another chain than the first stop's |
| `RepeatedStop {index}` | the leg into stop `index` has length 0: the stop is at the same chain point as the stop before it, or the 2D distance travelled along the chain between them is 0 (consecutive saved pieces whose origins differ only in the value the projection drops). Two points with equal 2D coordinates and track of positive length between them form a valid leg. Added to the design's four |

When accepted:

- The player's train is bound to the chain.
- Its path runs through the stops' points in order, reversing at a stop
  where the order turns back, as saved routes do (`Path::through_points`).
- It dwells `dwell_ticks` at every stop but the last, which has none.
- The current trip ends, and the new trip exists at the order's tick, at
  the first stop, as the boot trip exists at tick 0: a paused session and a
  checkpoint at that tick show it. Its first movement tick is the next
  step.
- A stop's label is the saved station's, or `station <slot>`.
- The competitor keeps its boot path.

**Building clears the schedule** (`orders-v1.md`, design *Dispatch*). An
accepted `BuildTrackPath` ends the player's current trip and unbinds the
train, which runs no further trip until an `AssignSchedule`, or until a
`RemoveLastBuild` of that build gives the route and trip back
([undo-orders-v1.md](undo-orders-v1.md), since #170).

The canonical text, hashed with the other order lines
([session-digest-v1.md](session-digest-v1.md)), is

```text
assign-schedule <train> <n> <slot₁> … <slotₙ> <dwell_ticks>
```

`Session::replay` applies each order through `Session::apply`, so a
replayed log re-validates every schedule at its tick. The attachments are a
boot input: a replay must boot with the same ones.

## Checks

`crates/engine/tests/dispatch_orders.rs` uses the synthetic grid, site and
saved chain of the track-order tests. Saved stations 5 and 6 are on pieces 1
and 2.

- `the_synthetic_dispatch_runs_a_trip_between_the_stations`: the design's
  `A₁ → V → B₀` path, then `AssignSchedule [A, B]` with dwell 5. The route
  starts at A₁ and ends at B₀, with the 2D length, the stops at 0 and the
  end, and the built ids. Ordered at tick 11, the new trip exists at A before
  any step. The train completes a trip credited exactly: one car's fare in
  revenue, and in costs the per-tick cost of its movement ticks (dwell
  included) plus the per-unit cost of the 2D route length, and in cash the
  fare less those costs. The order line
  is in the text.
- `each_refusal_changes_nothing`: each of the five refusals, with the text,
  the route, the network and both trains unchanged; `[5, 0, 9]`, whose first
  two stops are on different chains, is `StopNotOnChain` for 9.
- `building_clears_the_schedule`: after a build the train runs no trip in
  500 ticks; after a schedule it runs one.
- `an_extended_chain_offers_saved_and_built_stations`: the chain's ids and
  the places of stations 5, 6 and B. The distances forward, the reversed
  path from B, a schedule that turns back at B with a five-tick dwell at A
  and at B, a trip, and the labels.
- `a_chain_extended_at_both_ends_keeps_the_saved_pieces`: the chain starts
  at a path's end and runs the saved chain backwards. A station on end piece
  3 stays on the chain and can be scheduled.
- `a_station_at_a_continued_end_stays_on_the_chain`: after the path between
  the stations, a path from the saved chain's end continues it at B. The walk
  takes B's point as the second path's end; B stays on the chain there
  under its merged id, and schedules to B and from B to A run.
- `a_leg_of_length_zero_is_a_repeated_stop`: on a saved chain whose first two
  pieces share a 2D point, stops on those pieces are `RepeatedStop`, also as
  the last leg of three; a schedule to the third piece runs a trip.
- `the_digest_covers_the_schedule_and_replay_revalidates_it`: one stop, the
  stop order or the dwell changes the digest. At the order's tick, before
  any step, schedules `[5, 6, 1]` and `[5, 1, 6]` leave every other line of
  the text equal and have different digests. Replay reproduces the session,
  and an altered schedule is refused at its tick.
- `attachments_are_a_boot_input`.
- `the_fixture_dispatches_between_its_saved_stations` (install-backed;
  self-skips without `RT3_HOME` and `RT3_TRACK_SAVE`): on the private
  fixture, Bath and Gloucester are derived as attachments: Bath (station
  slot 1, track slot 3) on graph piece 2 and Gloucester (station slot 2,
  track slot 8) on piece 7. The schedule between them starts and ends at
  those pieces' chain points and runs a trip.

Each of these mutations fails a test:

- a build that keeps the route;
- no different-chain check;
- a dwell at the last stop;
- the path-to-chain-end link dropped;
- a shared point keeping the built id;
- the dwell left out of the order text;
- no attachments from the save;
- no repeated-stop check;
- no merged id at a shared point;
- no zero-length check on the 2D legs;
- the chain comparison made while the stops are looked up;
- the new trip left to the next step;
- no dwell at an intermediate stop;
- the stops sorted in the order text only;
- a station's track slot taken as its graph piece;
- one unit of cost added to each trip;
- the player's cash left unchanged by a credited trip.

## Not in this slice

- `BuyTrain`, since the fourth slice ([buy-orders-v1.md](buy-orders-v1.md));
- undo (`RemoveLastBuild`, `TrainOnTrack`), since the third slice
  ([undo-orders-v1.md](undo-orders-v1.md));
- footprints and station points from the save's markers;
- `NoCompany`;
- the design's "one graph" agreement between the origin-rule and corner-edge
  graphs, which goes with the footprints slice.

The client core's Train tool drafts the dispatch since #178
([client-core-v1.md](client-core-v1.md)), and the CLI's session log holds it
since #181 (`sim session order`,
[session-checkpoint-v1.md](session-checkpoint-v1.md)).
