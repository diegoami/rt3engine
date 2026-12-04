# PR #176 implementation review, round 1

Revision covered is `14bfec56b274057fe89558dc9baec4dcf1baa709` on
`engine/order-test-follow-ups`. Both `gh pr view 176 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `5695a1dc499b3a55050e6a47a6ef28b190b7d738`. The pull request and
`git diff --name-only 5695a1dc499b3a55050e6a47a6ef28b190b7d738..HEAD`
returned the same 11 paths.

- `crates/client-core/tests/session_orders.rs`
- `crates/engine/src/session.rs`
- `crates/engine/tests/buy_orders.rs`
- `crates/engine/tests/dispatch_orders.rs`
- `crates/engine/tests/undo_orders.rs`
- `docs/evidence/buy-orders-v1.md`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I checked the four closing references and read the issues
and their originating reviews for PRs #165, #168, #171 and #174.
[PR #176](https://github.com/diegoami/rt3engine/pull/176),
[#166](https://github.com/diegoami/rt3engine/issues/166),
[#169](https://github.com/diegoami/rt3engine/issues/169),
[#172](https://github.com/diegoami/rt3engine/issues/172),
[#175](https://github.com/diegoami/rt3engine/issues/175).

## Findings

1. **Blocking. The trip-credit test drops the cash assertion #169 asks
   it to strengthen.** The new test checks revenue and costs, and it
   catches the requested extra-cost mutation. It passes if dispatched
   player trips leave cash unchanged while updating the other totals.
   I reproduced that with a mutation that restored the old cash after
   credit. The merge-base test failed under the same mutation. A scratch
   assertion that cash after the trip equals cash before plus the
   one-car fare minus the expected cost passed on the reviewed source
   and failed with cash frozen. Keep the new component checks and
   assert the exact cash change as well.
   (`crates/engine/tests/dispatch_orders.rs:341`,
   `crates/engine/tests/dispatch_orders.rs:355`,
   `crates/engine/src/session.rs:1262`.)

2. **Non-blocking. The track introductions and bend example need more
   precise subjects.** The client introduction now correctly qualifies
   unchanged behavior to worlds without saved legs, but says a click
   near a leg snaps to its interior contact. In a scratch probe a
   click directly on the leg joined a station point 10 units away,
   matching the detailed rule that legal targets win. The track page
   also says the client tests are unchanged, which is true of the
   original track-tool unit tests and omits the integration regression
   this PR strengthens. Finally, the bend example says the listed path
   is judged on geometry alone. The bend is judged on geometry alone.
   The path passed with the station join and failed with
   `JoinMismatch { end: 0 }` when I omitted that join without moving
   any vertex. The detailed snapping rule and the opening two lines
   of the bend paragraph already describe these limits.
   (`docs/evidence/client-core-v1.md:13`,
   `docs/evidence/client-core-v1.md:64`,
   `docs/evidence/track-orders-v1.md:18`,
   `docs/evidence/track-orders-v1.md:89`,
   `crates/client-core/src/track.rs:215`,
   `crates/client-core/tests/session_orders.rs:376`.)

3. **Non-blocking. The inline undo comment still repeats the premise
   #172 corrects.** The method documentation now covers a route kept
   from a larger network. The comment at the missing-stop guard still
   says the route was dispatched on this network. The invariant is
   that a kept route's stops still resolve on the surviving track.
   The existing kept-route test dispatches before removing the bridge,
   then verifies that the route and trip survive under their new IDs.
   (`crates/engine/src/session.rs:648`,
   `crates/engine/src/session.rs:664`,
   `crates/engine/tests/undo_orders.rs:440`.)

4. **Non-blocking. The dispatch compatibility paragraph overstates how
   long a build changes movement.** The new paragraph correctly
   includes purchase and says both actions clear the route. Its claim
   that a session which builds but never dispatches runs differently
   from then on also covers a same-tick build and undo, which restores
   the boot route and trip. The existing undo test confirms restoration
   apart from the order history. The purchase exception itself is
   described correctly in the dispatch, digest and undo summaries.
   (`docs/evidence/dispatch-orders-v1.md:37`,
   `crates/engine/tests/undo_orders.rs:337`,
   `docs/evidence/session-digest-v1.md:47`,
   `docs/evidence/undo-orders-v1.md:46`,
   `docs/evidence/undo-orders-v1.md:59`.)

## Verification

- **#166, track.** The extra click at `[1090, 2001]` refuses on piece 1
  at Close zoom. The session accepts the same coordinates as a free
  end. Restricting saved-leg projections to `CONTACT_TOLERANCE` made
  the test fail at the new client refusal assertion. The documented
  three-point bend applied with the documented geometry and a join
  at B. The limit on intermediate vertices is as requested, subject
  to finding 2's wording.
  (`crates/client-core/tests/session_orders.rs:376`,
  `crates/engine/src/track.rs:359`,
  `crates/engine/src/track.rs:397`.)

- **#169, dispatch.** At the order tick `[5, 6, 1]` and `[5, 1, 6]`
  have equal non-order lines and different digests. Sorting only the
  canonical stops made the digests equal. Using the decoded track
  slot as the graph index failed at Bath, which moved from 2 to 3.
  The install-backed head test pinned both station attachments and
  both projected route endpoints and completed the trip. A separate
  probe confirmed the fixture's decoded slots 3 and 8. On the
  synthetic run the extra-cost mutation produced 97.62394355783654
  instead of 96.62394355783654 for 98 movement ticks, with the
  one-car revenue check passing. The station-join description agrees
  with the continuation test. A scratch route with equal 2D endpoints
  60 units apart along the chain applied and finished, confirming the
  revised `RepeatedStop` row.
  (`crates/engine/tests/dispatch_orders.rs:341`,
  `crates/engine/tests/dispatch_orders.rs:539`,
  `crates/engine/tests/dispatch_orders.rs:638`,
  `crates/engine/tests/dispatch_orders.rs:713`,
  `docs/evidence/dispatch-orders-v1.md:15`,
  `docs/evidence/dispatch-orders-v1.md:73`.)

- **#172, undo.** The test uses B → A → B in its two-station fixture,
  exercising the issue's B → C → B bridge topology. The head refused
  with `TrainOnTrack { train: 0 }` in both older-path commit orders.
  Restricting the lookup to the last path's represented vertices
  plus aliases at saved pieces allowed undo in both orders. I ran
  the reversed order separately so the first failure could not mask
  it. The undo evidence correctly permits single-point contact at
  either end. The only production Rust hunk replaces `///` lines
  immediately above `route_uses_last_path`.
  (`crates/engine/tests/undo_orders.rs:497`,
  `crates/engine/src/session.rs:644`,
  `crates/engine/src/session.rs:672`,
  `docs/evidence/undo-orders-v1.md:28`.)

