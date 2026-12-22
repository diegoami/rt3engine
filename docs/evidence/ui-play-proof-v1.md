# The *Go West!* journey through the visible controls (#315)

A fresh *Go West!* pair is played from the briefing to the medal, saved,
closed and reopened through the window's visible controls: by a test
against the installation, and by a native window driven with the real
mouse. This is UI task 6 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)); it
does not change a milestone claim and does not close
[#286](https://github.com/diegoami/rt3engine/issues/286). It prepares the
evidence the owner assesses when they revisit C9.

## What was built

- **`rt3play::window::poll`**, one poll of the window: the controls take
  their clicks, the world sees what is left, the window's own keys are
  answered, the clock steps the session and the chrome is told what the
  host shows. The binary's loop, the window tests and the journey test all
  drive the window through it, so a test's click takes the path the
  window's takes. `window::opening_view` moved beside it.
- **The journey test**,
  `go_west_journey_through_the_visible_controls_is_saved_closed_and_reopened`
  (`crates/rt3play/tests/map_start_3d.rs`; needs the installation and skips
  without it).
- **The catalog captures** from the authored fixture at the baseline size
  (`crates/rt3play/tests/window_captures.rs`, run on request into
  [`docs/ui/captures`](../ui/captures)).
- **The native-window smoke path**, [`tools/windows-smoke.ps1`](../../tools/windows-smoke.ps1):
  it makes a fresh pair, opens the window, replays the journey's clicks
  with the real mouse, reads the window title after each, captures the
  window, closes it, opens it again and captures the reload.

## The journey, by the test

At 800 × 600, on a pair made by `rt3ctl sim session init --map "Go West!"
--months 324 --seed 7`:

1. The opening is paused with the briefing over the map; the sheet is
   drawn over the world.
2. Start dismisses it; the Station tool is chosen by its button.
3. Boston is found by its button. A site the session refuses is drawn in
   red and its click is refused: no order, the digest is unchanged, the
   log holds only its header line. A site it accepts is drawn in green;
   its click builds a station that serves Boston.
4. Buffalo is found by its button; a click beside it builds the second
   station.
5. The Track tool's Route button lays the route: the third order.
6. The Train tool: Buy, both stations by their buttons — the panel says
   `READY TO DISPATCH` — and Dispatch: the fifth order, and
   `gold in January 1840`.
7. The medal is presented over the world.
8. Save, by its button: `SAVED TICK 0`, and the log holds the header and
   five orders.
9. The window is closed and opened again on the pair: the date, the
   digest, the two stations, the route, the running train, the roster row
   and the gold outcome return, and the medal is presented again.

Each step goes through `window::poll`, the same call the binary's loop
makes.

## The captures

From the authored fixture, at 800 × 600, as the catalog's rows name them:

| capture | catalog row | state |
|---|---|---|
| `ui-01-opening.png` | UI-01 | the paused opening with the briefing over the map |
| `ui-03-track-refusal.png` | UI-03 | the Track tool's draft into water: the refusal and what to do about it in the panel |
| `ui-04-station-preview.png` | UI-04 | the Station tool's preview of a site the session accepts |
| `ui-04-station-refusal.png` | UI-04 | the preview of a site it refuses |
| `ui-05-route-setup.png` | UI-05 | the Train tool's panel with both stops chosen |
| `ui-06-medal.png` | UI-06 | the medal over the world, with the roster row |
| `ui-07-reload.png` | UI-07 | the session reopened: the saved date, railway, train and outcome |

## The native-window run (2026-12-20)

With the owner's consent, on the owner's Windows desktop, at 800 × 600
with the release binaries of this change
(`cargo build --release -p rt3play -p rt3ctl`, rustc 1.100.1,
`x86_64-pc-windows-gnu`):

```text
tools\windows-smoke.ps1 -Bin <release> -Script smoke-go-west.json -Out <captures>
```

`smoke-go-west.json` is what the journey test writes with
`RT3_SMOKE_SCRIPT` set: the window pixel of each click and what the
title then says. The script made a fresh pair, opened the window and
moved the real mouse pointer to each pixel — Start, the Station tool,
Boston's button, a refused site and its click, an accepted site and its
click, Buffalo's button and its site, the Track tool, Route, the Train
tool, Buy, both stops, Dispatch, Continue, Save — read the window title
after each step, captured the window at the opening, the refusal, the
preview, the route setup, the medal and the save, closed the window
(which saved: `frames 1705 tick 0 orders 5`), opened it again on the same
pair — `5 order(s)`, `outcome: gold in January 1840` — captured the
reload and closed it. All eighteen steps and the reload read as the test
says they would, and the script reported `all checks passed`.

The pair the run closed on, the captures and the run log show the
installation's map: they are private evidence, kept out of the
repository. They were backed up on 2026-12-22 to the private project Drive
under `rt3drive:rt3engine/saves/acceptance/m10-315-2026-12-20-01/` —
`session.json`, `orders.jsonl`, `smoke-run-315.txt` and `captures/` — as
[artifacts.md](../artifacts.md) prescribes. `rclone check --one-way`
reported two matching files and zero differences for the pair and seven
matching files and zero differences for the captures, and the SHA-256 of
each of the ten files on Drive equals the local file's. The client is
the release build of this change (tree `e2255e2`, merged as `5b9ccf7`),
in engine session version 5. The pair's input is the installation's
`maps/Go West!.gmp`, SHA-256
`e57bfa7a6c412761f5ec09c6456afcca7387a4e4257fe8293510e6fa3acb4f70`,
which the installation archive `rt3drive:rt3engine/RT3.tar.gz` holds.
The catalog's captures are from the authored fixture and are in the
repository.

## Made to fail first

Each mutation was applied, the journey test run against the
installation, and the sources restored (the test passes again
afterwards):

| mutation | the journey test |
|---|---|
| Start does nothing | fails: the briefing is still shown |
| the towns' buttons do nothing | fails: the station does not serve Boston |
| the Route control does nothing | fails: the route is not the third order |
| the chooser offers no station | fails: there is no stop to click |
| the Dispatch control does nothing | fails: the fifth order is not there |
| the Save control does nothing | fails: nothing is saved |
| the medal is not presented | fails: there is no sheet |

## What was not run

- The original game's own captures: they are the owner's, in the private
  gallery, and are not made here.
- The journey at a larger window or display scale: the briefing and
  overview run of [#311](ui-briefing-v1.md) covered 1280 × 960 and a
  scale of 2 for the controls it uses.

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#321](https://github.com/diegoami/rt3engine/pull/321) at
`e2255e2`, merge commit `5b9ccf7`.

| done-when (#315) | closed by |
|---|---|
| a test drives the actual visible controls through a fresh start, rail construction, train dispatch, gold, save, close and reopen | `go_west_journey_through_the_visible_controls_is_saved_closed_and_reopened`; the native-window run |
| the test checks both the rendered feedback and the durable order and digest changes | the same test: the briefing's sheet, the red and green previews and the medal's headline; no order, digest and log unchanged on the refused click, the log's header and five orders after the save, the digest back after the reopen |
| the opening, the construction preview and refusal, the route setup, the medal and the reload are captured at the baseline window size | [`docs/ui/captures`](../ui/captures) (`window_captures.rs`); the native run's captures on the owner's machine |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (81 test binaries, 686 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `e2255e2`. Against the
installation, `map_start_3d` passed (3 tests); the native-window run
passed all checks.
