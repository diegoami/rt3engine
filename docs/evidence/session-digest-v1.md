# Session digest coverage, version 5

The session snapshot digest (`state_sha256` in the observer, `Session::state_digest`
in `crates/engine/src/session.rs`) is the SHA-256 of `Session::state_line`.
It is declared engine state, not a reading of any original file. Milestone 9
claim C3 compares this digest, so this page says what it covers.

## Covered, field by field

| Line | Fields |
|---|---|
| `version` | `SESSION_VERSION` (5) |
| `boot` | SHA-256 of the effective boot world and counts, exact terrain samples and dimensions, movement path and distances, start distance, schedule, consist, saved chain, station attachments, footprint polygons and station targets |
| `rules` | ticks per month, boot horizon in months, seed, fare per car trip, cost per tick, cost per unit, initial cash, competitor start tick, competitor interval |
| `tick` | session tick, economy month, the horizon in force in months or `none` (version 3; version 2 held the clock bound in ticks) |
| `company` (player, competitor) | cash, revenue, costs, trips, first profitable trip |
| `train` (player, competitor) | movement tick, distance, speed, stopped, piece, position, next stop, dwell remaining, start distance, or `idle` |
| `schedule` | the AI next-start counters `player_next_start`, `competitor_next_start` (added in version 2); not the rail line's `Session.schedule` stops, see below |
| `economy` | rules and current random generator state |
| `cargo` | count, then name, index, stock, price, base price, factor, production and demand per cargo |
| `orders` | count, then one `order <at_tick> <canonical order>` line per applied session order, in order (version 3): `set-horizon <months or none>`, since #164 `build-track-path` with its points and joins ([track-orders-v1.md](track-orders-v1.md)), since #167 `assign-schedule` with its train, stops and dwell ([dispatch-orders-v1.md](dispatch-orders-v1.md)), since #170 `remove-last-build` ([undo-orders-v1.md](undo-orders-v1.md)), and since #173 `buy-train` with the locomotive and the cars ([buy-orders-v1.md](buy-orders-v1.md)), and since M10 C5 `build-station <x> <z> <heading>` ([m10-stations-v1.md](m10-stations-v1.md)); a session with an objective also has an `outcome` line before the economy state and an `objective` line in its boot input ([m10-objective-v1.md](m10-objective-v1.md)) |

## Session orders and replay

Declared engine rules (`crates/engine/src/session.rs`), from the client
design's section 5 ([m9-client-ui.md](../m9-client-ui.md)):

- **One horizon.** `Session.horizon_months` bounds the clock and the economy
  together: the clock stops at `horizon_months × ticks_per_month`, and the
  economy steps a month only while its month is below `horizon_months`.
  `None` is unbounded, up to `u32::MAX` months, where the economy's month
  counter ends and the session finishes. A session boots with
  `rules.months`, so a bounded run behaves as before this change. Every field
  of `Session` is private and read through an accessor of the same name
  (`tick()`, `player()`, `rules()`, `horizon_months()`, `orders()` and the
  rest). Its state changes only by stepping, by `Session::apply` and by
  `Session::reset` (back to the boot horizon and an empty list), so the
  clock, the companies, the trains, the AI counters and the economy cannot
  move without replay seeing the same change. `compile_fail` doctests on
  `Session` pin this for the rules, the horizon, the order list, the tick,
  an AI counter and a company.
