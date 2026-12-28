# Client core, version 1 (milestone 9, claim C2, first slice)

`crates/client-core` is the presentation-free core of the client
([design](../m9-client-ui.md), sections 1, 2 and 4; issue
[#157](https://github.com/diegoami/rt3engine/issues/157)). It has no
graphics, window, threads, wall clock or file access: hosts send it input
events whose pointer positions are already world points `[x, z]` and whose
timestamps come from the host's clock. Since C5's first slice
([#164](https://github.com/diegoami/rt3engine/issues/164)) the track types,
the thresholds, the validation rules and the topology bookkeeping live in
the engine (`engine::track`, [track-orders-v1.md](track-orders-v1.md)); the
client core re-exports them and keeps the recogniser, the view, drafting
and snapping. The rules below are unchanged for a world that declares no
saved legs. Since the owner's decision on PR #165 (round 3), a world that
declares them (`TrackWorld::saved_legs`, the session's world does) adds
each leg as an interior snap candidate. Legal targets still win: a click
with a station point, chain end or live end within the snap radius snaps
there. Otherwise the leg is one of the interior candidates (with committed
paths' interiors), and the nearest one within the snap radius wins; with
none in range the click is a free end (at Close zoom a click 30 units beside
a saved leg is one). When the leg wins, the click snaps
to an interior contact on the leg's nearer piece: a start there can be
refused, a click while drafting can be refused where it would have added a
bend, and a refusal can name another point and piece. A committed path
nearer the click wins over the leg. Everything below is the engine's
**declared** model, not the original's; the original's grade, curvature and
snapping rules are open (gaps G4 and G8).

## Dependencies (C2's check)

`cargo tree -p client-core --edges normal`, path suffixes shortened:

```text
client-core v0.1.0 (path)
├── engine v0.1.0 (path)
│   └── rt3-kit v0.1.0 (path)
└── rt3-kit v0.1.0 (path)
```

No graphics or window crate. `the_core_depends_on_no_graphics_or_window_crate`
pins the manifest's two dependencies, both workspace crates. `rt3-kit` (the
formats, already under `engine`) became direct in C4 slice 2 (#189): the
scene from a session reads the saved pieces' corners from the save's track
collection (`session_scene::SavedTrack::from_collection`).

## Declared constants

| Constant | Value | Rule |
|---|---|---|
| `CLICK_SLOP_PX` | 8 px | a press whose pointer never moves farther than this from the press point, release included, is a click; otherwise it is a drag, even if released back at the press point |
| `DOUBLE_CLICK_MS` | 400 ms | a second click this soon after the first (release to release) and within 8 px completes a double click |
| `SNAP_RADIUS_PX` | 16 px | a click this close to a target snaps to the nearest |
| `MAX_TURN_DEGREES` | 45° | sharpest turn at a vertex (`TooSharp`) |
| `RED_GRADE` | 6 % as the original shows grades, a slope of 0.35 (5 % of true slope until 2026-12-28) | red above it; since milestone 10 claim C6 a band only, never a refusal (formerly `MAX_GRADE` and `TooSteep`) |
| `EASY_GRADE` | 3 % as shown, a slope of 0.18 (2 % of true slope until 2026-12-28) | green up to it, yellow above |
| sample spacing | `BUILD_STEP_UNITS` (30 units) | grade samples along each segment |
| zoom levels | Z0 1 or 2, Z1 8, Z2 32 (default), Z3 64 px per cell; since 2026-12-16 also Z4 128 and Z5 256 (milestone 10 C1, [raster3d-v1](raster3d-v1.md)) | pixel thresholds become world units as `92 / px_per_cell` per px |
| length bounds | `MIN_TRACK_LENGTH ..= MAX_TRACK_LENGTH` (2 to 100,000 units) | `TooShort` / `TooLong`, from `engine::orders` |

## Rules

- **Clicks.** Only the primary button clicks; a right click cancels, the
  middle button is the host's pan. A double click emits `Click{1}` on the
  first release and `Click{2}` on the second; a third click starts a new
  pair. The click's point is the press point. One pointer at a time.
  Cancelling (Esc, a right click, the host's `Cancel`) and changing tool
  forget the press in flight and the last click, so only a fresh click acts
  after them. A pan or zoom changes how world points map to pixels, so it
  forgets the last click and turns a press in flight into a drag: no click
  or double click spans a view change.
- **View.** `Zoom{steps, anchor}` changes the level (clamped to Z0-Z3; to
  Z5 since 2026-12-16) and keeps the anchor at the same screen place;
  `Pan{dx, dz}` moves the content by that distance, so the centre moves the
  opposite way. Since 2026-12-16 (milestone 10 C2) the view also carries the
  camera's turn — a yaw step of 32 (11.25 degrees each) and a pitch preset
  of 5, a new view at the isometric preset, yaw 4 and pitch 1 — and
  `Turn{yaw, pitch}` turns it by whole steps, each table wrapping on its
  own; it is a view change to the recogniser, as a zoom is. A host that
  changes the projection it draws by other means calls
  `ClientCore::view_changed`.
- **Snapping.** A click snaps to the nearest legal target within 16 px: a
  chain end, an unattached station's connection point, or a free end of a
  path this tool committed. Only when none is in range does it snap to the
  nearest interior contact within the same radius (an interior piece, an extended chain end, a
  committed path's end that a later path continued from, any point
  between a committed path's ends, or any point on a saved leg the world
  declares, whose contact is the leg's nearer piece), so that the refusal
  can name it. The saved legs are the session's
  ([track-orders-v1.md](track-orders-v1.md)); a world that declares none,
  as in this crate's track-tool tests, snaps as before.
- **Track tool**, with the design's outcomes (section 10, *each refusal
  reason*):
  - *Start.* A first click outside the map (`OutsideMap`), in water
    (`InWater`) or on an interior contact (`JunctionUnsupported`) is refused
    and the tool stays idle.
  - *Bends.* A click away from targets adds a vertex only if the draft with
    it still meets every rule a commit could not later repair (all geometry
    rules except the end in water and `TooShort`); otherwise it is refused
    with the whole draft's first failing rule for that end (the rule the
    preview shows) and the draft keeps its earlier vertices. A click exactly on the last
    vertex adds nothing.
  - *Commit.* A click on a target commits at once with that end. Any first
    click that commits or is refused has acted for its pair: the second
    click is absorbed, also after an `Enter` in between, so a double click
    on a refused bend does not commit the draft without that bend.
    `Click{2}`, `Enter` and the Commit button commit the draft as it stands;
    a draft of one point commits nothing. A refused commit appends nothing
    and leaves the draft as it was.
  - *Next start.* The end becomes the next start (the design's state
    machine). A free end or a station point is still a chain end, so the
    next draft continues the chain from it (`CommittedEnd`). An end that
    joined a chain end or a committed end is interior once joined: the next
    draft starts on that contact, its preview shows the refusal, and any
    commit from it is refused (`JunctionUnsupported`, or `Unconnected` when
    its far end is free).
  - `Esc`, a right click or leaving the tool drops the draft.
- **Validation**, first failing rule wins, in the design's table order:
  `OutsideMap` (any point), `InWater` (start or end), `CrossesFootprint`
  (a segment touches a footprint polygon, edges included, or lies inside
  it), `TooSharp`, `TooShort` / `TooLong`,
  `SelfOverlap` (non-adjacent segments touch), `Unconnected` (no end
  joins, including when one end is an interior contact),
  `JunctionUnsupported` (an end on an interior contact),
  `LoopUnsupported` (both ends on one chain group, counting the tool's
  commits, or both on one station).
- **Topology bookkeeping.** The tool tracks its own commits: a joined
  station's point is no longer a station target but stays the chain's end,
  an extended chain end and a continued committed end become interior
  contacts, every point between a committed path's ends is a contact, each
  commit merges the groups of the chains its ends touch, and its free and
  station ends become chain ends. The
  session re-checks every applied path with the same validator against its
  own network ([track-orders-v1.md](track-orders-v1.md)).

## The Train tool, dispatch and undo (second slice, #178)

The core's other tools produce the session's other orders
([dispatch-orders-v1.md](dispatch-orders-v1.md),
[buy-orders-v1.md](buy-orders-v1.md), [undo-orders-v1.md](undo-orders-v1.md)).
Each draft maps to its session order with `OrderDraft::to_session_order`.

**One judge.** The core judges a schedule, a purchase and an undo with the
engine's own checks, so a draft it emits is one the session accepts, and a
refusal it records is the session's:

- `Session::check_schedule`: the dispatch refusals, in the session's order;
- `check_purchase`: the M6 name rules;
- `Session::check_undo`: `NothingToRemove`, then `TrainOnTrack`.

`Session::apply` runs the same checks. The host's session is a second trait,
`DispatchWorld`: the player's train id, the stations on chains and the two
session checks. `Session` implements it.

**One message area.** `ClientCore::last_refusal` is the engine's
`session::Refusal` (`Track`, `Dispatch`, `Buy`, `Undo`), so S13 shows any
tool's refusal. The next order clears it. `Dispatch`, `Buy` and `Undo` are
the session's own checks. `Track` is the Track tool's refusal of a gesture,
in the shared type: the tool judges the snapped path, so it is not always
what the session would make of the raw point. A click one unit off a saved
leg snaps onto the leg and is refused in the core, while the session would
take that point as a free end. The Close-zoom fixture in
`tests/session_orders.rs` is the example: saved pieces 60 units apart, and a
click one unit beside the midpoint of the leg between them.

**The Train tool** (`Tool::Train`; design state machine `TrainPick →
Schedule (S10) → Dispatch` and `Buy (S11) → Schedule`). S10 and S11 are
panels, so the tool is driven by panel actions on `ClientCore`, not by
pointer gestures. Each action is ignored in another tool.

| action | effect |
|---|---|
| `pick_train(id)` | Schedule for that train, no stops |
| `offered_stops(world)` | every station on a chain until a first stop is chosen, then only the stations on that stop's chain; nothing if the first stop is on no chain any more (an undo removed its track), until it is removed; empty with no train picked |
| `add_stop(slot)`, `remove_last_stop()`, `set_dwell(ticks)` | edit the schedule; the dwell starts at `DEFAULT_DWELL_TICKS` (5) |
| `dispatch(world)` | `AssignSchedule {train, stops, dwell_ticks}` and back to `TrainPick`, or the session's `Dispatch` refusal with the schedule kept; nothing with no train picked |
| `buy(locomotive, cars, world)` | `BuyTrain` and Schedule for the bought train, which takes the next id (owner decision on #173), or a `Buy` refusal |

The core does not refuse a stop when it is added: `dispatch` judges the
whole schedule, as the session does. A tool change drops the pick and the
stops.

**Undo** (`ClientCore::undo(world)`) is the Undo button. The host maps
`Ctrl+Z` to it, as it maps the other buttons; the recogniser gives no
gesture for keys other than `Enter` and `Esc`. It works from any tool.

- If the session would accept the undo, it emits `RemoveLastBuild` and
  drops the track draft (and with it the continuation from the last
  commit). It also drops the recogniser's press and last click, so the next
  click starts a draft instead of pairing with the click before the undo.
  Finally it removes the core's last committed path from its own network
  (`Network::without_last`). For a core and session kept in step (the host
  contract below), later snapping agrees with the session's network again.
- Otherwise it records the `Undo` refusal and emits nothing. The draft, the
  recogniser and the network are kept.

**Host contract.** The core's network holds the paths the core committed,
less those it undid. It agrees with the session's network only under three
conditions:

- the core and the session start together, with no path built before;
- the host applies each draft to the session as it is produced, in order;
- the host is the only writer of the session's track.

A core started over a session with earlier paths can draft a path the
session refuses: a join named on the core's network, which the session
judges `JoinMismatch`. A session changed by another writer can make undo
remove different paths from the two networks. The session still judges
every order, and a refused one changes nothing there. For a session that
has history (a resumed one) the host calls `ClientCore::adopt_session`
first (#197): the core's network becomes a copy of the session's, so its
snapping, its refusals and its undo are those of the session's paths.
`a_core_that_adopts_a_session_is_in_step_with_its_history`
(`tests/session_orders.rs`) pins it: an adopting core refuses to lay over
the session's path, a core that did not adopt drafts it and only the session
refuses, and after an undo both accept the same drawing again; without the
adoption it goes red. The contract is on `ClientCore`'s documentation too.

## The message table (#144)

`client_core::messages::TABLE` is the `id → reason` table of the design's
section 6. A row names a reason (an engine refusal's `name()`, the client's
`NoCompany`, or a label) and gives either an `RT3.lng` string id with how
close it is, or the client's own English:

| Kind | Rows |
|---|---|
| Same condition (`Fit::Same`) | `NoCompany` 335, `TrainOnTrack` 423, and the labels `UndoTip` 2044, `UndoLabel` 3451, `RotateMapClockwise` 1803, `RotateMapCounterclockwise` 1804, `RadarClick` 1783, `GradeLegend` 2857, `RotateBuildingAuto` 2207, `RotateBuildingKeys` 2208 |
| Nearest original (`Fit::Near`) | `InWater` 737 (the original refuses a track that begins or ends in water), `Unconnected` 2575 (the original lets a first track stand alone), `TooFewStops` and `StopsOnDifferentChains` 1355 (worded for buying a train), `StopNotOnChain` 3091 |
| The client's own (`Source::Own`) | `OutsideMap`, `CrossesFootprint`, `TooSharp`, `TooShort`, `TooLong`, `SelfOverlap`, `JunctionUnsupported`, `LoopUnsupported`, `JoinMismatch`, `HorizonNotRaised`, `NothingToRemove`, `UnknownTrain`, `RepeatedStop`, `BadLocomotiveName`, `BadCarName` |

The table holds ids and the client's own strings only; the original text is
read from the installation at run time and is never committed. The strings
were found by reading `RT3.lng` for the condition each refusal states; where
a refusal has no equivalent (a keyword search of the file found no message
for a bend that is too sharp, a segment that is too steep or track that
crosses a building, only the `Invalid building location` texts, 190 to 2906,
for placing a building), the row is the client's. That is a search, not a
proof that the original has none: the table can gain a row if one turns up. The generic *You are unable to place your
track at that location* (2941) is available as a lead line; no row uses it.

`tests/messages.rs` checks that every engine refusal has a row and no row is
stale (the four refusal enums carry a `name()` for it), and, install-backed
(`RT3_HOME`, self-skipping), that every original id exists in `RT3.lng` with
the placeholder count its row expects. It goes red on an id the file does not
have and on a row whose string takes arguments the table does not. The table
has 31 rows, 15 of them original ids.

## Not in this slice

`NoCompany`, panels, the scene builder and the host's persistence (C4), with
native save, quit and resume (C6). Since #181 the session log can hold every
order the core drafts, and `rt3ctl sim session order`
([session-checkpoint-v1.md](session-checkpoint-v1.md)) commits one given in
its log form. No host is wired to it yet: the CLI's tests build the order
arguments themselves. The host's worlds are traits: the
track-tool tests implement the track world synthetically, and a `Session`
provides both (`Session::track_world()` and `DispatchWorld`;
`tests/session_orders.rs`, `tests/train_tool.rs`).

## Tests

`crates/client-core/tests/track_tool.rs` (fixture-free) drives every
refusal through input events and checks the outcome, `last_refusal`, the
draft and the order list afterwards: the design's synthetic sequence (track
part) and its `Unconnected` mirror, the `Click{2}` and `Enter` variant, the
Commit button, `Esc` and tool changes, a click right after cancelling,
refused starts, each rule with its payload (footprint slot, type and
provenance; a steep interior interval; a sharp bend refused at its click),
the snap radius at Z1 and Z3, legal targets over nearer interior pieces,
junctions and the `Unconnected` precedence, the absorbed click of a refused
snap and of a refused bend (with an `Enter` in between), a repeated vertex,
a tool change mid-gesture, a pan or zoom between clicks or during a press,
a refused bend naming the whole draft's first rule, extending a chain end, a continued path end and
a point inside a committed path as contacts, a station point reached
through its station, the rubber-band preview, and a loop closed after two
chains are joined by clicks. Footprint refusals carry both provenances. Unit tests in `input.rs` and
`view.rs` cover the recogniser and the view.

Mutations checked to fail a test: no group merge on commit, a snap radius
fixed in world units, grade from segment ends only, cancel or a right click
keeping the last click, bends not validated, interior contacts preferred to
targets, starts not validated, only snap commits absorbing, `Enter` clearing
the absorption, no contacts inside committed paths, repeated vertices
added, a tool change keeping the recogniser's state, a station end treated
as used, a view change keeping the last click or the press, a refused bend
naming the prefix's rule, and `segments_intersect` ignoring point
segments (a unit test pins its degenerate and collinear cases). Added with
#159: no release-distance check on a press with no move (a press released
24 units away at Z2 is not a click, 23 is), the double-click distance
compared with 8 world units instead of 8 px (23 units at Z2 is `Click{2}`,
24 is `Click{1}`), and a double-click window of 401 ms (`input.rs`). Added
with #185: a core that keeps its old network after an accepted undo while
the rebuilt one still holds a path (`train_tool.rs`,
`a_refused_undo_keeps_the_track_state` meets `CommittedEnd { path: 1, end: 1 }`
at the undone spur's end instead of a free end).

`crates/client-core/tests/train_tool.rs` (fixture-free) drives the Train
tool, the purchase and undo against a `Session`. The host applies each draft
as it is produced.

- `the_design_sequence_yields_exactly_three_orders` (design section 4,
  synthetic scenario):
  - Track tool clicks `A₁`, `V`, `B₀` with the absorbed `Click{2}`, then the
    Train tool, a purchase, stops A then B, dwell 5, and Dispatch;
  - the orders are exactly `BuildTrackPath`, `BuyTrain` and
    `AssignSchedule {train: 1, stops: [0, 1], dwell_ticks: 5}`, and the
    session's log holds the same three;
  - S10 offers stations 5, 6, A and B, then only A and B once A is chosen;
  - the bought train runs, and replay of the log reproduces the digest.
- `dispatch_refusals_are_the_sessions`: `TooFewStops`, `StopNotOnChain`,
  `StopsOnDifferentChains`, `RepeatedStop` and `UnknownTrain` through the
  core. Each emits no order, keeps the schedule and train, sets
  `last_refusal`, and is what `Session::apply` gives for the same order.
  Nothing is dispatched before a train is picked.
- `a_bad_purchase_is_refused_and_a_good_one_picks_the_next_id`: purchases
  are ignored outside the Train tool, and bad names are refused with no
  order. A good purchase picks train 1, and once the session has applied
  it, a second picks train 2.
- `the_first_click_after_undo_starts_a_draft`: a path ended by a single
  click on B's point, then an undo. A click on B's point 200 ms later starts
  a draft joined to station B, instead of pairing with the click before
  the undo.
- `no_stop_is_offered_after_the_first_stops_chain_is_undone`: with A
  chosen as the first stop, an undo of the path A–B leaves no stop offered.
  Removing A offers stations 5 and 6 again.
- `a_set_dwell_reaches_the_log` (#180): dwell 17 is kept through a refused
  dispatch, and the accepted dispatch logs `dwell_ticks: 17` in the session.
- `a_refused_undo_keeps_the_track_state` (#180): two builds (A–B, then a
  spur from B's end), the spur undone, so the core's network has been
  rebuilt by an accepted undo, and train 0 dispatched on A–B. From the
  Track tool, with a live draft started on A–B's end, the undo is
  `TrainOnTrack` and emits nothing. The draft is kept, and the next click
  inside the double-click window pairs with the last one: it returns nothing,
  where a reset recogniser would refuse it as too short. A fresh draft
  starts on the same committed end as before the refusal.
- `undo_follows_the_session`:
  - `NothingToRemove` before any build;
  - after the path, a click on `A₁` meets the path's end. After the undo
    (`RemoveLastBuild`, draft dropped) the session's text is the boot text
    but for the order lines, and the click joins station A again;
  - under a dispatched train, the undo is `TrainOnTrack` with no order.

Mutations checked to fail a test:
- the core keeping its last commit after an undo, an unchecked undo, and an
  undo keeping the draft;
- a purchase picking the current id;
- no narrowing of the offered stops, no return to `TrainPick` after a
  dispatch, a refused dispatch clearing the stops, and the dwell lost in
  `to_session_order`;
- no `TrainOnTrack` in `Session::check_undo`, and refusals not recorded;
- the recogniser kept through an undo, every station offered after a
  first stop's chain is undone, and every purchase picking train 1;
- `set_dwell` keeping the default; an undo that drops the draft, the
  recogniser and the core's last commit before its check, or only resets
  the recogniser before it; and an accepted undo that discards the core's
  whole network (#180).
