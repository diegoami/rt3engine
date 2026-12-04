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
there. Otherwise a click near a leg snaps to an interior contact on the
leg's nearer piece: a start there can be refused, a click while drafting can
be refused where it would have added a bend, and a refusal can name another
point and piece. Everything below is the engine's
**declared** model, not the original's; the original's grade, curvature and
snapping rules are open (gaps G4 and G8).

## Dependencies (C2's check)

`cargo tree -p client-core --edges normal`, path suffixes shortened:

```text
client-core v0.1.0 (path)
└── engine v0.1.0 (path)
    └── rt3-kit v0.1.0 (path)
```

No graphics or window crate. `the_core_depends_on_no_graphics_or_window_crate`
pins the manifest's one dependency.

## Declared constants

| Constant | Value | Rule |
|---|---|---|
| `CLICK_SLOP_PX` | 8 px | a press whose pointer never moves farther than this from the press point, release included, is a click; otherwise it is a drag, even if released back at the press point |
| `DOUBLE_CLICK_MS` | 400 ms | a second click this soon after the first (release to release) and within 8 px completes a double click |
| `SNAP_RADIUS_PX` | 16 px | a click this close to a target snaps to the nearest |
| `MAX_TURN_DEGREES` | 45° | sharpest turn at a vertex (`TooSharp`) |
| `MAX_GRADE` | 5 % | steepest grade between consecutive samples (`TooSteep`), red above it |
| `EASY_GRADE` | 2 % | green up to it, yellow above |
| sample spacing | `BUILD_STEP_UNITS` (30 units) | grade samples along each segment |
| zoom levels | Z0 1 or 2, Z1 8, Z2 32 (default), Z3 64 px per cell | pixel thresholds become world units as `92 / px_per_cell` per px |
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
- **View.** `Zoom{steps, anchor}` changes the level (clamped to Z0–Z3) and
  keeps the anchor at the same screen place; `Pan{dx, dz}` moves the content
  by that distance, so the centre moves the opposite way.
- **Snapping.** A click snaps to the nearest legal target within 16 px: a
  chain end, an unattached station's connection point, or a free end of a
  path this tool committed. Only when none is in range does it snap to the
  nearest interior contact (an interior piece, an extended chain end, a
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
  it), `TooSteep` (heights sampled at most 30 units apart, so a steep
  interval between flat ends counts), `TooSharp`, `TooShort` / `TooLong`,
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

## Not in this slice

`NoCompany`, the Train tool, dispatch, undo, panels, the scene builder and
persistence. `BuildTrackPath` is an engine session order since #164; the
core's order drafts are not yet sent to a session by a host. The host's
world (targets, water, heights, footprints) is a trait: the track-tool
tests implement it synthetically, and `Session::track_world()` implements
it for a session (`tests/session_orders.rs`).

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
segments (a unit test pins its degenerate and collinear cases).
