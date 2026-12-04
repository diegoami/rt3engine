# PR #171 implementation review, round 2

Revision covered is `35e30730364044ab7b5528597f0296f7cbab7ad7` on
`engine/170-remove-last-build`. Both `gh pr view 171 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `47070e3244b586ec1c433c0aeb200402777e58b5`. The pull request and
`git diff --name-only 47070e3244b586ec1c433c0aeb200402777e58b5..HEAD`
returned the same ten paths.

- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/undo_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`
- `reviews/171-remove-last-build-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #171 lists #170 as its closing issue. I reviewed this
third slice of milestone 9 claim C5 against #170’s scope and done-when,
the supported topology, Undo and Dispatch rules in section 4 of the client
design, its C2/C5 Undo check, section 5, and the changed evidence.
[PR #171](https://github.com/diegoami/rt3engine/pull/171),
[issue #170](https://github.com/diegoami/rt3engine/issues/170).

## Findings

1. **Non-blocking. The undo tests miss a refusal that depends on a built-track
   join’s vertex alias.** I restricted the last-path lookup to its own
   represented vertices and aliases at saved pieces. All eight checked-in
   undo tests passed. In a separate probe, the last path was a two-vertex
   bridge between two built chains. A B → C → B schedule crossed that
   bridge and reversed. The reviewed head refused undo in both commit
   orders for the two older chains. The mutation incorrectly accepted
   undo because one of the bridge’s two vertices was represented by
   an older built vertex. The checked-in bridge regression exercises an
   accepted undo at a shared endpoint. A regression with a route across
   a built-only bridge would exercise the refusal.
   (`crates/engine/src/session.rs:631`,
   `crates/engine/src/track.rs:598`,
   `crates/engine/src/track.rs:721`,
   `crates/engine/tests/undo_orders.rs:440`.)

2. **Non-blocking. Two descriptions narrow the cases the code handles.**
   The comment on the route check says every dispatched route was
   dispatched on the current network. An earlier undo can keep a route
   from a larger network, which the evidence now correctly explains.
   The same evidence describes single-point contact at the start of
   the path. Contact at either end allows undo. The kept-route regression
   touches B at the bridge’s final vertex.
   (`crates/engine/src/session.rs:608`,
   `crates/engine/src/session.rs:1046`,
   `docs/evidence/undo-orders-v1.md:28`,
   `crates/engine/tests/undo_orders.rs:440`.)

## Round 1 findings

1. **Fixed.** In the original B → A case, removing the bridge changes
   B’s piece ID from `1000004` to `1000002` in the route and in the active
   trip. The route equals a dispatch on the surviving track, movement
   progress is preserved, and the trip completes. Disabling relabeling
   failed the new regression. Disabling only the movement update also
   failed it. The implementation substitutes piece IDs in place and
   preserves the schedule, movement progress and dwell state.
   (`crates/engine/src/session.rs:583`,
   `crates/engine/tests/undo_orders.rs:440`.)

2. **Fixed.** After a later build clears B → A → B, undo restores that
   route and both further attempts to remove its underlying path are
   refused. Omitting stop restoration and clearing stops on a refused
   undo each failed the new regression.
   (`crates/engine/src/session.rs:1032`,
   `crates/engine/tests/undo_orders.rs:474`.)

3. **Fixed.** The two timed histories use identical builds and reach the
   same network and non-order text. Only the undo tick varies. Filtering
   out just the undo line before hashing made their digests equal and
   failed the new assertion.
   (`crates/engine/tests/undo_orders.rs:528`,
   `crates/engine/src/session.rs:1276`.)

4. **Fixed in the evidence.** The digest evidence makes restoration
   conditional on the absence of a route. The undo evidence covers a
   dispatch kept from a larger network and the resulting ID update.
   Finding 2 records the remaining comment and endpoint wording.
   (`docs/evidence/session-digest-v1.md:47`,
   `docs/evidence/undo-orders-v1.md:35`,
   `docs/evidence/undo-orders-v1.md:46`.)

## Verification

- **Topology.** `without_last` starts with the same empty network and
  supplies `record` the same ordered prefix of points and joins. Each
  call reconstructs its commit index, groups, attached stations,
  extended saved ends, and live and consumed ends from that prefix.
  This preserves the order of snap candidates as well as which
  candidates are legal. I compared the complete network and the snap
  candidates at the shared station point after undoing an unused
  built-only bridge in both older-path commit orders. I also compared
  the complete network after undoing an extension at each end of the
  saved chain.
  (`crates/engine/src/track.rs:273`,
  `crates/engine/src/track.rs:303`,
  `crates/engine/src/track.rs:520`.)

- **Refusals and retained routes.** On a simple chain, travelling the
  ordered stops traverses exactly the edges between their lowest and
  highest indices, even with reversals. The last path has its own
  contiguous interval when its merged vertices are resolved. Strict
  interval overlap requires a shared edge. When undo is accepted,
  keeping the same ordered stops on the surviving chain preserves the
  points along each leg, even if the chain walk changes direction
  or which vertex represents a join. I exercised both orientations of
  saved-chain extension and a kept built-only route, then attempted
  another undo of track that route used. Refusals returned before
  replacing the network, popping the saved route or appending an order.
  `NothingToRemove` was covered both at boot and after removing all
  paths.
  (`crates/engine/src/session.rs:532`,
  `crates/engine/src/session.rs:614`,
  `crates/engine/src/session.rs:1032`,
  `crates/engine/tests/undo_orders.rs:492`.)

- **Restoration and elapsed ticks.** The snapshot stack follows the
  build stack. A build takes the complete trip, including its movement,
  stops and dwell. While the route is absent the player’s next-start
  counter stays at the value the build found. Any intervening successful
  dispatch supplies a route and its own counter. If a later build clears
  that route, undo must unwind the later build first, and either restores
  the dispatch or retains a newer route. I replayed to a checkpoint
  while a dispatched trip was suspended, then restored it in both the
  live and replayed sessions. Both kept a subsequent replacement
  schedule through another build and undo on unused track, refused
  removal of the scheduled route’s track, and agreed through trip completion.
  The checked-in same-tick test compares the network, route, trip and
  canonical text apart from the two appended order lines and their
  count.
  (`crates/engine/src/session.rs:1002`,
  `crates/engine/src/session.rs:1139`,
  `crates/engine/tests/undo_orders.rs:337`.)

- **Replay, reset and compatibility.** The same boot inputs and timed
  orders reconstruct the route, trip, saved stops and build snapshots,
  including when replay ends with a build still pending undo. Replay
  calls `apply` at each order’s tick and the altered log is refused at
  the undo. My built-only probe also checked reset against the boot
  network, trains, route and state text. Version 3 still writes every
  timed order and count. The new state fields change neither the text
  nor the effects of orders in sessions without undo. The existing CLI
  checkpoint continues to replay and verify its `set-horizon` log.
  Persisting undo in a CLI or client checkpoint is outside #170’s
  scope.
  (`crates/engine/src/session.rs:26`,
  `crates/engine/src/session.rs:280`,
  `crates/engine/src/session.rs:874`,
  `crates/engine/src/session.rs:1062`,
  `crates/rt3ctl/src/session_cmd.rs:663`,
  `crates/rt3ctl/src/session_cmd.rs:840`.)

- **Tests and evidence.** In a scratch copy I reproduced the assertion
  failures for all twelve mutations listed in the undo evidence. The
  checked-in tests catch loss of a route, trip or stops, overwriting a
  replacement schedule, unsafe undo, counting a touch as a shared
  segment, missing a reversal, removing the wrong path, and losing undo
  from the canonical text or hash. The extra topology and replay
  probes passed on the reviewed source.
  (`docs/evidence/undo-orders-v1.md:116`.)

- **Gates.** GitHub’s `check` passed on the reviewed revision. Formatting,
  Clippy, diff whitespace, all 299 fixture-free workspace tests including
  doctests, the 92 engine tests with the fixture enabled including
  doctests, the focused install-backed CLI checkpoint-resume test,
  install-backed evidence verification, and the evidence skip regression
  passed. The optional evidence checks that require additional saves
  skipped. Local install-backed testing covered the engine and the
  focused CLI test. The installation and fixture were read-only.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47366987296/job/145159339897).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #171 (merge `0802242`) on this clean round, at head `551d969`
(35e3073 plus this review), closing #170, the third slice of M9 claim C5.
The later C5 slices (`BuyTrain` and `NoCompany`, footprints and station
points from the save with the one-graph agreement, client and CLI wiring)
stay with the claim. Session version 3 follows the owner's decision on
#164. CI `check` passed on the head. `make fmt`, `make clippy` and
`make test` with RT3_HOME and RT3_TRACK_SAVE set, on a private target
directory, at 35e3073: exit 0, 299 passed and 0 failed. Findings 1–2 of
this round are #172.

— Claude Opus 5.5 (claude-opus-5-5), implementer
