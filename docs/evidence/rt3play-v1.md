# rt3play — the live window host (M9 C4, slice 4, #196)

`rt3play` shows a scenario's frame in a native window and turns mouse and
keyboard into the client core's `InputEvent`s. C4 says the live window may
use another backend and **is not hash-checked**; this slice draws with the
same integer `raster2d` path the offscreen command hashes and blits it, so
what the window shows is checked in two parts: the host's logic without a
window (tests below), and the owner's screenshot on native Windows
([m9-windows-run.md](m9-windows-run.md)), which the owner makes.

Design: [m9-client-ui.md](../m9-client-ui.md), *The window host* and
section 4, *Default bindings*. Route: decision
[0005](../decisions/0005-m9-render-route.md) (native Windows build; CPU
framebuffer first).

## What it is

Two halves in one crate, `crates/rt3play`:

- **The library** (`rt3play`): no window, no clock, no file access, no
  dependency beyond `client-core` and `raster2d`.
  - `Poll` is what the window reports once a frame: pointer position and
    buttons, the wheel, the keys pressed, the host's time in ms.
  - `Translator::poll` turns polls into `InputEvent`s: a press or release
    as `PointerDown`/`PointerUp` with `t_ms`, a move as `PointerMove`, the
    wheel as `Zoom{±1}` anchored at the pointer, a primary or middle drag
    as `Pan` (the grabbed world point stays under the pointer), the arrow
    keys as `Pan` of 32 frame pixels, `+`/`-` as `Zoom` about the view's
    centre, Enter, Esc and other keys as `Key`.
  - `screen_to_world` is the inverse of `raster2d`'s projection (north up:
    larger `z` is higher on the screen); `camera`, `view_for` and `draw`
    are the one path from a view to a frame; `pixels` packs a frame as the
    `0x00RRGGBB` words a window blits.
  - `apply_to_view` applies `Zoom` and `Pan` to the core's `ViewState`.
    Every other event is for the tools, which need a session: C5, not in
    this slice.
- **The binary** (`rt3play`): the only code that touches `minifb`. It
  polls the window, calls the translator, redraws when the view changed
  and blits the frame.

```
rt3play [--scenario <file>] [--size <width>x<height>] [--screenshot <output.png>] [--frames <n>]
```

(Since [ui-launch-v1.md](ui-launch-v1.md), `rt3play` without a scenario or a
pair opens the launcher, and `--demo` shows the committed scenario. The
runs recorded below without `--scenario` are reproduced with `--demo`.)

With no `--scenario` it shows the committed C4 scenario, at the
scenario's centre and zoom, in an 800 × 600 window (the original game's
`engine.cfg` size). `--screenshot` writes the first frame shown as a PNG
(the pixels the window was given, not an operating-system capture).
`--frames` closes the window after *n* frames (a smoke run). A window that
cannot open (no display) prints a reason and exits 1.

Bindings (declared; design section 4): left or middle drag, or the arrow
keys, pan; the wheel, `+` and `-` zoom. Zoom levels are the core's (2, 8,
32 and 64 px per cell; 1 for the scenario that asks for it). The window
is fixed in size. Closing it ends the program.

## The dependency: `minifb`

Decision 0001, item 5, and decision 0005, item 5: a new crate is justified
in its change, with the transitive tree reported. The one new dependency is
`minifb` 0.29 (MIT OR Apache-2.0), with `default-features = false` and
the `x11` feature (the Linux development backend; Windows uses its
native backend).

Why: a window with a `u32` pixel buffer, the pointer, the wheel and the
keys, and nothing else. `raster2d` already produces the pixels, so a GPU
API would add a layer between the two for no gain at this slice, and the
design chose a CPU framebuffer first (`m9-client-ui.md`, *The window host*).
The alternative weighed was `winit` with `softbuffer`: more capable
(resizing, IME, touch events, Wayland), and with a tree of 18 crates on
Windows (measured with `winit 0.30` and `softbuffer 0.4`, `x11` and
`rwh_06` features only) against 4 here. Those features are not needed for slice 4, and
the host's input translation is behind the library, so replacing the
window crate later changes only `main.rs`. Reversible; not a design
commitment for the later GPU or 3D layer.

