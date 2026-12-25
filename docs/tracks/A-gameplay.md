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

**Done with #482, #391 stays open:** a long game opens in 11 to 12 s on an
idle machine and in 26 to 28 s on a busy one. What is left is the replay
itself, on one thread ([open-time-v1.md](../evidence/open-time-v1.md)).

## Second slice: the train roster is filtered and sorted

- **Issue:** [#485](https://github.com/diegoami/rt3engine/issues/485).
  Branch `claude/track-a-gameplay` again, from `main` after #482.
- **Owns:** `crates/rt3play/src/chrome.rs`, `chrome/`, `host.rs`, `host/`,
  `skin.rs` and `words.rs`, a list model in `crates/client-core/`, their
  tests, a new `docs/evidence/ui-roster-v1.md`. A figure the session has and
  does not show may get a read-only function in a new
  `crates/engine/src/session/roster.rs`; nothing else under `session`.
- **Not yours any more:** `session.rs`, `session_cmd.rs`, `durable.rs`,
  `store.rs` and `launch.rs` (Track B, for #456).
- **Done when:** the issue's acceptance criteria. A filter for a figure the
  session does not keep is listed and left out; no state is added for it.
- **Required tests:** the subset shown with several trains; the reset; no
  write, no log line and the same digest after filtering; the roster without
  a filter the same picture as before.
- **Excluded:** orders from the roster, #486 and #483.

**Done with #497 and #501, #485 stays open** for profit by train, which needs
the fuel counted by train in the session.

## Third slice: towns gain and lose buildings

- **Issue:** [#494](https://github.com/diegoami/rt3engine/issues/494). The one
  change of a simulation rule while it runs.
- **Step 1, no engine change:** how the original decides, from `0x00421c20`
  and `0x004235c0`, checked against the saves of `RT3_BASELINE_RUNS` by a rule
  declared before; a new `docs/evidence/town-change-v1.md`. Fixtures:
  `bash tools/cloud-setup.sh ghidra profiles research`, and JDK 25.
- **Step 2:** a design to the orchestrator before code, then the engine.
- **Owns:** `crates/engine/src/freight/`, `builders.rs`, a new engine module,
  `session.rs` where the month turns, their tests. **Not:** `crates/rt3ctl/`
  (Track B, #457), `tools/oracle/` (Track C, who runs the original for it).
- **Required:** games kept before it keep their digests; the change comes
  under a new version in `boot`.

**Done with #512:** the monthly step, under `boot.towns` 1.

## Fourth slice: the window follows the towns, then the yearly change is read

- **First:** an industry that goes leaves the picture and the words at once
  (`crates/rt3play/src/host/works.rs`, lent for it).
- **Then, static only:** by what rule a town's size moves as a year begins
  (`0x00422320`), declared and held against Track C's nine year's turns; and
  what the table at `0x0062b300` refuses.
- **Not now:** either in the engine. The place for a rule change is Track B's
  for A and B of #455.

**Done with #517, #525 and #527:** the window follows the towns; the sizes, the
seats and the count of trains are read; two reasons for the missing first line
of *British Isles* are refuted.

## Fifth slice: `towns` 2, then the seats

- **First:** a town's size by the year, after Track B's D, with its six sums.
- **Then:** [#523](https://github.com/diegoami/rt3engine/issues/523), once the
  owner has decided on the optional seats.
- **Waiting:** [#529](https://github.com/diegoami/rt3engine/issues/529), what
  differs on a campaign map.
