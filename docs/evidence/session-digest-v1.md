# Session digest coverage, version 2

The session snapshot digest (`state_sha256` in the observer, `Session::state_digest`
in `crates/engine/src/session.rs`) is the SHA-256 of `Session::state_line`.
It is declared engine state, not a reading of any original file. Milestone 9
claim C3 compares this digest, so this page says what it covers.

## Covered, field by field

| Line | Fields |
|---|---|
| `version` | `SESSION_VERSION` (2) |
| `rules` | ticks per month, months, seed, fare per car trip, cost per tick, cost per unit, initial cash, competitor start tick, competitor interval |
| `tick` | session tick, economy month, `horizon_ticks` |
| `company` (player, competitor) | cash, revenue, costs, trips, first profitable trip |
| `train` (player, competitor) | movement tick, distance, speed, stopped, piece, position, or `idle` |
| `schedule` | the AI next-start counters `player_next_start`, `competitor_next_start` (added in version 2); not the rail line's `Session.schedule` stops, see below |
| `cargo` | count, then name, stock, price per cargo |

## Not covered

- Order-derived state of the interactive client (track paths laid, consists
  bought, chain bindings, running schedules) does not exist in `Session` yet;
  it belongs to the client slice and must be added to this text when it does
  (issue 147, design section 5).
- The boot-declared scenario: the map/world, the path, the rail line's
  schedule (`Session.schedule`, its stops) and the consist are not hashed.
  They are constant across the sessions C3 compares, but two sessions that
  differ only in them share a digest.
- View state (pan, zoom, selection, tool) is deliberately outside the digest.
- The M6 `OrderState` checkpoint digest is a separate value and excludes
  economy, company and AI state (`orders-v1.md`).

## Version history

- Version 2 changes the `version` line and adds the `schedule` line, and
  changes every session digest. The goldens in the engine, boot and observe
  tests and the regenerated save-entry evidence were updated for that reason
  alone (reverting both edits reproduces the old golden).
  `session_digest_covers_the_ai_schedule` shows that changing only one
  next-start counter changes the digest.