Transitive tree of `rt3play`'s normal dependencies (from
`cargo tree -p rt3play --target <triple> -e normal`):

| target | crates beyond the workspace |
|---|---|
| `x86_64-pc-windows-msvc` | `minifb 0.29.0`, `raw-window-handle 0.6.2`, `web-time 1.1.0`, `winapi 0.3.9` |
| `x86_64-unknown-linux-gnu` | `minifb 0.29.0`, `raw-window-handle 0.6.2`, `web-time 1.1.0`, `x11-dl 2.21.0`, `libc 0.2.191`, `once_cell 1.21.4` |

On `x86_64-pc-windows-gnu`, `winapi` adds its two import-library crates
(`winapi-i686-pc-windows-gnu`, `winapi-x86_64-pc-windows-gnu`). `x11-dl`
opens the X libraries at run time, so Linux builds need no X development
package. The workspace sets `unsafe_code = "forbid"` for its own crates;
`minifb` is a dependency and is not subject to it, and `rt3play` itself
has no `unsafe`.

`engine`, `rt3-kit` and `client-core` still have no dependency on a window
or graphics crate (`cargo tree -p client-core -e normal` lists only
`engine` and `rt3-kit`, C2's check), and `raster2d` has none either. Only
`rt3play` depends on `minifb`.

Since milestone 10 C3 `rt3play` also depends on `rt3-kit`, which it had for
its tests only: to read the installation's models and textures
(`rt3play::assets`). `rt3-kit` is a workspace crate with no dependency of
its own, so the table above is unchanged
([m10-assets-v1.md](m10-assets-v1.md)). Since 2026-12-24 it has one, `sha2`
([decision 0009](../decisions/0009-sha2-in-rt3-kit.md)).

## Checks

Without a display, no private fixture, cannot skip
(`cargo test -p rt3play`):

- Library (`src/lib.rs`):
  - `screen_to_world_inverts_the_rasteriser_projection`: the centre pixel
    is the view's centre and a projected point maps back within a pixel at
    every zoom; `north_is_up_on_the_screen`.
  - `the_wheel_zooms_about_the_pointer`: the point under the pointer is
    under it after the zoom; one step per wheel poll; none from no wheel or
    from a pointer outside the window. `a_non_finite_wheel_is_ignored`.
  - `a_primary_drag_…` and `a_middle_drag_…`: the grabbed world point
    follows the pointer; `moving_with_no_button_held_does_not_pan`.
  - `a_press_and_release_are_stamped_and_in_order` and
    `the_secondary_button_is_a_secondary_press`: the exact events.
  - `arrow_keys_move_the_view_that_way` (each direction, 32 frame pixels
    a press), `plus_and_minus_zoom_about_the_view_centre`,
    `enter_escape_and_other_keys_reach_the_core_as_keys`.
  - `pixels_pack_the_frame_as_0rgb`.
- Over the committed scenario (`tests/live_view.rs`):
  - `the_live_path_at_the_scenarios_own_view_draws_the_golden_frame`:
    `view_for` and `draw` at the scenario's size give the golden hash
    `be881dbf…bb63`, so the window's path is the hashed path.
  - `the_blitted_buffer_holds_the_frames_pixels`: every word of the
    buffer is its frame pixel, the top byte unused.
  - `panning_and_zooming_change_the_frame`: an arrow, `+` and `-` each
    change the hash, and an unmoved view does not.
  - `every_scenario_zoom_opens_at_that_zoom` and
    `an_undrawable_size_is_refused_with_a_reason`.

What a passing check would have caught, and was broken to see (each went
red on the named tests, then was restored):

- the drag's `Pan` sign reversed: the two drag tests;
- red and blue swapped in `pixels`: `pixels_pack_the_frame_as_0rgb`;
- the wheel anchored at the view's centre instead of the pointer:
  `the_wheel_zooms_about_the_pointer`.

## The live window, on Linux (development evidence only)

**This is not the owner's Windows run and is not claimed as C4's window
screenshot.** It shows the window opens, draws and takes real input; the
claim stays with `m9-windows-run.md`.

On the cloud session's Linux container, under a virtual display
(`xvfb-run`, no window manager), the built binary:

- `rt3play --frames 30 --screenshot live.png` opened an 800 × 600 window,
  drew 30 frames and wrote the frame (exit 0);
- with no display (`DISPLAY` unset) it printed
  `open the window: Failed to create window: XOpenDisplay failed` and
  exited 1;
- driven with real X events (XTEST, through `python-xlib`) and captured
  from the X screen with ImageMagick `import`: the window's pixels equal
  the frame the binary wrote, byte for byte; a wheel-up changed the frame
  (32 → 64 px per cell, about the pointer), a drag of (−100, −50) px moved
  the map by exactly that, an arrow key and a wheel-down each changed the
  frame again.

One `minifb` behaviour found while driving it: its X11 backend counts both
the press and the release of buttons 4 and 5 as wheel movement. A real
wheel notch sends both at once, in one poll, and the translator takes one
step per poll whatever its size, so a notch is one zoom step; two polls
apart (as a slow synthetic driver sends them) they are two steps. The
Windows backend sends one message per notch.

The same crate type-checks for `x86_64-pc-windows-gnu`
(`cargo check -p rt3ctl -p rt3play --target x86_64-pc-windows-gnu
--all-targets`), which is a compile check and not a run.

## The session behind the window (M9 C5/C6, #197, slice A)

`rt3play::SessionHost` (`src/host.rs`) is the client core over a live
`engine::session::Session`, with no window, graphics or clock of its own. It
is the half of #197 that needs no file: the session in memory.

- A `Poll` goes through the `Translator` to input events; the core drafts
  with the session's own `track_world()` (`TrackWorld`) and the session as
  its `DispatchWorld`; the host applies each draft to the session as a
  session order, in the order produced, as the session's only writer (the
  core's host contract). The session's own log (`Session::orders`, each
  with its tick) is the order list; `SessionHost::advance` is the host's
  clock.
- Two host keys the core has no event for: `HostKey::Undo` (`Ctrl+Z`, the
  core's `undo`) and `HostKey::Tool(tool)`. Buttons of the panels are
  methods: `buy`, `pick_train`, `add_stop`, `set_dwell`, `dispatch`, `undo`.
- The message area is `message()`: the session's refusal if it refused a
  draft the core made (the core and session disagree only when the host
  contract is broken), else the core's last refusal. The wording is the
  declared `Debug` form of the reason until the original's strings are
  mapped (M9 gap G10).
- `scene()` and `frame()` draw the session as it is now through
  `client_core::session_scene::scene_input` and the one drawing path.
- `world_to_screen` is the inverse of `screen_to_world`, for the host's
  highlights and for tests.
- A resumed session has history. `ClientCore::adopt_session` (client-core)
  gives the core the session's track network, so the core's snapping,
  refusals and undo are those of the session's paths; `SessionHost::new`
  calls it, and `with_core` takes a core as it is. Tests:
  `a_host_over_a_resumed_session_is_in_step_with_its_history` (rt3play) and
  `a_core_that_adopts_a_session_is_in_step_with_its_history` (client-core);
  without the adoption both go red.
- New dependency: `engine` (this repository's own crate, already below
  `client-core`) and, for tests, `rt3-kit`. No external crate; the tree of
  `minifb` is unchanged.

`crates/rt3play/tests/session_host.rs` (the first seven tests, no display, no private
fixture, cannot skip):

| test | what it pins |
|---|---|
| `polls_over_a_session_yield_the_exact_orders_and_a_replayable_digest` | three clicks, then the Train tool's buy and dispatch, yield exactly `BuildTrackPath`, `BuyTrain` and `AssignSchedule` at ticks 9, 10 and 10; replay over the boot session reproduces the digest; a log without the build, or with the later orders moved a tick, does not |
| `a_refused_path_changes_nothing_and_says_why` | the straight path through the house: no order, digest unchanged, the message names `CrossesFootprint` |
| `undo_removes_the_last_path_and_refuses_when_none_is_left` | `Ctrl+Z` logs `RemoveLastBuild`; a second one logs nothing and says `NothingToRemove` |
| `the_tool_decides_and_the_view_still_moves` | the Select tool lays no track; a tool key selects; the wheel zooms and an arrow pans |
| `the_frame_shows_the_built_path_and_is_repeatable` | the built path changes the frame and is in the scene; the same input draws the same frame |
| `a_host_over_a_resumed_session_is_in_step_with_its_history` | a host over a session with a built path adopts it: the second build is refused by the core, `Ctrl+Z` removes the session's path, and the same drawing is then an order |
| `a_draft_the_session_refuses_changes_nothing_and_the_message_says_so` | a host given a core that does not know the session's path (`with_core`, contract broken): the second build is refused by the session, the digest equals an untouched session at the same tick, and the message says the session refused it |

Failure-first (each mutation made one named test red, then reverted):
skipping `session.apply` in `flush` (3 tests red); ignoring `HostKey::Undo`
(the undo test); ignoring `HostKey::Tool` (4 tests); making `advance` a
no-op (the exact-orders test, through the ticks); hiding the session's
refusal from the message (the session-refusal test).

**Keeping the session** (slice B3a). The host calls an `OrderSink` around
each order: `before` makes the current tick durable, the order is applied to
a *copy* of the session, the sink commits it, and only then does the copy
become the session. The session therefore never holds an order the files do
not, and a write that fails leaves it as it was, the core is put back in step
(`adopt_session`) so the same drawing can be tried again, and the failure
shows in the message area (`Not saved: …`). `rt3play::store::open(checkpoint,
log, path, view, w, h)` opens a pair with `rt3ctl`'s `SessionStore`
([session-checkpoint-v1.md](session-checkpoint-v1.md), *The session store*):
the pair is the CLI's, both locks are held while the window has it, the core
adopts the session's history, and each order and each `save()` goes into the
pair.

Tests: `tests/session_host.rs`, module `keeping` (no display, no private
fixture, cannot skip) with a recording sink:

| test | what it pins |
|---|---|
| `each_order_is_kept_after_its_tick_and_before_it_is_the_session` | the sink sees `Before(9)`, `Committed(9, build)`, `Before(10)`, `Committed(10, buy)`, `Save(12)`, and the session it commits on already has the order |
| `an_order_the_session_refuses_is_not_kept` | a path the core refuses never reaches the sink |
| `an_order_that_cannot_be_kept_changes_nothing_and_can_be_drawn_again` | a failing commit leaves the session as a fresh one at the same tick, says `Not saved`, and after the sink recovers the same drawing is an order and is kept |
| `a_tick_that_cannot_be_made_durable_stops_the_order` | a failing `before` applies nothing |
| `a_failed_save_is_reported_and_retried` | `save()` returns the sink's error, the message says so, a retry clears it |
| Failed purchase, dispatch and Undo (#255) | The action returns `ActionError::NotSaved`. The prior selection, schedule or track draft stays available for retry. The session keeps each successful order once. |

and `tests/session_pair.rs` (install-backed: `RT3_HOME` and
`RT3_TRACK_SAVE`, skipped and reported without them): a pair booted from the
fixture save is opened through `store::open`, the real map is drawn, the
Train tool buys at tick 12, 5 more ticks pass, `save()`; the pair is locked
against a second open while the window has it; a reopened host has tick 17,
the same orders and the same digest. A second test there pins the booted
session's site (#206, #253): over a hundred declared footprints including
station and service buildings, all drawn once with both `declared` labels. A
path through a building is refused as `CrossesFootprint` with provenance
`declared` and the building's slot and type (NUL stripped), a parallel one
beside it is accepted. Existing track at trackside buildings stays in the
saved chain. Engine unit tests (`engine::site`) pin the family table,
the NUL-terminated names and the rectangle's heading. A
client-core test pins the polygon read back as centre, heading and extents.

Failure-first, each reverted: a session changed before its commit and a
core not put back in step after a failure (the "drawn again" test); no
`before` (the stopped-order test); the failure hidden from the message (3
tests); the commit given the session before the order (2 tests); the store
sink's `committed`, `save` and `before` each made a no-op (the pair test);
and the boot omitting the site (the footprint test). The #253 host test
reproduces a path crossing a station and verifies that the same path works
when the station is absent.

**Dependency.** `rt3play` now depends on `rt3ctl` (this repository's
library) for the store. That brings `serde_json 1.0.154` with `itoa 1.0.19`,
`memchr 2.8.3`, `serde_core 1.0.229` and `zmij 1.0.23` into `rt3play`'s tree
on every target; they are already in the workspace's lock for `rt3ctl`, and
`engine`, `rt3-kit` and `client-core` are unchanged (no dependency on `rt3ctl`
or a window crate).

## Playing a session (M9 C6 groundwork, #197, slice B3b)

`rt3play --checkpoint <file> --log <file> [--path <root>] [--tick-ms <n>]`
opens a pair made by `rt3ctl sim session init` through `store::open` and
plays it; every order and save goes into the pair, which is locked while the
window is open. Closing the window saves. What the window writes,
`rt3ctl sim session resume` reads, and the other way round
([session-checkpoint-v1.md](session-checkpoint-v1.md)).

- Keys: `F1` Select, `F2` Track, `F3` Train; `Ctrl+Z` undo; Enter finishes
  and Esc cancels a draft; in the Train tool `B` buys a train like the
  player's, `1`–`9` add the nth offered stop, `Backspace` removes the last
  stop, `D` dispatches; `S` saves; `P` pauses the clock. The clock is the
  host's: one session tick per `--tick-ms` of real time (default 500).
- The window's title is the status line (tick, month, tool, order count) and
  the message area (`SessionHost::status`; test
  `the_status_line_names_the_clock_the_tool_the_orders_and_the_message`; the
  argument rules are `main.rs`'s `a_session_needs_both_files_and_is_not_a_scenario`).
- The Track tool's draft is drawn as a path in the player's style with a
  rubber band to the pointer (`SessionHost::scene`; test
  `the_draft_is_drawn_as_a_rubber_band`).
- The frame is redrawn when the view, the session's tick, its orders or the
  draft changes, not every frame.

Development evidence on Linux, under Xvfb with real X input events (not the
owner's Windows run): a pair booted from the fixture save
(`sim session init --months 12`) was opened with `rt3play`; the first frame
was the real map at the Region zoom; `F2` changed the title to `Track tool`;
two clicks and a pointer move drew the rubber band (the screenshot shows the
red line over the terrain) and the title showed the refusal
`Refused: Track(TooSteep { segment: 0, grade: 0.82… })` (a refusal removed by milestone 10 claim C6); `Ctrl+Z` with
nothing built showed `Refused: Undo(NothingToRemove)` and wrote no order;
`S` printed `saved at tick 360` (the 12 months of the pair's horizon had
run at `--tick-ms 200`); closing the window saved, and the pair resumed.

**Saved buildings and stations.** A session booted from a save has declared
footprints from the type grids or the declared fallback table. Station and
service footprints block new track (#253). The saved stations are known to the session
(`Session::station_attachments`; on the fixture save Bath, Gloucester and
Bath Service Tower, `offered_stops()` after a purchase), so the Train tool
works on a real session. Panels are the keys above. The owner's play
session is C6 and is not claimed here; its steps are in
[m9-windows-run.md](m9-windows-run.md).

## The 3D view in the window host (M10 C2 and C8, #279 and #285)

Added 2026-12-16 on the 3D renderer of
[raster3d-v1.md](raster3d-v1.md) (claim C1). The window opens in the **3D
view** — an orthographic camera over the same view state the 2D view uses,
turned as the view says — and `V` switches to the 2D view and back over one
session. A new view opens at the isometric preset: yaw step 4 (45 degrees),
pitch preset 1 (30 degrees).

**What changed where.**

- **`client-core`**: the view state carries the camera's turn, a yaw step of
  32 and a pitch preset of 5 ([client-core-v1.md](client-core-v1.md), the
  zoom table's neighbours); `InputEvent::Turn { yaw, pitch }` turns it and
  tells the click recogniser the view changed, as a zoom does; and
  `ClientCore::view_changed` lets a host say the same for a switch of view.
  A click cannot span a turn or a switch: a press in flight becomes a drag.
- **`rt3play`**: a *ground* — how a view maps pixels to the world — is one
  trait (`Ground`) with two implementations, the 2D affine inverse and the
  3D ray cast over the session's terrain (`rt3play::ground`). The
  translator, the key mapping and the session host are written once against
  it: `Translator::poll_on(&ground, &poll)`; `Translator::poll(view, …)` is
  the 2D view as before. `SessionHost::with_projection` opens a host in the
  3D view; **the library's default stays the 2D view**, so milestone 9's
  host contract and tests are unchanged, and the *window* is what opens in
  3D (`--2d` opens it in 2D). `draw_in(scene, view, projection, …)` draws
  either view; the session's terrain is read once for the cast.
- **Keys** (declared): `V` switches the view — once per press: the window
  reads it without repeat, as it reads `P`, so a toggle held down does not
  flip back and forth; `Q` and `E` turn the camera
  one yaw step left or right; `R` and `F` raise or lower it by one pitch
  preset. A **drag with the secondary button** turns the camera too, one
  step per 24 pixels (`TURN_STEP_PX`), the pixels past a step carried: the
  world turns *with the hand*, as a pan moves it — the pointer going right
  turns the camera left, and going down raises it. A secondary press and
  release without a drag is still a cancel.
- **A pointer over no world** (beyond the map's edge in the 3D view)
  presses nothing, and its release is not reported; a press in flight whose
  pointer leaves the world is a drag, so its release is never a click.
- The wheel zooms about the picked point (`Camera3::zoom_anchor`), a drag
  pans along the camera's ground axes (`Camera3::drag`), and the arrow keys
  pan the same way.
- The status line names the 3D view and its turn — `3D view (yaw 45 deg,
  pitch 30 deg) | tick …` — and in the 2D view is exactly milestone 9's
  line.

### Checks

```sh
cargo test -p rt3play --lib                                   # the translator
cargo test -p rt3play --test session_host_3d                  # the loop, no fixture
cargo test -p rt3play --test session_pair_3d                  # the real pair, install-backed
```

`session_host_3d.rs` needs no display and no private fixture and cannot
skip; it drives the real host by pixel input through the ray cast, on
ground that rises to the north:

- `in_the_3d_view_the_sequence_yields_the_exact_orders_and_replays`: the
  design's `A₁ → V → B₀` by clicks, then the Train tool's purchase and
  dispatch, give exactly `BuildTrackPath`, `BuyTrain` and `AssignSchedule`
  at ticks 9, 10 and 10 — the log the 2D view gives — and replaying it over
  the boot session reproduces the digest.
- `the_same_pixels_in_the_2d_view_lay_nothing`: those pixels are the 3D
  camera's. In the 2D view they fall elsewhere and lay nothing.
- `a_click_on_rising_ground_lands_where_the_pixel_is`: on a slope a free
  click lands under its pixel, within 6 units of the ground aimed at.
- `the_train_is_drawn_where_the_3d_projection_puts_it_and_the_frame_moves_with_it`:
  at the sampled ticks the pixel over the locomotive's roof is a face of
  the locomotive's colour, and the frame hash changes whenever the train's
  head has moved. **Made to fail first**: with the 3D mesh builder drawing
  no trains, it fails naming the pixel — `[78, 113, 58]`, the terrain — and
  passes when they are drawn.
- `a_saved_session_reopens_in_3d_and_continues_as_the_uninterrupted_run`:
  the session is rebuilt as the store rebuilds it, from the boot session and
  the log replayed to the saved tick, in the 3D view; its 3D frame is
  byte-identical to the one before the exit, and for 80 ticks beside the
  uninterrupted run the digests agree at every tick and the frames at every
  twentieth.
- `v_switches_between_the_2d_and_3d_views_over_one_session` (claim C8): the
  session, the orders, the tool and the view's centre, zoom and turn stay;
  the 2D view is the 2D drawing path; switching back draws the same 3D
  frame; a click cannot span the switch.
- `the_camera_turns_by_keys_and_by_a_right_drag_without_touching_the_session`
  and `the_status_line_names_the_3d_view_and_its_turn`.
- In `src/lib.rs`: `a_pointer_that_leaves_the_world_presses_nothing_and_ends_a_press_as_a_drag`,
  `a_secondary_drag_turns_the_world_with_the_hand`, and
  `the_turning_keys_are_turns_and_the_view_keys_are_the_hosts`.

**Made to fail first: the picking path.** With the host's 3D view mapping
pixels through the 2D ground — a host that draws in 3D but picks in 2D —
six of the eight tests fail
(`in_the_3d_view_the_sequence_yields_the_exact_orders_and_replays`,
`a_click_on_rising_ground_lands_where_the_pixel_is`,
`the_train_is_drawn_where_the_3d_projection_puts_it_and_the_frame_moves_with_it`,
`a_saved_session_reopens_in_3d_and_continues_as_the_uninterrupted_run`,
`the_same_pixels_in_the_2d_view_lay_nothing` and
`the_camera_turns_by_keys_and_by_a_right_drag_without_touching_the_session`),
and in `src/lib.rs` does
`a_pointer_that_leaves_the_world_presses_nothing_and_ends_a_press_as_a_drag`,
since the 2D ground is over the world at every pixel. Milestone 9's 2D tests
all pass under that break: none of them depends on the 3D mapping.

`session_pair_3d.rs` needs `RT3_HOME` and `RT3_TRACK_SAVE` and skips
without them, as `session_pair.rs` does: a session booted from the fixture
save and the installation is played in the 3D view through
`rt3play::store` — a purchase and a dispatch on the save's stations — saved,
quit and resumed through the pair. The resumed host has the tick, the
orders and the digest the played one had, its 3D frame is byte-identical to
the one before the quit, and `rt3ctl sim session resume` on the pair exits
0.

### The native window (2026-12-16)

On the owner's Windows host, a release build; the steps and outputs are in
[m10-windows-run.md](m10-windows-run.md). The committed scenario in 3D and
the fixture's real session in 3D both opened and ran in the window; the
session pair saved on close and resumed.

### Known of the declared geometry

- **A building's declared box can hide a train standing at a station's
  connection point.** In the check's synthetic site the station building is
  footprint 1, a `House`-typed box 80 × 40 units with the connection point
  8 units outside its east edge. From the isometric preset the box stands
  between the camera and a train at that point: for its first four ticks on
  the move (ticks 16 to 19) the pixel over the locomotive is the box's roof,
  `[169, 162, 152]`; from tick 20 on it is the locomotive's own shade,
  `[32, 45, 130]`. It is ordinary occlusion by the declared volumes — a
  footprint stands 30 units over the ground, a station's 36, a vehicle 14 —
  gone from another turn. The visibility check watches from the north for
  that reason.
- **The relief is flat-shaded**, each cell's two triangles one shade, and
  buildings are plain boxes: visible at the Region zoom and expected of
  temporary geometry. Textures and models are claim C3.

## The original's models in the window host (M10 C3, #280)

Added 2026-12-16 on the textured triangle of `raster3d`, and made to follow
the executable on 2026-12-17. `rt3play::assets` opens the installation's
archives and catalogues once and builds a model for a vehicle type the first
time a train names it (each takes a texture of its own), by the executable's
rules ([rt3-exe-assets-v1.md](rt3-exe-assets-v1.md)): the body with its
wheel sets and trucks, the texture chain, the two couplers, and the tender
behind an engine. A model for each building type the session's site names,
and for the default station, is read at opening. `store::open` loads them
when an installation is given; `SessionHost::with_assets` gives them to a
host; `store::open_declared` and the window's `--boxes` play without them.

A train every vehicle of which resolves to a record with its couplers takes
the original's lengths through `TrainInput::lengths` — coupled, with no gap
— and each model is placed with its origin behind its vehicle's front by the
type's front coupler; a train with a name no record answers to keeps the
declared geometry. The engine's `BuyTrain` takes any clean name, so a player
has to name a type of the catalogue (`PlanetL`, `Planet Loco`, `Boxcar`, …).
The rules, what they rest on and the checks are in
[m10-assets-v1.md](m10-assets-v1.md). The 2D view draws nothing for a model
and keeps the declared geometry it stands beside.

`session_models.rs` (install-backed) plays the fixture's session twice from
a fresh pair, once with the models and once without, to the same state
digest, buying a `Planet Loco` with a `Boxcar`, and compares the two 3D
frames at the train and at a station: more than 200 pixels differ at the
train, and the declared boxes' pixels fall to under a tenth of theirs; more
than 500 differ at the station, and the declared roof is there without the
models and gone with them.

## The window's controls (#310)

Added 2026-12-20: `rt3play::chrome` (the layout, drawn and hit-tested),
`rt3play::clock` (the live clock, moved out of the binary) and
`rt3play::text` (the lettering the town labels now share). The window's
frame is the world's frame in a viewport, with a top bar, a side panel and
a message bar around it; the host draws the viewport's size, and outside
its frame both grounds report no world. The rules, the checks and the
native Windows input run are in [ui-layout-v1.md](ui-layout-v1.md). The
briefing, the objective's towns and the overview map (#311) are in
[ui-briefing-v1.md](ui-briefing-v1.md); the Station and Track tools'
panel and previews (#312) are in [ui-tools-v1.md](ui-tools-v1.md); the
Train tool's panel, station chooser and roster row (#313) are in
[ui-train-v1.md](ui-train-v1.md); Save, Reopen and the outcome (#314) are
in [ui-session-v1.md](ui-session-v1.md); the *Go West!* journey through
the visible controls and its native-window run (#315) are in
[ui-play-proof-v1.md](ui-play-proof-v1.md).

## Not in this slice

- Station points from the save.
- A window-side browser of pairs other than the one the window was
  started with.
- Resizing the window, touch, the mouse leaving the window with a button
  held.
- A GPU path.
- Smooth shading, labels and panels in the 3D view (the 2D view's labels are
  not drawn there); the turn is not kept by a checkpoint.
- Buildings other than stations as declared boxes; a train tool that offers
  the catalogue's names; a steam locomotive's rods, drive wheels, lights and
  smoke; cargo on a car; a tender on the curve behind its engine.
