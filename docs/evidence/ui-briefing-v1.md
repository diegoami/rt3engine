# The briefing and the overview map (#311)

A fresh objective scenario opens paused with its briefing over the map;
the side panel has a button for each of the objective's towns and an
overview map of the whole terrain with the camera's footprint on it. This
is UI task 2 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)), on the
layout and input contract of [#310](ui-layout-v1.md); it does not change a
milestone claim and does not close
[#286](https://github.com/diegoami/rt3engine/issues/286).

## What the window shows

- **The briefing.** A sheet over the top of the viewport, shown when a
  fresh objective scenario opens (paused, no orders yet) and by the
  Briefing control in the top bar; Start dismisses it. It names the
  scenario (the map's own name), gives the objective in the engine's
  words and its three deadlines, says whether the clock is paused, and
  names the next step (declared wording). The sheet takes the pointer for
  itself; the world around it stays live.
- **The objective's towns.** A button for each, in the panel under the
  objective's text. A click focuses the town: the view's centre becomes
  the town at the play zoom (32 pixels a cell), from farther out or from
  closer in. The town focused last is the selected place, and its button
  and its mark are highlighted.
- **The overview map.** A small picture of the whole terrain — water, and
  land shaded from its lowest to its highest point, north up — in the
  panel where there is room for it, with the objective's towns marked and
  named and the outline of the ground the viewport shows drawn on it. A
  click moves the view's centre to that point at the same zoom; a drag
  follows the pointer; a press on a town's mark focuses the town.

## The rules

- **Only the view changes.** Focusing a town, navigating the overview,
  showing or hiding the briefing and switching the projection change
  neither the simulation tick, the order log nor the selected place.
- **The chrome's gestures are the chrome's.** A gesture that begins on a
  town's button, on the overview or on the briefing's sheet is not the
  world's: the world sees no press, no pan and no click. A world gesture
  that crosses the overview or the sheet stays the world's, as it does
  across any control.
- **A press on a town's mark focuses that town**; the drag that follows
  moves nothing, so the view stays centred on the town.

## The layout

At 800 × 600, with an objective's towns (the rectangles are those the
Windows run below clicks):

| control | x | y | w | h |
|---|---|---|---|---|
| Briefing, in the top bar after 3D | 410 | 3 | 110 | 22 |
| Start, on the briefing's sheet | 92 | 226 | 74 | 22 |
| The briefing's sheet | 84 | 40 | 440 | 216 |
| The towns' buttons | 616 | 288 | one row where both fit with a 4-pixel padding, else one under the other | 22 |
| The overview map | 616 | 330 | 176 | 176 × (rows − 1) / (cols − 1), from 24 to 176 |

The objective's text and the towns' buttons take a fixed room, so the
overview and the outcome do not move with the length of a town's name. The
overview is drawn only where the panel has room for it above the message
bar; at 640 × 480 it is not, and the towns' buttons are there all the
same. Since #313 the overview keeps the room the outcome's two lines
need: it is cut shorter, to no less than 96 pixels, or left out where the
window is too short. The briefing's control lengthened the top bar, so
the smallest session window is 528 × 320 (it was 480 × 320 in #310).

## Checks

No display, no private fixture, cannot skip
(`cargo test -p rt3play --lib --test window_briefing`):

| test | what it pins |
|---|---|
| `the_paused_opening_shows_the_briefing_and_the_towns` | a fresh objective scenario opens paused with its briefing; a button for each town and a mark for each on the overview; Start dismisses the briefing, which is drawn over the world and nowhere else; the clock stays paused; a click where the sheet is reaches no world until it is dismissed, and the same click is the world's after |
| `a_town_button_focuses_the_town_and_leaves_the_session_alone` | each town's button centres the view on the town at the play zoom, from the overview zoom and from the detail zoom, and marks it selected; the tick, the orders and the digest are unchanged; a town the objective does not name is refused |
| `switching_projection_or_inspecting_the_objective_changes_nothing_but_the_view` | the view controls and the `V` key, the Briefing control and Start change neither the tick, the order log, the digest nor the selected place |
| `the_overview_moves_the_view_and_reaches_no_world_input` | a click on the overview moves the view's centre to that point at the same zoom; a press on a town's mark focuses the town; a drag follows the pointer and selects nothing it passes; a press on the overview dragged into the world neither pans nor clicks; a world gesture that crosses the overview pans and navigates nothing, and its release over the overview is no click |
| `the_window_frame_shows_the_overview_and_the_camera_footprint` | the world is drawn in the viewport as its host draws it; each town's mark is on the overview; the footprint is drawn there, surrounds the view's centre and moves with the view |

In the library (`src/chrome.rs`):
`the_briefing_is_opened_and_closed_by_its_controls_and_takes_its_own_clicks`,
`a_gesture_on_the_overview_navigates_and_takes_no_world_input`,
`the_overview_shows_the_map_the_towns_and_the_camera_footprint` (the
briefing's Start button is drawn on its sheet, not under it),
`a_window_too_short_for_the_overview_has_none`, and the layout tests
`the_layout_drawn_is_the_layout_hit_tested` and
`the_baseline_window_lays_its_controls_out_at_fixed_pixels` (now with the
briefing and the towns).

**Made to fail first.** Each mutation was applied, the tests run, and the
sources restored (41 library and 5 integration tests pass again
afterwards). The library tests run first, so a mutation the library
caught was not carried on to the integration tests.

| mutation | tests that went red |
|---|---|
| a town's button does nothing | `a_town_button_focuses_the_town_and_leaves_the_session_alone`, `switching_projection_or_inspecting_the_objective_changes_nothing_but_the_view` |
| the briefing's controls do nothing | `the_paused_opening_shows_the_briefing_and_the_towns`, `switching_projection_or_inspecting_the_objective_changes_nothing_but_the_view` |
| focusing a town does not zoom | `a_town_button_focuses_the_town_and_leaves_the_session_alone` |
| focusing a town does not centre it | `a_town_button_focuses_the_town_and_leaves_the_session_alone`, `the_overview_moves_the_view_and_reaches_no_world_input` |
| the overview names no town | `a_gesture_on_the_overview_navigates_and_takes_no_world_input` (library) |
| a drag over the overview does not follow the pointer | `a_gesture_on_the_overview_navigates_and_takes_no_world_input` (library) |
| the briefing's sheet takes no pointer | `the_briefing_is_opened_and_closed_by_its_controls_and_takes_its_own_clicks` (library) |
| the briefing's button is not drawn | `the_overview_shows_the_map_the_towns_and_the_camera_footprint` (library) |
| no footprint is shown | `the_window_frame_shows_the_overview_and_the_camera_footprint` |
| a point of the overview moves nothing | `the_overview_moves_the_view_and_reaches_no_world_input` |

The last one was found by looking: the first build drew the briefing's
sheet over its own Start button. The check that the button is drawn on the
sheet was added, and went red under the mutation that leaves it out.

## The native Windows run (2026-12-20)

Recorded by the implementer on the owner's Windows host: Windows 11 Home
26H2 (10.0.26300), 1920 × 1080 at 96 DPI, rustc 1.100.1 of the
`stable-x86_64-pc-windows-gnu` toolchain, a release build, the branch of
the change.

1. A fresh *Go West!* pair, as in [ui-layout-v1.md](ui-layout-v1.md):

   ```powershell
   rt3ctl.exe sim session init --checkpoint <pair>\session.json --log <pair>\orders.jsonl --map "Go West!" --months 324 --seed 7 --path <RT3_HOME>
   ```

   ```json
   {"date":"January 1840","finished":false,"horizon_months":324,"month":0,"orders":0,"outcome":"pending","state_sha256":"9c372beb9d17d658c6f1ca53586148759c539d1900991acfc6e18605013461f5","tick":0}
   ```

2. The window over the pair at 800 × 600. Its first frame, written by
   `--screenshot` (a viewing aid, not committed), shows the briefing over
   the map — `GO WEST!`, `CONNECT BOSTON AND BUFFALO`, the three
   deadlines, `THE CLOCK IS PAUSED. CLICK A TOWN NAME IN THE PANEL TO FIND
   IT, THEN BUILD A STATION BESIDE IT (F4).` and Start — the panel with
   the tools, the objective, the `BOSTON` and `BUFFALO` buttons, the
   overview map with both towns marked, and the outcome.

3. **Input with the real mouse pointer.** A PowerShell script
   (`SetCursorPos` and `mouse_event`) brought the window to the front and
   clicked, in order: Start, the Boston button, the Buffalo button, the
   middle of the overview map, the Briefing control, Start again. After
   each click it read the window title and captured the window.

   The title after every click, the opening included:

   ```
   rt3play - Paused (P to run) | January 1840 | 3D view (yaw 45 deg, pitch 30 deg) | tick 0 month 0 | Select tool | 0 order(s) | objective: connect Boston and Buffalo: gold by 1856, silver by 1861, bronze by 1866 | outcome: pending
   ```

   Every click changed the captured frame, and the frames show what each
   did:

   | click | the frame after it |
   |---|---|
   | Start | the sheet is gone; the clock is still paused |
   | Boston | the view is centred on Boston at the play zoom, its label over the town; the Boston button and its mark are highlighted; the footprint is a small outline at the east edge of the overview |
   | Buffalo | the view is centred on Buffalo at the play zoom; the Buffalo button and its mark are highlighted; the footprint is at the west edge of the overview |
   | the overview map | the view has moved to the middle of the map at the same zoom, and the footprint with it |
   | Briefing | the sheet is shown again, over the moved view |
   | Start | the sheet is gone again |

   Closing the window printed `frames 571 tick 0 orders 0`.

### What this run does not show

- The real pointer at other window sizes; the layout and the input rules
  are checked without a display at 800 × 600, 1280 × 800 and 640 × 480.
- The footprint at the opening zoom: the view is larger than the map
  there, so its outline lies off the overview.
- A second host.

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#317](https://github.com/diegoami/rt3engine/pull/317) at
`b020ab0`, merge commit `53a3cd4`.

| done-when (#311) | closed by |
|---|---|
| from the paused opening, visible controls locate Boston and Buffalo without coordinates or a separate map | `the_paused_opening_shows_the_briefing_and_the_towns`, `a_town_button_focuses_the_town_and_leaves_the_session_alone`, `the_overview_moves_the_view_and_reaches_no_world_input`; the Windows run: Start, the Boston and Buffalo buttons, and the overview map |
| switching projection or inspecting the objective does not change the simulation tick, order log or selected place | `switching_projection_or_inspecting_the_objective_changes_nothing_but_the_view`; the Windows run: the title after every click |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (77 test binaries, 658 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `b020ab0`.
