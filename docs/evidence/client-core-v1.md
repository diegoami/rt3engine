# Client core, version 1 (milestone 9, claim C2, first slice)

`crates/client-core` is the presentation-free core of the client
([design](../m9-client-ui.md), sections 1, 2 and 4; issue
[#157](https://github.com/diegoami/rt3engine/issues/157)). It has no
graphics, window, threads, wall clock or file access: hosts send it input
events whose pointer positions are already world points `[x, z]` and whose
timestamps come from the host's clock. Everything below is the engine's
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
| `CLICK_SLOP_PX` | 8 px | a press and release this close is a click; a drag farther is not |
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
- **View.** `Zoom{steps, anchor}` changes the level (clamped to Z0–Z3) and
  keeps the anchor at the same screen place; `Pan{dx, dz}` moves the content
  by that distance, so the centre moves the opposite way.
- **Track tool.** The first click starts a draft, snapped or free. A click
  away from targets adds a vertex. A click on a target (a chain end, an
  unattached station's connection point, or the end of a path this tool
  committed) commits at once with that end, and the second click of its
  pair is absorbed, also when the commit is refused. `Click{2}`, `Enter` and
  the Commit button commit the draft as it stands; a draft of one point
  commits nothing. `Esc`, a right click or leaving the tool drops the draft.
  After a commit the end becomes the next start. A refused commit appends
  nothing and leaves the draft as it was.
- **Validation**, first failing rule wins, in the design's table order:
  `OutsideMap` (any point), `InWater` (start or end), `CrossesFootprint`
  (a segment touches a footprint polygon, edges included, or lies inside
  it), `TooSteep`, `TooSharp`, `TooShort` / `TooLong`, `SelfOverlap`
  (non-adjacent segments touch), `Unconnected` (no end joins),
  `JunctionUnsupported` (an end on an interior piece, or on a chain end a
  committed path already extended), `LoopUnsupported` (both ends on one
  chain, counting the tool's commits, or both on one station). An interior
  piece is snapped like a target so that the refusal names it.
- **Topology bookkeeping.** The tool tracks its own commits: a joined
  station is no longer a target, an extended chain end becomes interior, and
  each commit's ends become new chain ends unless they extend one. The
  engine's validator (C5) will re-check against the session's graph.

## Not in this slice

`NoCompany`, the Train tool, dispatch, undo, panels, the scene builder and
persistence; turning `BuildTrackPath` into an engine session order (C5). The
host's world (targets, water, heights, footprints) is a trait the tests
implement synthetically.

## Tests

`crates/client-core/tests/track_tool.rs` (fixture-free): the design's
synthetic sequence (track part), its `Unconnected` mirror, the `Click{2}` and
`Enter` variant, the Commit button, `Esc` and tool changes, leaving through a
station, a junction end, the absorbed second click of a refused snap, the
rubber-band preview, each refusal by name, the table order, loops through
committed paths. Unit tests in `input.rs` and `view.rs` cover the recogniser
and the view.
