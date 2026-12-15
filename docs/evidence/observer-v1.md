# Browser observer over a live session (v1)

Claim level: **declared observer**. The local server, client, controls and the
bounded run are a declared v0; original observer UI and campaign breadth are
not recovered. Established 2026-11-28, milestone 7, claims C1–C4.

## Endpoints

`rt3ctl observe <map> --track-save <save>` binds `127.0.0.1` only. The save's
source map must match the loaded map.

| Endpoint | Method | Content |
|---|---|---|
| `/` | GET | static HTML/JS client |
| `/api/map.png` | GET | north-up terrain PNG from the loaded world |
| `/api/state` | GET | live snapshot JSON (read-only) |
| `/api/control` | POST | `step`, `reset`, `start`, `pause`, `speed` |

The server is single-threaded and uses only the standard library plus
`serde_json`; it adds no runtime web dependency. It serves fixed endpoints
only, never the filesystem, and never writes to the installation.

## Session

One `engine::session` joins the released models on one clock:

- one tick is one simulated second;
- the economy steps one month every 30 ticks;
- the player's trips are sequential from tick 0;
- the competitor v0 starts at tick 300 and repeats every 300 ticks;
- completed trips credit the declared fare and operating costs.

The bounded acceptance run is British Isles with the private populated save,
the typed `PlanetL` consist, default 5-tick dwell, seed 0, 24 months (720
ticks) and the default competitor policy.

## Snapshot

`/api/state` returns the tick, month, horizon, running and finished flags, speed, both
companies (cash, revenue, costs, trips, first profitable trip), both trains
(active, movement tick, distance, speed, piece, x/y/z, stopped), the 41 cargo
states (name, stock, price) and a canonical SHA-256. The hash covers the
session state only; the UI flags are not part of the simulation hash.

## The page ([#109](https://github.com/diegoami/rt3engine/issues/109), [#110](https://github.com/diegoami/rt3engine/issues/110))

The client is `crates/rt3ctl/src/observer.html`.

- **Layout.** Two columns (map, then the panels) where more than 760 CSS
  pixels are available; one stacked column at 760 or less, which is a phone
  and a desktop zoomed to the same width (a 1440-pixel window at 400% is 360
  CSS pixels). The header wraps, rows wrap, and no panel has a minimum width,
  so the page does not scroll sideways: at 360 px the old page measured 489.
- **Economy.** A table headed Cargo, Stock and Price. It shows the first 12
  cargo types and a button, "Show all N", that shows all of them in a
  scrollable region (`tabindex=0`, labelled) that the arrow keys, Page keys
  and End scroll; the button states `aria-expanded` and folds it back. With
  12 or fewer types there is no button. Each poll updates the cells in place,
  so the expanded view, the focus and the scroll position survive it.