- **Session orders.** `Session::apply` applies an order at the current tick
  and records it with that tick (`at_tick`). There are five.
  `BuildTrackPath` (since #164) lays a declared track path, validated against
  the session's track world and network, and is refused with
  `Track(reason)` ([track-orders-v1.md](track-orders-v1.md)); it clears the
  player's schedule (since #167). `AssignSchedule` (since #167) binds the
  player's train to a chain, and is refused with `Dispatch(reason)`
  ([dispatch-orders-v1.md](dispatch-orders-v1.md)). `RemoveLastBuild`
  (since #170) removes the last path and, if the player has no route and has
  bought no train since that build, gives back the route and trip the build
  cleared. It is refused with
  `Undo(reason)`
  ([undo-orders-v1.md](undo-orders-v1.md)). `BuyTrain` (since #173)
  replaces the player's one train under the next id and clears its route,
  and is refused with `Buy(reason)` ([buy-orders-v1.md](buy-orders-v1.md)).
  `SetHorizon {months}` raises the horizon (`None` removes it). It is
  refused with `HorizonNotRaised` unless it raises the months the session may
  run: a month count above the current one, or none while a bound below
  `u32::MAX` months is in force. A refused order changes
  nothing. Removing the bound through an order is a declared extension of the
  design's `SetHorizon {months}`.
- **Replay.** `Session::replay(boot, orders, to_tick)` steps the boot session
  to each order's `at_tick`, applies it, and steps to `to_tick`. It fails
  with a named reason: `Backwards` (a tick before the session's),
  `HorizonReached` (the horizon stopped the clock first) or `Refused`.
  Replay alone detects a dropped or altered order only when the change makes
  a later tick unreachable, puts a tick before the previous one, or makes an
  order refused: a log that drops a raise
  fails at the old bound. Otherwise, for example a raise dropped from a log
  whose checkpoint lies before the old bound, replay succeeds with a
  different state, and comparing the result with the checkpoint's recorded
  digest is what refuses it. That comparison belongs to the joined
  checkpoint (C3).

Checks, all in `crates/engine/tests/session.rs` and fixture-free:
`one_horizon_bounds_the_clock_and_the_economy` (the economy month passes the
old bound after a raise; unbounded after removal),
`a_horizon_that_is_not_raised_is_refused_and_changes_nothing`,
`replay_of_timed_orders_matches_the_live_run` (also resuming from a
checkpoint between the orders), `replay_refuses_with_named_reasons`,
`session_digest_covers_the_applied_orders`,
`the_tick_line_carries_the_horizon_in_force` (the `tick` and `orders`
lines, text exact), `the_digest_tells_apart_histories_that_end_alike` (two
histories with the same final tick, month and horizon and the same order
ticks) and `reset_restores_the_boot_horizon_and_clears_the_orders`; the unit
test `an_unbounded_session_stops_at_the_last_economy_month` in
`session.rs` covers the cap. The unit test
`session_digest_covers_each_part_after_a_checkpoint` changes, after a
session has run three ticks, only a cargo price, only the player's cash, only
the competitor's next start or only the player train's distance, and each
gives a digest unlike the base and unlike the others.

The CLI writes and reads session orders through `rt3ctl sim session`: its
joined checkpoint, timed log and their transactional writes (#112) are in
[session-checkpoint-v1.md](session-checkpoint-v1.md).

## Not covered

- The client's orders are engine session orders: track paths since #164,
  `AssignSchedule` since #167, `RemoveLastBuild` since #170 and `BuyTrain`
  since #173. The CLI and the client do not issue them yet. A new order
  joins the `orders` lines, and any state it adds that is not
  a function of the boot state and the order list needs its own line. The
  track network a path builds is such a function, so it adds no line
  ([#147](https://github.com/diegoami/rt3engine/issues/147), design
  section 5).
- Equivalent installation data can reproduce the same boot state. The
  digest binds the effective inputs, so unused catalogue records and paths
  on the local filesystem can differ.
- View state (pan, zoom, selection, tool) is deliberately outside the digest.
- The M6 `OrderState` checkpoint digest is a separate value and excludes
  economy, company and AI state (`orders-v1.md`).

## Version history

- Version 5 hashes the effective boot inputs and the active trains' schedule
  progress. The session caches the boot digest and invalidates it when a boot
  option changes. The CLI test resumes against identical data under a second
  install root, then rejects changed footprint and consist inputs. Version 4
  pairs still require a matching older client. See #261.

- Version 4 encodes hashed `f64` values as sixteen hexadecimal IEEE 754 bit
  digits and includes the economy inputs that change later prices. The
  regressions perturb cash, price and movement by 0.0000001 and vary the
  cargo factor at boot. Older session checkpoint versions are refused by
  the existing checkpoint version check. See #251 and #252.

- Version 2 changes the `version` line and adds the `schedule` line, and
  changes every session digest. The goldens in the engine, boot and observe
  tests and the regenerated save-entry evidence were updated for that reason
  alone (reverting both edits reproduces the old golden).
  `session_digest_covers_the_ai_schedule` (a unit test in
  `crates/engine/src/session.rs` since the counters became private) shows
  that changing only one
  next-start counter changes the digest.
- Version 3 (2026-12-02, [#147](https://github.com/diegoami/rt3engine/issues/147))
  changes the `version` line, puts the horizon in months (or `none`) on the
  `tick` line in place of the clock bound in ticks, and adds the `orders`
  lines. Every session digest changes. Rebuilding the version 2 text from the
  version 3 text of `session_digest_is_stable` (version number, horizon times
  ticks per month, no `orders` lines) reproduces its version 2 golden, so the
  goldens in the engine, boot and observe tests and the regenerated
  save-entry evidence changed for these edits alone; every non-digest
  assertion in those tests is unchanged. `session_digest_covers_the_applied_orders`
  shows that one accepted order, or its tick, changes the digest.
- #164 adds the `build-track-path` order text and no other line. The text
  of a session without such an order is unchanged, so every existing digest
  and golden stands and `SESSION_VERSION` stays 3.
- #167 adds the `assign-schedule` order text and no other line, and
  `SESSION_VERSION` stays 3. A session with neither a `build-track-path` nor
  an `assign-schedule` order has the same text as before, so every existing
  digest and golden stands. A session that builds does not: an accepted
  build now clears the player's route, so from then on its trains and digest
  differ from what the #164 engine gave. No persisted log can hold such an
  order yet (until #181 the CLI's session log read and wrote only
  `set-horizon`).
- #170 adds the `remove-last-build` order text and no other line: what a
  build cleared is a function of the boot state and the order list.
  `SESSION_VERSION` stays 3, and a session without the order has the same
  text as before.
- #173 adds the `buy-train` order text and no other line: the player's
  consist and train id are a function of the boot state and the order list.
  `SESSION_VERSION` stays 3, and a session without the order has the same
  text as before.
