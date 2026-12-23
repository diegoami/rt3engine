# The Train tool's panel and roster row (#313)

The Train tool has a panel over the world: the consist, the train, the
ordered stops, whether a dispatch would be accepted, what was last
committed, and a roster row that follows the train. This is UI task 4 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)), on the
layout of [#310](ui-layout-v1.md), the briefing and overview of
[#311](ui-briefing-v1.md) and the tool panel of [#312](ui-tools-v1.md);
it does not change a milestone claim and does not close
[#286](https://github.com/diegoami/rt3engine/issues/286).

> Since 2026-12-23 a game with several trains has a list of them, a pane for each, and a
> way to retire one: [several-trains-v1.md](several-trains-v1.md#in-the-window).

## What the window shows

- **The Train tool's panel**, over the world's bottom-left corner, clear
  of the briefing's sheet. It takes the pointer for itself.
  - *The consist*: the train Buy would buy, or the one bought —
    `CONSIST: Planet Loco + 2 CAR(S)`.
  - *The train*: `TRAIN 1` while a schedule is being chosen,
    `TRAIN 1: NOT PICKED` when the session has a train and the tool holds
    no draft, `NO TRAIN: BUY ONE` before the first purchase.
  - *The ordered stops*: `STOPS: Westville > Eastburg`, or `STOPS: NONE`.
  - *Readiness, by the session's own check*: `READY TO DISPATCH`, or
    `REFUSED: TooFewStops` with `NEXT: ADD A SECOND STOP`, or
    `BUY A TRAIN TO START`, or `BUY ANOTHER TRAIN, OR PICK TRAIN 1`.
  - *What was committed*: `LAST: LAID TRACK`, `LAST: BOUGHT TRAIN 1`,
    `LAST: DISPATCHED TRAIN 1 (2 STOPS)`, and so on.
  - *The roster row*, once the train has a route:
    `TRAIN 1: AT Westville Station`, `TRAIN 1: NEXT Eastburg Station`.
  - *Buttons*: Buy (`B`); Pick, while the tool holds no draft and the
    session has a train; a button for each station the tool offers as the
    next stop, labelled with the station's name (`1` to `9` add the nth);
    Remove (`Backspace`); Clear; Dispatch (`D`); Focus Train, once the
    train has a route.
- **The station chooser**: the stations the core offers — every station
  on a chain until a first stop is chosen, then only those on that stop's
  chain — each a whole button, in rows that fit the panel.
- **Focus Train** moves the view's centre to the train's head.
- **The outcome** is in the side panel as well as in the title
  (`GOLD IN JANUARY 1840`), and the side panel keeps the room its two
  lines need under the overview.

## The rules

- **Buying, choosing stops and dispatching go through the engine's own
  checks.** The readiness line is `Session::check_schedule` on the draft;
  a dispatch the session would refuse orders nothing, and the message bar
  names the refusal.
- **Remove and Clear are local.** They order nothing and leave the session
  digest as it was; Clear keeps the picked train.
- **A refused dispatch keeps the purchase and the draft.** The train stays
  picked, the stops stay chosen, and the panel says why and what to do.
- **A dispatch leaves no draft, and the train can be picked again.** After
  a successful dispatch the tool holds no schedule; the panel says so, and
  Pick takes the train again for a new one.
- **The roster row follows the train** from stop to stop, and stays for
  the tick between two trips.
- **The panel's text is never cut.** Each line is wrapped to the panel's
  width, and the panel grows with its text.

## The layout

At 800 × 600, in the synthetic session (two stations and the route
between them):

| part | x | y | w | h |
|---|---|---|---|---|
| Train panel, nothing bought | 8 | 378 | 320 | 192 |
| Train panel, two stops chosen | 8 | 334 | 320 | 236 |
| Train panel, dispatched | 8 | 306 | 320 | 264 |
| Dispatch, Focus Train | 16, 130 | 540 | 110, 146 | 22 |
| Buy, Pick, Remove, Clear | 16, 70, 136, 226 | 514 | 50, 62, 86, 74 | 22 |
| The chooser: Westville, Eastburg | 16, 142 | 488 | 122, 110 | 22 |

The panel is 320 wide — wide enough for the longest refusal's name on a
line of its own — and its height follows its text: 8 + 12 + 18 × lines +
8 + 22 × rows + 4 × (rows − 1) + 8. The Train tool's rows are Dispatch's,
Buy's and one for each row of the chooser. The panel grows upward from the
viewport's bottom-left corner, stops below the briefing's sheet while that
is shown and never leaves the viewport: the text comes first, then the
chooser's rows, and what does not fit is left out (closing the briefing
brings the chooser's rows back).

Since this task the Station and Track panels have the same width and wrap
their text the same way (they were 248 wide, with their lines cut at the
edge), and the side panel's overview keeps the room the outcome's two
lines need: it is cut shorter, to no less than 96 pixels, or left out
where the window is too short.

## Checks

No display, no private fixture, cannot skip
(`cargo test -p rt3play --lib --test window_train`):

| test | what it pins |
|---|---|
| `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` | the consist and what is missing before a purchase; Buy by its button; the two stations offered by name; both stops chosen by their buttons, in order; readiness; Dispatch by its button, as the fifth order; the outcome in the side panel; the roster row; no draft after the dispatch, and Pick, the chooser and a second dispatch |
| `a_local_draft_is_canceled_without_writes` | Remove takes the last stop off, Clear empties the stops and keeps the train picked; no order, and the digest is the session's as it was |
| `a_missing_or_disconnected_stop_is_refused_with_a_reason` | one stop is refused as `TooFewStops` with `ADD A SECOND STOP` before the dispatch and by it; a stop on no track is refused as `StopNotOnChain` with what to do |
| `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear` | the purchase stands, the train stays picked and the stops stay chosen; the panel names the train, the stops and the refusal; Clear then empties the draft; with both stops the dispatch is the fifth order |
| `the_roster_row_follows_the_train_and_focuses_it` | no roster row and no Focus Train before the dispatch; the row at the first stop; Focus Train moves the view's centre to the train; the row names the next stop as time runs; it stays for the tick between two trips and names the first stop again |

In the library: `the_train_panel_offers_each_station_and_follows_the_train`
(the fixed buttons, a whole button for each offered station, the chooser
wrapping to two stations a row, the panel stopping below the briefing's
sheet, Focus Train only with a train to follow, Pick only without a
draft, and the panel taking its own clicks),
`the_tool_panel_is_drawn_with_the_tools_lines` (every line wrapped to the
panel's width, the longest refusal's name on a line of its own),
`a_panel_with_more_text_than_fits_leaves_out_what_does_not_fit` and
`the_overview_keeps_room_for_the_outcome`.

**Made to fail first.** Each mutation was applied, the tests run, and the
sources restored (48 library and 5 integration tests pass again
afterwards):

| mutation | tests that went red |
|---|---|
| the Buy control does nothing | all five integration tests |
| the AddStop control does nothing | four: all but `a_missing_or_disconnected_stop_is_refused_with_a_reason` |
| the Remove control does nothing | `a_local_draft_is_canceled_without_writes` |
| the Clear control does nothing | `a_local_draft_is_canceled_without_writes`, `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear` |
| the Dispatch control does nothing | four: all but `a_local_draft_is_canceled_without_writes` |
| the Focus Train control does nothing | `the_roster_row_follows_the_train_and_focuses_it` |
| the Pick control does nothing | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| the chooser offers no station | all five integration tests |
| the chooser's labels are not the stations' names | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| the readiness check is made against no stops | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches`, `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear`, `a_missing_or_disconnected_stop_is_refused_with_a_reason` |
| a refusal is shown as readiness | the same three |
| the stops are shown in reverse order | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| the last order is not shown | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches`, `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear` |
| the roster row is not shown | `the_roster_row_follows_the_train_and_focuses_it` |
| the roster row vanishes between two trips | `the_roster_row_follows_the_train_and_focuses_it` |
| the panel miscounts the consist's cars | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| a train that is not picked is shown as no train | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| Pick is offered while a draft is held | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` |
| Focus Train moves the view elsewhere | `the_roster_row_follows_the_train_and_focuses_it` |
| Clear also drops the picked train | `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear`, `a_local_draft_is_canceled_without_writes` |
| the chooser's buttons are not laid out | `the_train_panel_offers_each_station_and_follows_the_train` (library) |
| Focus Train is shown without a train to follow | `the_train_panel_offers_each_station_and_follows_the_train` (library) |
| the panel may cover the briefing's sheet | `the_train_panel_offers_each_station_and_follows_the_train`, `a_panel_with_more_text_than_fits_leaves_out_what_does_not_fit` (library) |
| the panel's text is not wrapped | the same two (library) |
| the overview does not keep room for the outcome | `the_overview_keeps_room_for_the_outcome` (library) |

## What was not run

The real mouse pointer on the real window is not exercised for this task:
the tests drive the same poll, routing and host the window drives. The
native-window run through the visible controls is UI task 6
([#315](https://github.com/diegoami/rt3engine/issues/315)). Per-stop cargo
is not shown, and a stop's dwell stays at the engine's default: the core
can set it, the panel does not.

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#319](https://github.com/diegoami/rt3engine/pull/319) at
`a21bba5`, merge commit `1018295`.

| done-when (#313) | closed by |
|---|---|
| the player selects Boston and Buffalo by visible controls, can cancel a local draft without writes, sees a missing or disconnected stop refused with a reason, and dispatches the supported train | `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches`, `a_local_draft_is_canceled_without_writes`, `a_missing_or_disconnected_stop_is_refused_with_a_reason` (the synthetic session's two towns stand in for Boston and Buffalo) |
| if the purchase succeeds and the dispatch is refused, the purchased train and the editable draft are still clear | `a_refused_dispatch_keeps_the_purchased_train_and_the_draft_clear` |
| the window title alone is not needed to follow the train or read the outcome | `the_roster_row_follows_the_train_and_focuses_it`; `the_train_panel_buys_selects_stops_by_visible_controls_and_dispatches` (the outcome in the side panel); `the_overview_keeps_room_for_the_outcome` |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (79 test binaries, 676 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `a21bba5`.
