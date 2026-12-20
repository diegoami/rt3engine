# The window's controls — layout and input contract (#310)

`rt3play`'s session window has its own controls around the world view: a
top bar with the date, the clock (Run, Pause) and the view (2D, 3D), a side
panel with the tools, the objective and the outcome, and a message bar.
This is UI task 1 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)); it
does not change a milestone claim and does not close
[#286](https://github.com/diegoami/rt3engine/issues/286).

## The layout

One `rt3play::chrome::Chrome` lays the controls out for a window of a given
size, and that one layout is both drawn and hit-tested.

| part | pixels | holds |
|---|---|---|
| top bar | full width, 28 high | the date; Run and Pause; 2D and 3D |
| side panel | 192 wide, between the bars | Tools (Select, Track, Train, Station), Objective, Outcome |
| message bar | full width, 22 high | the message area's text |
| viewport | what is left | the world, drawn by `SessionHost` at the viewport's size |

At 800 × 600 the viewport is 608 × 550 at (0, 28); at 1280 × 800 it is
1088 × 750. A session window is at least 528 × 320 (`Chrome::MIN_WIDTH`,
`Chrome::MIN_HEIGHT`), so the controls fit and the world keeps 336 × 270;
a smaller `--size` is refused by name. (It was 480 × 320 in this change;
[#311](ui-briefing-v1.md) lengthened the top bar with the briefing's
control.) The controls' rectangles at
800 × 600, pinned by
`the_baseline_window_lays_its_controls_out_at_fixed_pixels`:

| control | x | y | w | h | key |
|---|---|---|---|---|---|
| Run | 186 | 3 | 50 | 22 | P |
| Briefing (with an objective's towns, [#311](ui-briefing-v1.md)) | 410 | 3 | 110 | 22 | — |
| Pause | 236 | 3 | 74 | 22 | P |
| 2D | 322 | 3 | 38 | 22 | V |
| 3D | 360 | 3 | 38 | 22 | V |
| Select | 616 | 48 | 176 | 22 | F1 |
| Track | 616 | 74 | 176 | 22 | F2 |
| Train | 616 | 100 | 176 | 22 | F3 |
| Station | 616 | 126 | 176 | 22 | F4 |

The lettering is a 5 × 7 dot-matrix alphabet at scale 2
(`rt3play::text`), which the town labels of the view now share. The
objective is the engine's own words laid out for the panel: the two cities
to connect, wrapped, then a deadline a line (`gold by 1856`, …). The
message bar shows `SessionHost::message()`, which the window title still
carries in full.

## The input contract

`Chrome::route` turns each poll of the window into the poll the world's
host sees and the controls the poll clicked.

- The world's poll carries the same keys and time, and the pointer in the
  world's own pixels: the viewport's origin is the frame's origin.
- **A gesture that begins on a control is the control's.** The world sees
  nothing of it — no press, no pan, no click — and it clicks only when it
  ends over the control it began on.
- **A gesture that begins in the world stays the world's when it crosses a
  control.** Over a control there is no world: a press in flight is a
  drag, so its release is never a click, and a wheel is the control's, not
  a zoom. The pan continues, so the point grabbed stays under the pointer.
- A wheel over a control changes nothing; a wheel over the world zooms
  about the pointer.

"Over a control" is "outside the frame": both grounds report no world
outside the host's frame, the 2D view's affine inverse as the 3D view's
ray cast.

`Control::apply` performs what the control's key performs: the tool is
selected, the clock is put in the state asked for, and the view is
switched when it is not the one shown. The live clock is
`rt3play::clock::SessionClock`, moved from the binary into the library; a
resume counts time from the click or the keypress, as before.

`--scale <n>` opens the window at n times the frame's pixels (1, 2, 4, 8,
16 or 32). The frame and the pointer stay in the frame's own pixels.

## Checks

No display, no private fixture, cannot skip
(`cargo test -p rt3play --lib --test window_chrome`):

| test | what it pins |
|---|---|
| `the_layout_drawn_is_the_layout_hit_tested` | every control is hit at its middle, no two share a pixel, none is over the world but the briefing's Start button on its sheet, at 800 × 600, 1280 × 800 and 640 × 480, with and without the map and the briefing |
| `the_baseline_window_lays_its_controls_out_at_fixed_pixels` | the table above |
| `a_click_is_a_press_and_a_release_over_the_same_control` | a click needs both ends on one control; a press that ends on another control or in the world is none |
| `a_gesture_that_begins_on_a_control_is_not_the_worlds` | the world's poll is empty for the whole gesture, its release included |
| `a_world_gesture_that_crosses_a_control_stays_the_worlds` | the world's poll keeps the press, in the world's pixels, outside the viewport |
| `the_pointer_is_reported_in_the_worlds_pixels_and_the_keys_pass_through` | the offset, the wheel and the keys |
| `the_composed_frame_is_the_world_in_the_viewport_and_the_controls_around_it`, `a_hovered_and_a_pressed_control_are_drawn_differently` | the frame: the viewport is the world's frame; the active, hovered and pressed faces |
| `a_fresh_window_is_worked_by_clicking_its_controls` | Run, Pause, the four tools and both views by clicks from a fresh window; the first tick is due one whole tick after the click; nothing but that tick reaches the session |
| `the_keys_reach_the_same_actions_as_the_controls` | F2, V and P reach what the Track button, the view buttons and the clock buttons reach |
| `a_control_consumes_its_own_clicks_and_scrolls` | clicks on controls order nothing and draft nothing; the wheel over a control is no zoom, in the 2D view as in the 3D view |
| `a_world_gesture_that_crosses_a_control_ends_as_a_drag` | a press in the world released over a control lays no point and places no station, and clicks no control |
| `a_press_released_over_a_control_a_few_pixels_away_is_no_click` | six pixels, inside the click slop: a release over the top bar or the side panel lays nothing, where the same six pixels with both ends over the world are a click |
| `a_gesture_that_begins_on_a_control_is_not_the_worlds` | a press on a control dragged into the world neither pans nor clicks there |
| `the_window_frame_is_the_world_in_the_viewport_and_the_controls_around_it` | a click on a control changes the window's frame only where that control is; a message changes only the message bar |
| `outside_the_frame_there_is_no_world_in_either_view` (library) | both grounds, the 3D one over a terrain wider than the frame |
| `resuming_the_clock_starts_a_full_tick_after_the_resume`, `setting_the_clock_to_the_state_it_is_in_changes_nothing` (library) | the live clock |
| `the_window_scale_is_a_whole_power_of_two_up_to_32`, `a_session_window_too_small_for_the_controls_is_refused` (binary) | `--scale`, and the smallest session window |

The install-backed *Go West!* host playthrough (`map_start_3d`, two tests)
passes with the change: it drives `SessionHost` at 640 × 480, without the
window's controls.

**Made to fail first.** Each mutation was applied, the tests run, and the
sources restored (the full library and integration suites pass again
afterwards):

| mutation | tests that went red |
|---|---|
| no frame edge in either ground | `outside_the_frame_there_is_no_world_in_either_view`; `a_press_released_over_a_control_a_few_pixels_away_is_no_click`, `a_control_consumes_its_own_clicks_and_scrolls` |
| a gesture that begins on a control reaches the world | `a_click_is_a_press_and_a_release_over_the_same_control`, `a_gesture_that_begins_on_a_control_is_not_the_worlds`, `a_hovered_and_a_pressed_control_are_drawn_differently`; six of the seven integration tests |
| a release over any control clicks it | `a_click_is_a_press_and_a_release_over_the_same_control`, `a_world_gesture_that_crosses_a_control_stays_the_worlds`; `a_press_released_over_a_control_a_few_pixels_away_is_no_click`, `a_world_gesture_that_crosses_a_control_ends_as_a_drag` |
| the clock control does nothing | `a_fresh_window_is_worked_by_clicking_its_controls`, `the_keys_reach_the_same_actions_as_the_controls`, `the_window_frame_is_the_world_in_the_viewport_and_the_controls_around_it` |
| the view control does nothing | `a_fresh_window_is_worked_by_clicking_its_controls`, `the_keys_reach_the_same_actions_as_the_controls` |
| the controls are drawn away from the layout that is hit-tested | `the_composed_frame_is_the_world_in_the_viewport_and_the_controls_around_it` (library) |
| the world is given the pointer in window pixels | `a_world_gesture_that_crosses_a_control_stays_the_worlds`, `the_pointer_is_reported_in_the_worlds_pixels_and_the_keys_pass_through` |
| the clock never changes state | both clock tests |

## The native Windows run (2026-12-20)

Recorded by the implementer on the owner's Windows host: Windows 11 Home
26H2 (10.0.26300), 1920 × 1080 at 96 DPI (100 % display scale), rustc
1.100.1 (20ddd0171 2026-11-25) of the `stable-x86_64-pc-windows-gnu`
toolchain (the MSVC linker is not installed on this host), a release
build, the branch of the change.

1. Build:

   ```powershell
   cargo +stable-x86_64-pc-windows-gnu build --release -p rt3play -p rt3ctl
   ```

   It finished in 26.56 s, and in 5.10 s when rebuilt at the final
   revision, which is the build every step below ran.

2. A fresh *Go West!* pair, as
   [m10-windows-run.md](m10-windows-run.md) describes:

   ```powershell
   rt3ctl.exe sim session init --checkpoint <pair>\session.json --log <pair>\orders.jsonl --map "Go West!" --months 324 --seed 7 --path <RT3_HOME>
   ```

   ```json
   {"date":"January 1840","finished":false,"horizon_months":324,"month":0,"orders":0,"outcome":"pending","state_sha256":"9c372beb9d17d658c6f1ca53586148759c539d1900991acfc6e18605013461f5","tick":0}
   ```

3. **Input with the real mouse pointer.** A PowerShell script
   (`SetCursorPos` and `mouse_event`) brought the window to the front,
   clicked Run, Track, 2D, 3D, Pause, Select and Station at the centre of
   each control's rectangle, and read the window title after each click;
   it then wheeled over the side panel and over the world, and dragged a
   world gesture onto a control with the Station tool selected. Every step
   was checked against the title or against two captures of the window,
   at three sizes:

   | step | 800 × 600 | 1280 × 800 | 800 × 600, `--scale 2` |
   |---|---|---|---|
   | opens paused | tick 0, `Paused (P to run)` | tick 18, paused | tick 36, paused |
   | click Run | not paused, tick 6 | tick 24 | tick 42 |
   | click Track | `Track tool` | `Track tool` | `Track tool` |
   | click 2D | no `3D view` in the title | same | same |
   | click 3D | `3D view (yaw 45 deg, pitch 30 deg)` | same | same |
   | click Pause | `Paused (P to run)`, tick 18 | tick 36 | tick 54 |
   | click Select | `Select tool` | `Select tool` | `Select tool` |
   | click Station | `Station tool` | `Station tool` | `Station tool` |
   | wheel over the panel | the capture is unchanged | unchanged | unchanged |
   | wheel over the world | the capture changes (zoomed in) | changes | changes |
   | world drag released over Select | no station, `0 order(s)`, still `Station tool` | same | same |
   | close | `frames 844 tick 18 orders 0` | `frames 845 tick 36 orders 0` | `frames 848 tick 54 orders 0` |

   The same pair was used throughout, so each run resumed where the last
   one saved. At `--scale 2` the window is 1600 pixels wide and its client
   area was cut to 1600 × 1071 by the screen; every control clicked lies
   in the visible part.

4. The window over the same pair, now at tick 54, with a screenshot of
   the first frame the window was given:

   ```powershell
   rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --frames 120 --screenshot <png>
   rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --size 1280x800 --frames 120 --screenshot <png>
   ```

   Each printed `the original's models are drawn` and `frames 120 tick 54
   orders 0` and exited 0: the scenario opens paused. The frames show the
   map in 3D with both objective towns labelled, the top bar, the side
   panel (`CONNECT BOSTON AND BUFFALO`, `GOLD BY 1856`, `SILVER BY 1861`,
   `BRONZE BY 1866`, `PENDING`) and the message bar. The PNGs are viewing
   aids and are not committed.

   A window too small for the controls is refused by name:

   ```powershell
   rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --size 320x200 --frames 2
   ```

   ```
   rt3play: --size is at least 480x320 for a session window, got 320x200
   ```

   It exited 1. (The minimum was 480 × 320 when this ran; it is 528 × 320
   since [#311](ui-briefing-v1.md).)

### What this run does not show

- **The operating system's display scale at anything but 100 %.** This
  host is at 100 %. `--scale 2` exercises the window's own scaling — the
  pointer is divided back into the frame's pixels — not Windows' DPI
  scaling, which is applied by the system to this DPI-unaware process.
- A second host. The layout and the input contract are checked without a
  display on every platform by the tests above; the real pointer is
  checked here only.
- The scenario mode (`rt3play` with no session) has no controls and is
  unchanged.

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#316](https://github.com/diegoami/rt3engine/pull/316) at
`46c751c`, merge commit `b493af4`.

| done-when (#310) | closed by |
|---|---|
| pause/run, a tool and 2D/3D by clicking visible controls from a fresh 800 × 600 window | `a_fresh_window_is_worked_by_clicking_its_controls`; the Windows run at 800 × 600 |
| controls consume their own clicks and scrolls, a world gesture crossing into them included | `a_control_consumes_its_own_clicks_and_scrolls`, `a_world_gesture_that_crosses_a_control_ends_as_a_drag`, `a_press_released_over_a_control_a_few_pixels_away_is_no_click`, `a_gesture_that_begins_on_a_control_is_not_the_worlds`; the wheel and drag steps of the Windows run |
| existing shortcuts reach the same actions | `the_keys_reach_the_same_actions_as_the_controls` |
| verified on Windows at the baseline size, a larger window and a display scale | the Windows run at 800 × 600, 1280 × 800 and 800 × 600 with `--scale 2`; Windows' own display scale is 100 % on the host and is not exercised |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (76 test binaries, 649 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `46c751c`.
