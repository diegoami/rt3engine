# PR #168 implementation review, round 1

Revision covered is `dea9d6b0b9b430ce94e470a3907f2ce26b28b264` on
`engine/167-assign-schedule`. Both `gh pr view 168 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `e691f4563591d53956c5cc1b76dfb0932fc6b964`, which is also
`origin/main`. The pull request and
`git diff --name-only e691f4563591d53956c5cc1b76dfb0932fc6b964..HEAD`
returned the same nine paths.

- `crates/engine/src/movement.rs`
- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/dispatch_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #168 lists #167 as its closing issue. I reviewed this
second slice of milestone 9 claim C5 against #167's scope and done-when,
the supported topology, dispatch and end-to-end sequences in section 4
of the client design, section 5, and the changed evidence.
[PR #168](https://github.com/diegoami/rt3engine/pull/168),
[issue #167](https://github.com/diegoami/rt3engine/issues/167).

## Findings

1. **Blocking. A station can disappear when its joined end becomes an
   interior point.** I committed the existing A₁ → V → B₀ path, then
   connected saved piece 3 to its B₀ end using
   `CommittedEnd { path: 0, end: 1 }`. Both orders applied. The chain
   ran from saved piece 0 through B₀ to A₁, with B₀ correctly appearing
   once as `Built { path: 1, vertex: 1 }`, the vertex walked first.
   Station lookup only tries B's discarded id,
   `Built { path: 0, vertex: 2 }`. `station_places()` omitted B and
   dispatch from saved station 5 to B returned `StopNotOnChain`. A
   station whose connection point a committed path joined remains
   eligible at that point under section 4. Resolve the discarded
   endpoint to the shared point and pin the case where the station's
   original vertex is walked second.
   (`crates/engine/src/track.rs:553`, `crates/engine/src/track.rs:693`,
   `crates/engine/src/session.rs:526`,
   `docs/evidence/dispatch-orders-v1.md:48`.)

2. **Blocking. A zero-length 2D leg can panic in dispatch.** A synthetic
   boot from three consecutive saved origins `[1000, 2000, 0]`,
   `[1000, 2000, 20]`, `[1030, 2000, 20]` succeeded through
   `Path::from_graph` and `Session::new`. I attached stations 5 and 6
   to pieces 0 and 1 and applied `[5, 6]`. The two point indices differ,
   so the repeated-stop check passes. The projection makes their leg
   zero length, and the schedule validation panics at the
   `expect`. Issue #167 requires `RepeatedStop { index: 1 }` for a
   zero-length leg. Checking traveled distance also preserves valid
   return trips with positive distance between consecutive stops.
   (`crates/engine/src/session.rs:318`, `crates/engine/src/session.rs:569`,
   `crates/engine/src/session.rs:584`, `crates/engine/src/session.rs:600`.)

3. **Blocking. The declared refusal precedence fails for mixed-invalid
   stops.** I used the two-chain setup from the refusal test and
   dispatched `[5, 0, 9]`. Station 5 is on the saved chain, 0 is on the
   built chain, and 9 is absent. The order returned
   `StopsOnDifferentChains { station: 0 }`. Issue #167 and the dispatch
   evidence put `StopNotOnChain` first, which should report station 9.
   The loop checks each stop's membership and chain together, so a
   chain mismatch can stop it before it looks up the remaining stations.
   The refusal left the state text and route unchanged.
   (`crates/engine/src/session.rs:555`,
   `crates/engine/tests/dispatch_orders.rs:337`,
   `docs/evidence/dispatch-orders-v1.md:53`.)

4. **Blocking. The new trip is absent from the state at the order tick.**
   I paused at tick 11, applied `[A, B]` with dwell 5, and read
   `player_train()` and the canonical text before stepping. The train
   was absent and the text showed `train player idle`. At tick 12 it
   first existed, with one movement tick already elapsed. The next-start
   counter was correctly set to 11, and stepping consumed the right
   number of dwell ticks. The order's contract also puts the train at A
   at tick 11, visible in the paused state and in a checkpoint replayed
   to that tick. Initialize the new trip during the order and assert that
   its first-stop state exists before any step.
   (`crates/engine/src/session.rs:901`, `crates/engine/src/session.rs:953`,
   `crates/engine/src/session.rs:1003`, `crates/engine/src/session.rs:1118`,
   `docs/evidence/dispatch-orders-v1.md:70`.)

5. **Non-blocking. The dispatch suite misses the loss of intermediate
   dwell.** In a scratch build I kept dwell at the first stop and set it
   to zero at all others. All eight dispatch tests passed, including
   the fixture. The three-stop test asserts distances and eventual trip
   completion, while the two-stop test pins only first and terminal
   dwell. A live probe on the reviewed head saw the stop at B depart five
   ticks after arrival. The same probe on the mutation saw departure
   at arrival. An assertion on that interval would protect the
   intermediate dwell rule.
   (`crates/engine/src/session.rs:595`,
   `crates/engine/tests/dispatch_orders.rs:308`,
   `crates/engine/tests/dispatch_orders.rs:410`.)

6. **Non-blocking. The evidence overstates compatibility for build-only
   histories.** The dispatch page says every session that never
   dispatches runs as before. The digest history describes the change
   as just a new order line on the same compatibility terms. In a
   side-by-side probe the base and head digests matched before building.
   Immediately after the same accepted build, the base kept its running
   train and head was idle, with a different digest. This is the intended
   build-clearing behavior. Keeping version 3 fits #167's decision and
   the persisted CLI vocabulary, which is horizon-only. The compatibility
   claim should cover sessions without either new engine action. The
   digest page's coverage list should also distinguish the implemented
   engine dispatch order from the deferred client wiring and list the
   station attachments as unhashed boot inputs.
   (`docs/evidence/dispatch-orders-v1.md:32`,
   `docs/evidence/session-digest-v1.md:91`,
   `docs/evidence/session-digest-v1.md:130`,
   `crates/engine/src/session.rs:886`,
   `crates/rt3ctl/src/session_cmd.rs:663`.)

## Verification

- The chain walk follows joins in both directions. The checked-in
  one-end and both-end cases passed, including preservation of saved
  piece ids and reverse traversal where the saved part is walked second.
  A scratch probe built two independent station-to-free paths, joined the
  free ends, and checked the full polyline and join ids for both commit
  orders. Dispatch from A to B followed the same world points in either
  case. Finding 1 concerns station resolution at a shared point where
  the walk must discard the station's original endpoint id.
  (`crates/engine/src/track.rs:613`, `crates/engine/src/track.rs:633`,
  `crates/engine/src/track.rs:678`,
  `crates/engine/tests/dispatch_orders.rs:428`.)
- Save boot takes the complete graph path before trimming the boot
  itinerary. Attachment decoding maps the forward track link to the
  sparse record's slot and uses its graph index. With the installation
  and populated save I independently checked Bath (station slot 1,
  track slot 3, graph index 2) and Gloucester (station slot 2, track
  slot 8, graph index 7) at the corresponding saved chain points. The
  dispatched fixture trip completed. The checked-in fixture test pins
  names and a completed trip but could pass with wrong piece indices
  that still yield a valid route.
  (`crates/engine/src/session.rs:702`, `crates/engine/src/session.rs:1158`,
  `crates/engine/tests/dispatch_orders.rs:531`.)
- The five individual dispatch refusals passed. Dispatch validation
  reads the session before `apply` can set the route, replace the trip,
  or append to the log, and the dispatch arm never writes the network.
  The checked-in refusal helper compares text and route. An exact
  comparison of the network and both trains would also catch changes
  outside those representations.
  (`crates/engine/src/session.rs:543`, `crates/engine/src/session.rs:896`,
  `crates/engine/tests/dispatch_orders.rs:255`.)
- A scratch live run at nonzero ticks confirmed that a build interrupts
  the current player trip, a turning route uses 2D distance, and the
  first and intermediate departures occur after their five-tick
  dwells. The credited fare and costs matched the traveled distance,
  elapsed ticks and company rules. The competitor's company, active
  train and counter matched an order-free control. Replay reproduced
  the route, network and text, including after another 200 ticks.
  Reset restored the boot route, text and network while keeping the
  attachments.
  (`crates/engine/src/session.rs:758`, `crates/engine/src/session.rs:916`,
  `crates/engine/src/session.rs:997`, `crates/engine/src/session.rs:1026`.)
- With the same boot inputs, the canonical order carries the train id,
  stop count, ordered slots, dwell and application tick. Changing a
  stop, swapping the order, or changing the dwell changed the digest in
  a scratch probe before either train could move and with all non-order
  lines identical. Replay steps to each order and calls `apply` again.
  The checked-in alteration to an off-chain stop was refused at the
  altered order's index. An altered but valid log is distinguishable by
  comparing the replay digest to the checkpoint. The existing
  order-free golden checks and the installed save-entry artifact matched.
  (`crates/engine/src/session.rs:256`, `crates/engine/src/session.rs:920`,
  `crates/engine/src/session.rs:1134`,
  `crates/engine/tests/dispatch_orders.rs:465`.)
- The fixture-free workspace run passed 289 tests including doctests.
  The install-backed workspace run passed 240 tests before three
  observer HTTP tests failed at server startup. Running the observer
  directly reproduced `cannot bind 127.0.0.1:0: Operation not permitted`
  in the sandbox. The engine dispatch and save-entry tests had passed
  with the fixture before that failure. Formatting, Clippy, the diff
  whitespace check, install-backed evidence verification and the
  evidence skip regression passed. The optional save inventory and
  controlled-save comparisons skipped with their separate inputs
  unset. GitHub's `check` passed on the reviewed head. The installation
  and save were read-only, and the private Cargo target and scratch
  files were removed. No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47354447749/job/145115131734).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Four blocking findings remain.
