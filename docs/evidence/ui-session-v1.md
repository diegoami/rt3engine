# Save, reopen and the outcome in the play window (#314)

The window's message bar holds Save and Reopen beside the pair the
session is kept in, and says what the last save or reopen did; a decided
scenario is presented over the world. This is UI task 5 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)), on the
layout of [#310](ui-layout-v1.md); it does not change a milestone claim
and does not close [#286](https://github.com/diegoami/rt3engine/issues/286).

## What the window shows

- **Save and Reopen, at the message bar's right end.** Save (`S`) makes
  the session's current tick durable in the checkpoint and log pair;
  Reopen opens the pair again as it was last kept. Closing the window
  saves, as before.
- **Where the session is kept**, beside Save: the pair's file names —
  `SESSION.JSON + ORDERS.JSONL`.
- **What the last save or reopen did**, in the same place: `SAVED TICK
  120` and `REOPENED TICK 120` in green, `NOT SAVED` and `NOT REOPENED`
  in red. When one failed the message bar says why — `Not saved: …`,
  `Not reopened: …` — and the message stops short of the words beside
  Save.
- **The medal or the loss, over the world.** When the scenario is decided
  a sheet opens over the world's top: the headline (`GOLD MEDAL`,
  `SILVER MEDAL`, `BRONZE MEDAL`, `THE SCENARIO IS LOST`), the outcome in
  the engine's words (`GOLD IN JANUARY 1840`), what was to be done
  (`CONNECT WESTVILLE AND EASTBURG`) and Continue. It takes the pointer
  for itself, sits under the briefing's sheet while that is shown, opens
  again for another outcome and closes when the outcome is pending. The
  outcome stays in the side panel.

## The rules

- **Every order is kept as it is made; a save keeps the tick.** That is
  the pair's own rule ([session-checkpoint-v1.md](session-checkpoint-v1.md)):
  a reopen returns every committed order and the tick of the last save.
- **Reopen opens the pair again, in place.** The date, the railway, the
  train and the outcome are the kept ones; the view stays where the
  player left it, and no draft is held. The pair's locks are let go for
  the opening and taken again.
- **A failed save is not presented as a success.** The bar says `NOT
  SAVED` in the colour of a refusal and the message says why; the session
  is as it was.
- **An invalid or locked pair is reported, and the session stays.** A
  reopen that fails leaves the session in the window as it is and takes
  the hold on the pair back. When another program holds the pair, the
  window says so and writes nothing more.
- **A store that holds no lock writes nothing.** The pair's store refuses
  to write with its locks released or lost.

## The layout

At 800 × 600:

| part | x | y | w | h |
|---|---|---|---|---|
| Save | 640 | 578 | 62 | 22 |
| Reopen | 706 | 578 | 86 | 22 |
| The words beside Save | right edge at 632 | 582 | as wide as the words | 14 |
| The outcome's sheet | 84 | 40 | 440 | 104 |
| Continue, on the sheet | 92 | 114 | 110 | 22 |
| The outcome's sheet, under the briefing's | 84 | 264 | 440 | 104 |

The tool's panel stops below the outcome's sheet while it is shown, as it
does below the briefing's.

## Checks

No display, no private fixture, cannot skip
(`cargo test -p rt3play --lib --test window_session`); the window tests
keep the session in a pair held in memory, which can be made to fail a
save, to be one that cannot be opened, or to be locked:

| test | what it pins |
|---|---|
| `save_and_reopen_by_visible_controls_bring_the_date_railway_train_and_outcome_back` | Save by its button says `SAVED TICK 120` and where the session is kept; after time the save does not have, Reopen by its button brings the tick, the date, the digest, the two stations, the route, the running train and the gold outcome back, keeps the view, and holds no draft |
| `a_failed_save_is_not_presented_as_success` | a save that fails says `NOT SAVED` in red — not in green — and `Not saved: the disk is full`; the digest is unchanged; a save that then works says so |
| `an_invalid_pair_is_reported_and_the_session_stays` | a pair that cannot be opened: `NOT REOPENED`, `Not reopened: the log does not continue the checkpoint`, the session as it was, and a save afterwards goes through |
| `a_locked_pair_is_reported_and_nothing_more_is_written` | a pair another program holds: the refusal and that nothing more is written; the next save fails with the same reason; the digest is unchanged |
| `the_medal_is_presented_in_the_game_view_and_dismissed` | no sheet while the scenario is pending; the sheet over the world on the dispatch, lettered with the headline, the outcome and the objective; it takes the pointer for itself; Continue dismisses it and it does not open again for the same outcome |
| `the_outcome_sheet_keeps_clear_of_the_briefing` | the sheet under the briefing's sheet, the briefing's own button still the briefing's, and the tool's panel under both |

In the library: `the_message_bar_shows_where_the_session_is_kept_and_what_a_save_did`
(Save and Reopen at the bar's right end and hit where they are drawn; the
pair's names beside them; a save that worked in green and one that did not
in red; the message stopping short of the words) and
`the_outcome_is_shown_over_the_world_when_it_is_decided` (the sheet's
place, its taking the pointer, Continue, the same outcome not opening it
again, another outcome opening it, a pending outcome closing it, and a
loss lettered in the colour of a refusal).

Against the installation and a real pair
(`cargo test -p rt3play --test session_pair`, which skips without
`RT3_HOME` and `RT3_TRACK_SAVE`):
`a_session_is_reopened_in_place_from_its_pair` opens a pair, plays it,
saves, lets time pass, reopens it in place — the saved tick, orders and
digest return, the reopened host holds the pair's locks and keeps what
follows — and then reports a pair whose log was tampered with, keeping
the session and the hold.

**Made to fail first.** Each mutation was applied, the tests run, and the
sources restored (50 library and 6 integration tests pass again
afterwards):

| mutation | tests that went red |
|---|---|
| the Save control does nothing | four of the six window tests |
| the Reopen control does nothing | `save_and_reopen_…`, `an_invalid_pair_…`, `a_locked_pair_…` |
| the Continue control does nothing | `the_medal_is_presented_in_the_game_view_and_dismissed` |
| a save writes nothing | four of the six window tests |
| a failed save is shown as a success | `a_failed_save_is_not_presented_as_success`, `a_locked_pair_…` |
| a failed reopen is shown as a success | `an_invalid_pair_…`, `a_locked_pair_…` |
| a refused reopen is not reported | `an_invalid_pair_…`, `a_locked_pair_…` |
| the hold on the pair is not taken back after a failed reopen | `an_invalid_pair_…`, `a_locked_pair_…` |
| reopen does not replace the session | `save_and_reopen_…` |
| the reopened session is not kept in the pair | `save_and_reopen_…` |
| reopen does not keep the view | `save_and_reopen_…` |
| the medal has no headline | five of the six window tests |
| where the session is kept is not shown | `save_and_reopen_…` |
| the outcome's sheet is not shown | `the_outcome_is_shown_over_the_world_when_it_is_decided` (library) |
| the outcome's sheet does not take the pointer | the same (library) |
| the outcome's sheet sits on the briefing's | the same (library) |
| the words beside Save are not drawn | `the_message_bar_shows_where_the_session_is_kept_and_what_a_save_did` (library) |
| a failed save is drawn in the colour of a success | the same (library) |
| the message runs under the words beside Save | the same (library) |
| Reopen is not laid out | `the_baseline_window_lays_its_controls_out_at_fixed_pixels`, `the_message_bar_shows_…` (library) |

And against the installation, on the real pair path, each restored:

| mutation | test that went red |
|---|---|
| the store does not release the pair before reopening it | `a_session_is_reopened_in_place_from_its_pair` |
| the store does not take the pair back after a failed reopen | the same |

## What was not run

The real mouse pointer on the real window is not exercised for this task:
the tests drive the same poll, routing and host the window drives. The
native-window run through the visible controls is UI task 6
([#315](https://github.com/diegoami/rt3engine/issues/315)). Reopen opens
the pair the window was started with; there is no window-side browser of
other pairs, and the scenario viewer without a pair has no Save or
Reopen.

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#320](https://github.com/diegoami/rt3engine/pull/320) at
`6ec1839`, merge commit `695c637`.

| done-when (#314) | closed by |
|---|---|
| the player can save progress and reopen the same pair from a discoverable entry point | `save_and_reopen_by_visible_controls_bring_the_date_railway_train_and_outcome_back`; `the_message_bar_shows_where_the_session_is_kept_and_what_a_save_did`; `a_session_is_reopened_in_place_from_its_pair` (installation) |
| the saved date, railway, train and outcome return | `save_and_reopen_by_visible_controls_bring_the_date_railway_train_and_outcome_back`; `a_session_is_reopened_in_place_from_its_pair` (installation) |
| an invalid or locked pair is reported clearly | `an_invalid_pair_is_reported_and_the_session_stays`, `a_locked_pair_is_reported_and_nothing_more_is_written`; `a_session_is_reopened_in_place_from_its_pair` (installation) |
| a failed save is not presented as success | `a_failed_save_is_not_presented_as_success`; `the_message_bar_shows_where_the_session_is_kept_and_what_a_save_did` |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (80 test binaries, 685 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `6ec1839`. The
installation-backed pair tests passed on the host (3 tests).
