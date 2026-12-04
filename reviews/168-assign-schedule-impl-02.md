# PR #168 implementation review, round 2

Revision covered is `165bfe2585a0032348c89c599dcd48cf2c42a85e` on
`engine/167-assign-schedule`. Both `gh pr view 168 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `e691f4563591d53956c5cc1b76dfb0932fc6b964`, which is also
`origin/main`. The pull request and
`git diff --name-only e691f4563591d53956c5cc1b76dfb0932fc6b964..HEAD`
returned the same ten paths.

- `crates/engine/src/movement.rs`
- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/dispatch_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `reviews/168-assign-schedule-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #168 lists #167 as its closing issue. I reviewed this
second slice of milestone 9 claim C5 against #167's scope and done-when,
the supported topology, dispatch and end-to-end sequences in section 4
of the client design, section 5, and the changed evidence.
[PR #168](https://github.com/diegoami/rt3engine/pull/168),
[issue #167](https://github.com/diegoami/rt3engine/issues/167).

## Findings

1. **Non-blocking. The digest regression can pass when canonical stop
   order is lost.** The test varies the first station and waits 40 ticks
   after dispatch, so the train lines can account for the difference.
   Sorting the stops only when writing the canonical order passed all
   ten dispatch tests. At the application tick, `[5, 6, 1]` and
   `[5, 1, 6]` have identical non-order lines. On the reviewed head their
   digests differ. The sorting mutation makes them collide. Checking
   this pair before stepping would isolate the order's contribution.
   (`crates/engine/tests/dispatch_orders.rs:595`,
   `crates/engine/src/session.rs:261`.)

2. **Non-blocking. The fixture regression allows dispatch from the
   wrong saved pieces.** Using the decoded track slot directly as the
   graph index passed all ten dispatch tests with the fixture enabled.
   Bath's track slot is 3 and its graph index is 2. Gloucester's
   track slot is 8 and its graph index is 7. The reviewed head maps
   both correctly, and a scratch assertion on those indices and the
   corresponding chain points caught the mutation. The checked-in test
   verifies names and a completed trip but can pass with both stations
   placed at the wrong points.
   (`crates/engine/tests/dispatch_orders.rs:661`,
   `crates/engine/tests/dispatch_orders.rs:674`,
   `crates/engine/src/session.rs:1180`.)

3. **Non-blocking. The synthetic trip test only checks whether cash
   changed.** Adding one unit of cost to player trips after dispatch
   passed all ten dispatch tests. On the reviewed head I checked the
   exact cash change using the per-car fare, 2D route length and
   elapsed movement ticks including dwell. This check failed with the
   added cost. The dispatch path uses the normal credit calculation.
   (`crates/engine/tests/dispatch_orders.rs:341`,
   `crates/engine/src/session.rs:1043`.)

4. **Non-blocking. Two descriptions of station geometry are broader
   than the implemented rules.** A station join creates no link to
   another part, but a later path can continue the joined end and leave
   the station inside the chain, as the continuation regression shows.
   Also, the repeated-stop rule concerns distance traveled *along the
   leg*. I dispatched between distinct saved points with the same 2D
   coordinates and a point 30 units away between them. The 60-unit leg
   applied and completed a trip. The evidence's repeated-stop row
   implies that equal coordinates alone trigger refusal.
   (`docs/evidence/dispatch-orders-v1.md:15`,
   `docs/evidence/dispatch-orders-v1.md:70`,
   `crates/engine/tests/dispatch_orders.rs:517`,
   `crates/engine/src/session.rs:577`.)

## Round 1 findings

1. **Fixed.** The continued B end resolves at chain index 4 under both
   built vertex ids. The saved piece retains its own id where the new
   path joins it. The continued-end test checks both aliases and
   successfully dispatches to and from B. Removing the alias lookup
   failed that test.
   (`crates/engine/src/track.rs:586`,
   `crates/engine/src/track.rs:706`,
   `crates/engine/tests/dispatch_orders.rs:541`.)

2. **Fixed.** The projected leg between distinct anchors with zero
   accumulated 2D distance returns `RepeatedStop` before schedule
   construction, including when it follows a positive leg. The same
   test completes a 30-unit leg that crosses the coincident points.
   Disabling the projected-distance check reproduced the panic.
   (`crates/engine/src/session.rs:573`,
   `crates/engine/src/session.rs:585`,
   `crates/engine/tests/dispatch_orders.rs:563`.)

3. **Fixed.** Train and count checks lead, all memberships are checked
   before chain comparison, and the distance check follows it.
   Restoring the combined loop made `[5, 0, 9]` return
   `StopsOnDifferentChains { station: 0 }` instead of
   `StopNotOnChain { station: 9 }`. The refusal helper now compares
   the state text, route, whole network and both trains.
   (`crates/engine/src/session.rs:549`,
   `crates/engine/tests/dispatch_orders.rs:258`,
   `crates/engine/tests/dispatch_orders.rs:375`.)

4. **Fixed.** Apply creates the trip at the first stop at tick 11, with
   movement tick and distance both zero. Replay to tick 11 reproduced
   the live train and canonical text. Deferring construction to the
   next step failed the new paused-state assertion.
   (`crates/engine/src/session.rs:915`,
   `crates/engine/tests/dispatch_orders.rs:315`.)

5. **Fixed.** The turning route checks five ticks between arrival and
   departure at both the first and intermediate stops. Zeroing
   intermediate dwell failed the turning-route test. The synthetic test
   also pins zero dwell at the terminal.
   (`crates/engine/src/session.rs:609`,
   `crates/engine/tests/dispatch_orders.rs:336`,
   `crates/engine/tests/dispatch_orders.rs:464`.)

6. **Fixed.** The evidence now limits compatibility to histories with
   neither new engine action, records the build-only behavior change,
   and identifies station attachments as unhashed boot inputs. The CLI
   still serializes and reads only `set-horizon`. Version 3 is consistent
   with the decision carried forward in #167 and the unchanged
   persisted vocabulary. The client core can already emit a build draft,
   as slice 1 verifies. Applying it in the client and dispatch wiring
   are deferred.
   (`docs/evidence/dispatch-orders-v1.md:35`,
   `docs/evidence/session-digest-v1.md:89`,
   `docs/evidence/session-digest-v1.md:133`,
   `docs/evidence/track-orders-v1.md:88`,
   `crates/engine/src/session.rs:26`,
   `crates/rt3ctl/src/session_cmd.rs:663`.)
   [Owner decision on #164](https://github.com/diegoami/rt3engine/issues/164#issuecomment-7411860054).

## Verification

- Each checked build links at most one neighbor to each end. A saved end
  is consumed once, a committed end is removed from the live list when
  continued, and same-component joins are refused. The resulting parts
  form linear components. The walk finds the component in both
  directions and starts at a terminal, so part insertion order can
  change orientation and the representative built id, while retaining
  the geometry and all endpoint identities. The one-end and both-end
  saved extensions passed, including traversal through the saved part
  in reverse. I also joined two independently committed station-to-free
  paths in both commit orders. In each case the saved chain stayed
  separate, both bridge joins resolved under both ids, and dispatch
  from A to B used the same four world points.
  (`crates/engine/src/track.rs:450`,
  `crates/engine/src/track.rs:533`,
  `crates/engine/src/track.rs:614`,
  `crates/engine/tests/dispatch_orders.rs:406`,
  `crates/engine/tests/dispatch_orders.rs:477`.)
- Save boot retains the full origin-rule chain before selecting the
  boot itinerary. It resolves a station's forward track link against
  the sparse track records in the same vector order as the graph's
  pieces. The private fixture placed Bath (station slot 1) and
  Gloucester (slot 2) on the expected saved pieces and completed the
  dispatched trip. Synthetic dispatch only offers attachments found on
  a saved piece or at a recorded station join.
  (`crates/engine/src/session.rs:716`,
  `crates/engine/src/session.rs:498`,
  `crates/engine/src/session.rs:1175`,
  `crates/engine/tests/dispatch_orders.rs:639`.)
- An accepted build drops the active player train and route, and the
  player runs no trip until dispatch. A turning run from tick 11
  completed with the expected credit. The competitor's company, active
  train and counter matched an order-free control. Replaying a
  completed trip and then advancing another 100 ticks matched live
  state. Reset restored boot text, route and network, and retained the
  attachment inputs. The order-free golden checks and install-backed
  save-entry evidence passed.
  (`crates/engine/src/session.rs:774`,
  `crates/engine/src/session.rs:900`,
  `crates/engine/src/session.rs:1014`,
  `crates/engine/tests/dispatch_orders.rs:391`.)
- The canonical order includes application tick, train, stop count,
  ordered slots and dwell. Given the same boot inputs, the order list
  determines the player route. Replay steps to each order and calls
  `apply` again. The checked-in altered station is refused as order
  index 1. An altered but valid log is distinguishable by comparing
  the replay digest to the checkpoint.
  (`crates/engine/src/session.rs:258`,
  `crates/engine/src/session.rs:937`,
  `crates/engine/tests/dispatch_orders.rs:615`.)
- The fixture-free workspace suite passed 291 tests including doctests.
  The separate install-backed engine run passed 84, including all ten
  dispatch tests. Formatting, Clippy, the diff whitespace check,
  install-backed evidence verification and the evidence skip regression
  passed. The optional save inventory and controlled-save comparisons
  skipped with their separate inputs unset. GitHub's `check` passed on
  the reviewed head. The installation and save were read-only and no
  emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47358325540).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #168 (merge `40039a7`) on this clean round, at head `b79466f`
(165bfe2 plus this review), closing #167, the second slice of M9 claim C5.
The later C5 slices (`BuyTrain`, undo, footprints and station points from
the save with the one-graph agreement, `NoCompany`, client and CLI wiring)
stay with the claim. Session version 3 follows the owner's decision on #164.
CI `check` passed on the head. `make fmt`, `make clippy` and `make test`
with RT3_HOME and RT3_TRACK_SAVE set, on a private target directory, at
165bfe2: exit 0, 291 passed and 0 failed. Findings 1–4 of this round are
#169.

— Claude Opus 5.5 (claude-opus-5-5), implementer
