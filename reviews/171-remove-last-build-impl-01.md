# PR #171 implementation review, round 1

Revision covered is `c967f574415e268c0b9b8bf5fd4fff6bb1dba7a5` on
`engine/170-remove-last-build`. Both `gh pr view 171 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `47070e3244b586ec1c433c0aeb200402777e58b5`, also the tip of
`origin/main`. The pull request and
`git diff --name-only 47070e3244b586ec1c433c0aeb200402777e58b5..HEAD`
returned the same nine paths.

- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/undo_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #171 lists #170 as its closing issue. I reviewed this
third slice of milestone 9 claim C5 against #170's scope and done-when,
the supported topology, Undo and Dispatch rules in section 4 of the
client design, its Undo check and section 5, and the changed evidence.
[PR #171](https://github.com/diegoami/rt3engine/pull/171),
[issue #170](https://github.com/diegoami/rt3engine/issues/170).

## Findings

1. **Blocking. A trip kept through undo can report a piece on the deleted
   path.** Build A–V–B as path 0, build from saved piece 3 to B by joining
   path 0's committed end as path 1, then dispatch B → A. The chain walk
   represents B with path 1's vertex 1 and saves path 0's vertex 2 as
   its alias. Dispatch copies the representative into the movement path.
   Undo correctly accepts because the trip only touches path 1. The
   network returns to its pre-bridge value and the train remains at the
   right coordinates, but `movement.position()` still reports piece
   `1000004`, which belonged to path 1. B's surviving piece is
   `1000002`. The stale ID also reaches the canonical train line. The
   route and its active trip must refer to a surviving piece
   at that join while keeping the itinerary and its progress. A check on
   the kept route's piece IDs and the active train at B reproduces the
   defect. The checked-in touching-route case uses a saved-piece join,
   whose representative remains the saved piece.
   (`crates/engine/src/session.rs:325`,
   `crates/engine/src/track.rs:721`,
   `crates/engine/src/session.rs:646`,
   `crates/engine/src/session.rs:1006`,
   `crates/engine/src/session.rs:1213`,
   `crates/engine/tests/undo_orders.rs:414`.)

2. **Non-blocking. The refusal tests miss regressions in the stored stops.**
   Clearing the stored stops during a refusal, or omitting their
   restoration on undo, each passed all six checked-in undo tests.
   Dispatch B–A–B on a built chain, add a bridge, advance the clock, then
   undo the bridge and try undo twice more. On the reviewed head, the
   restored route refuses both attempts. With restoration disabled it
   incorrectly accepts the first attempt. With the refusal mutation it
   incorrectly accepts the second. The checked-in restoration cases
   start with a boot route, and the refusal helper observes only the
   state text, routes, network and trains immediately after one attempt.
   (`crates/engine/src/session.rs:1006`,
   `crates/engine/src/session.rs:1014`,
   `crates/engine/tests/undo_orders.rs:258`,
   `crates/engine/tests/undo_orders.rs:361`,
   `crates/engine/tests/undo_orders.rs:383`.)

3. **Non-blocking. The digest check can pass with the undo line omitted
   from the hash.** Filtering out only the undo line before hashing
   passed all six undo tests. Dropping the order in the existing test
   also changes the order count and leaves the player idle. I compared
   histories with two builds at tick 0 and undo of the second at tick 1
   or 2. At tick 7 the network, non-order text, order count and both
   build lines match. The reviewed head distinguishes the histories.
   The mutation makes the digests collide.
   (`crates/engine/tests/undo_orders.rs:337`,
   `crates/engine/tests/undo_orders.rs:445`,
   `crates/engine/src/session.rs:1243`,
   `crates/engine/src/session.rs:1255`.)

4. **Non-blocking. The digest evidence describes restoration as
   unconditional.** An accepted undo keeps a subsequent schedule when it
   runs on surviving track. The undo evidence covers that case, but its
   statement that a route present at an undo was dispatched on the current
   network is too broad. After an accepted undo that keeps a schedule,
   the next undo evaluates the same stops on the reduced network.
   (`docs/evidence/session-digest-v1.md:47`,
   `docs/evidence/undo-orders-v1.md:35`,
   `docs/evidence/undo-orders-v1.md:45`,
   `crates/engine/src/session.rs:1009`,
   `crates/engine/tests/undo_orders.rs:414`.)

## Verification

- `Network::without_last` starts with the same empty state and records the
  same ordered prefix of points and joins. Each call to `record` depends
  only on that prefix and the next path, so by induction the result
  reproduces commit indices, groups, station attachments, extended saved
  ends, live and consumed ends, and snap-candidate order. I checked full
  network equality for a bridge between two built chains in both commit
  orders and after removing the west extension from a saved chain
  extended at both ends. Undo of the bridge to a
  committed station end also restored the snap candidates at that end
  and restored the route through that station.
  (`crates/engine/src/track.rs:273`,
  `crates/engine/src/track.rs:303`,
  `crates/engine/src/track.rs:520`.)
- A route on a linear component traverses every edge between its smallest
  and largest stop indices, including when it reverses. Each committed
  path occupies a contiguous interval on one chain. Looking up the
  aliases gives the same interval across merged joins, and the strict
  intersection admits a single shared point. An accepted undo therefore
  leaves all scheduled stop anchors connected by surviving segments.
  The two built-only bridge orders both refused removal with a turning
  route across the bridge. With extensions at both ends of the saved
  chain, a route that turned at a saved end could lose the unused
  extension, then refused removal of the other extension it used. Finding
  1 concerns the retained piece identity in the route and train.
  (`crates/engine/src/session.rs:583`,
  `crates/engine/src/track.rs:598`.)
- The snapshot stack and the network update only after validation. A
  refused undo returns before the network replacement, stack pop or log
  append. With no replacement route, a paused trip comes back with its
  stored movement and dwell state. The player's next-start counter stays
  unchanged while there is no route. A dispatch after the build supplies a
  route and its own counter, and unwinding a later build either restores
  that route or keeps a still newer one. The checked-in same-tick check
  restores the pre-build state apart from the two appended order lines
  and their count. In an interleaved probe, replay to a point with a
  build still pending reconstructed its saved trip, undo restored it,
  both live and replayed copies refused removal of its underlying path,
  and continued state matched through trip completion. Reset recovered
  boot text and network, and a fresh build and undo restored the boot
  train again. A separate probe built between trips on a dispatched
  route. Undo left the train idle at the application tick and it started
  the restored route on the next step.
  (`crates/engine/src/session.rs:843`,
  `crates/engine/src/session.rs:971`,
  `crates/engine/src/session.rs:1106`,
  `crates/engine/tests/undo_orders.rs:337`.)
- Given the same boot inputs, the timed log determines the network,
  schedules, in-flight trips and saved build snapshots. Engine replay
  calls `apply` at each order's tick. The altered log reaches the
  expected `TrainOnTrack` refusal, and an undo with no earlier build
  returns `NothingToRemove`. The existing order text and CLI log
  vocabulary remain compatible with `SESSION_VERSION` 3.
  The CLI checkpoint still replays and checks the saved digest for
  its existing `set-horizon` vocabulary. Undo persistence is outside
  #170's scope.
  (`crates/engine/src/session.rs:26`,
  `crates/engine/src/session.rs:280`,
  `crates/engine/src/session.rs:1029`,
  `crates/engine/tests/undo_orders.rs:463`,
  `crates/rt3ctl/src/session_cmd.rs:663`,
  `crates/rt3ctl/src/session_cmd.rs:840`.)
- I reproduced all eight mutation failures listed in the undo evidence
  in an isolated copy. The checked-in assertions caught lost routes or
  trips, replacement of a later schedule, removal under a scheduled
  train, a touching point counted as a segment, a missed middle stop,
  removal in the wrong order, and empty canonical undo text.
  (`docs/evidence/undo-orders-v1.md:99`.)
- GitHub's `check` passed on the reviewed head. Formatting, Clippy, the
  diff whitespace check, all 297 fixture-free workspace tests including
  doctests, the evidence skip regression, the 84 install-backed engine
  tests, and install-backed evidence verification passed. The focused
  install-backed CLI checkpoint-resume test passed in release mode. Optional
  evidence that requires additional saves skipped. The broader
  install-backed workspace run stopped at three observer HTTP tests.
  Running the observer directly reproduced the sandbox's loopback bind
  error (`Operation not permitted`). The observer files are outside
  this change. The installation and save were read-only throughout.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47362817171).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
