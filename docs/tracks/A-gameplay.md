# Track A — a long game opens quickly

- **Objective:** a played game with over a thousand orders opens in a time a
  player accepts, with no check dropped.
- **Issue:** [#391](https://github.com/diegoami/rt3engine/issues/391). Next in
  line, not part of this slice: the wider window work of #306 and #349.
- **Why this one:** by the division of work on #450 (2026-12-24), gameplay
  adds no simulation rule until #456 has settled how checkpoints carry the
  profile.
- **Depends on:** nothing open. **Must land before** Track B starts #456,
  which changes the same store.
- **Starting revision:** `main` after the merge of this brief.
- **Fixtures:** `bash tools/cloud-setup.sh` (vanilla root and saves).
- **Owns:** `crates/engine/src/session.rs` and `crates/engine/src/session/`,
  `crates/rt3ctl/src/session_cmd.rs`, `durable.rs` and `orders_cmd.rs`,
  `crates/rt3play/src/store.rs`, `host.rs`, `host/` and `launch.rs`, their tests, a
  new `docs/evidence/open-time-v1.md`.
- **Not yours:** `crates/rt3-kit/`, `crates/engine/src/world.rs`,
  `industry.rs`, `carriage.rs`, `freight/` (Track B); `tools/oracle/`
  (Track C). If the cost lies there, report the measurement first.
- **Done when:** the four lines of #391. Measure before changing: make the
  long *Germantown* game of #387 again (or another of over 1,000 orders) by a
  scripted, repeatable command, and record where the time goes. Report times
  as before and after on the same machine and the same build profile.
- **Required tests:** a changed log line, a changed order and a changed
  checkpoint are each refused as before, with the same message; every digest
  in the existing tests and `make baseline-check` stays the same; opening and
  replaying end in the same digest as an uninterrupted run.
- **Excluded:** new rules, a new checkpoint or log version, skipping or
  sampling checks, trusting an unverified cache.
- **Deliver:** one pull request that closes #391, with the measurements.