- **#175, purchase.** Clearing just the latest snapshot revived the
  old route on the second undo. Relabeling as train 0 left obsolete
  piece 1000004 where train 1's kept route should use 1000002.
  Leaving the ID on reset failed with 1 instead of 0. Writing raw car
  names made the two specified digests collide. Charging one unit
  failed the full company comparison immediately. The clean tests
  also verify the active trip's piece and consist, boot state after
  reset and redispatch of train 0, and a second company comparison
  after 200 route-free ticks. The purchase evidence describes those
  checks and the purchase exceptions agree with the snapshot fill
  and route clearing in `BuyTrain`.
  (`crates/engine/tests/buy_orders.rs:426`,
  `crates/engine/tests/buy_orders.rs:451`,
  `crates/engine/tests/buy_orders.rs:478`,
  `crates/engine/tests/buy_orders.rs:492`,
  `crates/engine/tests/buy_orders.rs:511`,
  `crates/engine/src/session.rs:1119`,
  `docs/evidence/buy-orders-v1.md:96`.)

- **Determinism.** The additions use fixed inputs, dispatch orders,
  synthetic time and company rules. The only changed test that reads
  files is the existing Bath–Gloucester test, which still uses
  `RT3_HOME` and `RT3_TRACK_SAVE` and skips without them. The mutation
  failures came from rebuilt scratch sources with a private Cargo
  target. The install and save were read-only and no emulator or
  oracle was started.

- **Gates.** Formatting, Clippy, diff whitespace, all 309 workspace
  tests without installation inputs, install-backed evidence
  verification and the evidence skip regression passed. With the
  installation and track save, all four changed test suites passed
  (5 client/session, 10 dispatch, 9 undo and 9 buy). The full
  install-enabled run passed the engine, asset and save-boot tests
  before three unchanged observer tests failed to receive a loopback
  address. All 14 install-backed CLI session tests passed separately.
  A direct socket creation failed with
  `Operation not permitted` in the sandbox. The additional save
  inventory and controlled-save comparisons skipped with their
  inputs unset. GitHub CI status could not be retrieved because
  `gh` could not connect to the API for the status requests.
  I discarded an initial gate attempt that reused the scratch
  target and reran the head gates in a separate clean target.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