`tools/observer-browser-check.js` checks both in Chromium with a synthetic
state (no installation, no save): widths 320, 360, 480, 760, 761, 1024 and
1440 (no sideways scroll, nothing outside the viewport, one or two columns as
specified), 5, 12, 13 and 41 cargo types (rows, headings, the button, a
keyboard-only path to the last cargo and its stock and price, a poll keeping
scroll and focus and updating the numbers) and a finished run (#108). It
needs `playwright` for node and is not part of `make test`:

```sh
node tools/observer-browser-check.js            # prints ok/FAIL lines; exit 1 on a failure
```

Run against the pre-change page it fails the layout checks at 320 to 480 px
and every Economy check (the issues' cases); it passes on this one.

## Dispatch and the trip receipt ([#111](https://github.com/diegoami/rt3engine/issues/111))

The Dispatch panel answers three questions for a returning player: where the
train is going, what decision is theirs, and what the trip earned. It is an
observer feature; the M9 client keeps its own design element S12
(`docs/m9-client-ui.md`) and this claims nothing for milestone 9.

- **Route.** A bar from the first station to the last, with the train's mark
  at distance over route length, and a note naming the locomotive, its cars
  and the destination. The station names are the engine's declared labels
  (the save's station records are not decoded); the note says so.
- **The choice.** One number: the ticks the train waits at the first station
  before it leaves (0 to 600; `--dwell` sets the first run's). **Dispatch**
  starts a new run from tick 0 on the same map, route, train and seed with
  that wait, and starts it running, so only the wait differs between runs.
  `POST /api/control {"action":"dispatch","dwell":N}`; a missing or
  out-of-range dwell is a 400 and changes nothing. `reset` keeps the last
  dispatched wait.
- **The receipt.** When a trip arrives: the trip number, endpoints, arrival
  tick, ticks elapsed and the wait; the fare (cars times the fare per car);
  the cost of the ticks and of the distance; the change in cash; cash before
  and after. They are the figures the company was credited with
  (`Session::trip_receipts`, the same rules as `engine::company`), listed
  as parts: the receipts add up to the Cash panel. The state carries `route`,
  `rules` (fare per car, cost per tick, cost per unit), `receipts` (the last
  eight) and `first_trips`.
- **Comparing waits.** `first_trips` keeps the first trip of each earlier run,
  one per wait, so a second run with another wait shows what it did to the
  elapsed ticks and the costs. The same wait twice is the same run
  (same seed, same digest).

The receipts are a view of the run: not in the state digest, rebuilt by a
reset or a replay (`session.rs`, `a_trip_receipt_splits_what_the_company_was_credited`
and `the_receipt_log_keeps_the_latest_trips`). The server test
`observer_dispatches_with_a_dwell_and_explains_the_first_trip`
(install-backed) checks the receipt's parts against the declared rules and the
Cash figures, that the same dispatch repeats exactly, and that a wait 50 ticks
shorter shortens the trip by exactly 50 ticks and raises the net. The page
is checked in a browser by `tools/observer-browser-check.js`.

## Controls and determinism

**The horizon ([#108](https://github.com/diegoami/rt3engine/issues/108)).**
`finished` is the session's own check (the tick has reached the horizon).
A finished session is never `running`: autoplay and `step` that reach the
horizon clear the flag, and `start` there leaves it clear and the state
unchanged. The client then shows "Run complete at tick N (month M of M).
Press Reset to run it again.", disables Start and Step and marks Reset;
`reset` starts the run over, paused. Pinned by
`observer_reports_completion_and_stops_running_at_the_horizon`
(`crates/rt3ctl/tests/observe.rs`, install-backed, a one-month run), which
fails without the fix: the issue's case read `running: true` at tick 30
indefinitely.

`start`/`pause` set the server's wall-clock stepping flag, `speed` sets ticks
per second (1–120), `step` advances exactly `ticks` (1–1000), and `reset`
returns to tick 0. State reads never mutate the session. While paused, a
scripted sequence of `step`/`reset` controls reproduces byte-identical state
hashes; the HTTP check compares split steps (5 + 5) with one 10-tick step.

## Acceptance run result

At tick 720 (month 24) the headless acceptance run reports:

- player: 3 completed trips, revenue 3,000.0, costs 602.2163704034828, cash
  2,397.7836295965176, first profitable trip 1, one trip in progress;
- competitor: 1 completed trip, revenue 1,000.0, costs 200.73879013449425,
  cash 799.2612098655057, first profitable trip 1, one trip in progress;
- state hash
  `8c97f524dd83d1900c0191a8283ba4c656421ae895dec1969e62d831573e9d58`.

The owner watched the same run in the browser on 2026-11-28 from the printed
loopback URL, starting it from the client and observing the map, train and
economy panels to tick 720 / month 24; the final hash was
`8c97f524dd83d1900c0191a8283ba4c656421ae895dec1969e62d831573e9d58`. The
owner's confirmation in conversation is the acceptance act; this record names
it.

**Note, 2026-12-02 (session version 2).** The session digest now also hashes
the AI schedule (`schedule` line; see
[session-digest-v1.md](session-digest-v1.md)). The same 720-tick run therefore
digests to
`f249a9f188c2f8f481f630dbec84a4d2b1f9409bc80878fda55572c2577f4bdd`, the value
in `crates/rt3ctl/tests/observe.rs`. The run itself is unchanged; the
acceptance above stands for session version 1 and the hash recorded with it.

**Note, 2026-12-02 (session version 3).** The `tick` line carries the one
horizon in months instead of the clock bound in ticks, and an `orders` count
closes the text ([#147](https://github.com/diegoami/rt3engine/issues/147)).
The observer's `months` and `horizon_ticks` fields report the session's
horizon; for the observer's bounded sessions they are the values they were.

**Session version 5, 2026-12-15.** The current digest binds the effective
boot inputs and active schedule progress ([session-digest-v1.md](session-digest-v1.md)).
The same run digests to
`51c0089a5207cced537b1b745aa460f96ad1b26a7868ee071c737de6f4790b21`.

## Tests

- `crates/engine/tests/session.rs` — stepping, the exact month-boundary tick
  (month 0 just before it, month 1 on it, in both the synthetic and the
  fixture session), cash accrual, competitor policy, reset/replay determinism,
  invalid rules, a golden synthetic digest, and the install-backed
  private-fixture acceptance run with its golden hash and company figures.
- `crates/rt3ctl/tests/observe.rs` — the printed loopback address, client HTML
  and all control ids, PNG signature, snapshot schema, read-only state reads,
  step/reset replay, start/pause/speed (including a hash-neutral speed change),
  the 720-tick golden acceptance hash, and refusal of a save for another map.
  Oversized headers and bodies are rejected with `413` and the connection is
  drained before closing.

## Open / divergences

- The UI is a declared v0, not the original observer; the map is a terrain
  image without train position overlays, and the panels are text.
- No player build/command surface, save entry, campaign objectives, MCP, 3D
  client, authentication or recording/export is included.
- The run is the bounded declared scenario above; it is not campaign breadth.
- Station labels and the station-to-path link remain declared and open in
  [#62](https://github.com/diegoami/rt3engine/issues/62).

## Reproduce

```sh
export RT3_HOME="${RT3_HOME:?set RT3_HOME to the installation root}"
export RT3_TRACK_SAVE="review-tmp/saves/b1.gms"
cargo test -p engine --test session
cargo test -p rt3ctl --test observe
target/debug/rt3ctl observe "British Isles" --track-save "$RT3_TRACK_SAVE"
```
