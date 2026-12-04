# PR #176 implementation review, round 2

Revision covered is `2642ed201ad1f01844dc5bb0cab5de3b93cbb35c` on
`engine/order-test-follow-ups`. Both `gh pr view 176 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `5695a1dc499b3a55050e6a47a6ef28b190b7d738`. The pull request and
`git diff --name-only 5695a1dc499b3a55050e6a47a6ef28b190b7d738..HEAD`
returned the same 12 paths.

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
- `reviews/176-order-follow-ups-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the four closing references, read the issues
and their originating reviews, and checked the round 1 findings and the
builder's “Fixes for round 1” comment against the current revision.
[PR #176](https://github.com/diegoami/rt3engine/pull/176),
[#166](https://github.com/diegoami/rt3engine/issues/166),
[#169](https://github.com/diegoami/rt3engine/issues/169),
[#172](https://github.com/diegoami/rt3engine/issues/172),
[#175](https://github.com/diegoami/rt3engine/issues/175).

## Findings

1. **Non-blocking. The client introduction still gives saved legs more
   snap priority than they have.** Round 2 correctly says a legal target
   wins over a saved leg. With no legal target in range, the introduction
   says a click near a leg snaps to its nearer piece. The tool chooses
   the nearest interior candidate, which can be a committed path. In a
   scratch probe at Close zoom, I committed a path from B to
   `[628, 3002]`, cancelled the next draft and clicked `[1090, 2001]`.
   The refusal was `JunctionUnsupported` with `Contact::Path`. The click
   was one unit from the saved-leg midpoint and outside the legal
   targets' radii. The detailed snapping rule already describes this
   correctly. The introduction should say a saved leg can win the
   interior snap, and the track introduction's claim about a click
   near a leg should likewise be conditional. The behavior and the
   requested radius regression are correct.
   (`docs/evidence/client-core-v1.md:16`,
   `docs/evidence/client-core-v1.md:66`,
   `docs/evidence/track-orders-v1.md:21`,
   `crates/client-core/src/track.rs:215`,
   `crates/engine/src/track.rs:349`.)

## Round 1 findings

1. **Fixed.** The dispatch test now checks the exact cash delta as well
   as revenue and costs. Freezing cash on a credited dispatch failed at
   the new cash assertion with a delta of zero against an expected
   153.37605644216347. The head passed.
   (`crates/engine/tests/dispatch_orders.rs:359`,
   `crates/engine/src/session.rs:1256`.)
2. **Fixed for legal-target priority, unchanged unit tests and the
   bend example.** A scratch click on the 60-unit leg joined a legal
   station point 10 units away. The track introduction now identifies
   the track-tool unit tests. The documented three-point path applied
   with the station 1 join and returned `JoinMismatch { end: 0 }` with
   the same points and no join. With just station 1 in the world,
   the client refused a click at the midpoint while drafting.
   Finding 1 records the remaining wording about competing interior
   candidates.
   (`docs/evidence/client-core-v1.md:13`,
   `docs/evidence/track-orders-v1.md:18`,
   `docs/evidence/track-orders-v1.md:90`.)
3. **Fixed.** Both comments now account for a route kept after an undo.
   The B → A test dispatches before removing the bridge and preserves
   the route and trip on the reduced chain. Every non-comment line of
   `session.rs` matches the merge base.
   (`crates/engine/src/session.rs:644`,
   `crates/engine/src/session.rs:664`,
   `crates/engine/tests/undo_orders.rs:440`.)
4. **Fixed.** The dispatch paragraph now accounts for undo restoring a
   build-cleared route and trip. The same-tick build and undo test verifies
   restoration apart from the log. Buying from boot clears the route and
   active trip, and buying after a build empties its undo snapshot.
   (`docs/evidence/dispatch-orders-v1.md:37`,
   `crates/engine/tests/undo_orders.rs:337`,
   `crates/engine/tests/buy_orders.rs:380`,
   `crates/engine/src/session.rs:1121`.)

## Verification

- **#166, track.** The off-leg click at `[1090, 2001]` refused on piece
  1 at Close zoom. The session accepted the same coordinate as a free
  end. Limiting only saved-leg projections to `CONTACT_TOLERANCE` made
  the test fail because the click added a bend instead of refusing.
  The world-space explanation describes the different endpoint checks
  and the geometry-only rule for bends.
  (`crates/client-core/tests/session_orders.rs:376`,
  `crates/engine/src/track.rs:393`,
  `docs/evidence/track-orders-v1.md:78`.)
- **#169, dispatch.** Sorting only the canonical stops made the two
  pre-step digests collide after the non-order text comparison passed.
  Treating the decoded track slot as a graph piece failed the fixture
  test at Bath, which moved from 2 to 3. I verified the raw track slots
  3 and 8 separately. The unmutated fixture pinned both graph indices,
  both projected endpoints and trip completion. Adding one cost unit to
  dispatched player trips reduced the net to 152.37605644216347 and
  failed the exact cash assertion. The head checks revenue and costs
  against the one-car fare, 2D route length and movement ticks including
  dwell. The station-join description agrees with the continued-end
  test. A scratch dispatch with equal 2D endpoint coordinates and 60
  units between them along the chain applied and finished, as the
  revised `RepeatedStop` row describes.
  (`crates/engine/tests/dispatch_orders.rs:341`,
  `crates/engine/tests/dispatch_orders.rs:556`,
  `crates/engine/tests/dispatch_orders.rs:646`,
  `crates/engine/tests/dispatch_orders.rs:723`,
  `docs/evidence/dispatch-orders-v1.md:15`,
  `docs/evidence/dispatch-orders-v1.md:75`.)
- **#172, undo.** B → A → B exercises the requested reversing route
  across a two-vertex bridge between two built chains. The head refused
  with `TrainOnTrack { train: 0 }` in both older-path commit orders.
  Restricting lookup to the last path's represented vertices plus
  aliases at saved pieces wrongly allowed undo in both orders. I ran
  the reversed order separately so the first failure could not mask it.
  The undo evidence correctly permits touching at either end without
  sharing a segment. The retained B → A route touches the bridge's
  final vertex.
  (`crates/engine/tests/undo_orders.rs:440`,
  `crates/engine/tests/undo_orders.rs:497`,
  `crates/engine/src/session.rs:672`,
  `docs/evidence/undo-orders-v1.md:28`.)
- **#175, purchase.** Clearing just the latest snapshot revived the
  retired route on the second undo. Relabeling with train 0 left obsolete
  piece 1000004 where train 1's kept route needed 1000002. Keeping the ID
  on reset failed with 1 instead of 0. Writing raw car names made
  `["A B", "C"]` and `["A", "B C"]` collide. Charging one unit failed
  the full company comparison. The head also checks the active trip's
  piece and consist, boot state and redispatch after reset, and the full
  company after 200 route-free ticks. The purchase exceptions in the
  dispatch, digest and undo summaries agree with the route and snapshot
  clearing in `BuyTrain`. The purchase evidence accurately describes
  the added checks.
  (`crates/engine/tests/buy_orders.rs:426`,
  `crates/engine/tests/buy_orders.rs:450`,
  `crates/engine/tests/buy_orders.rs:478`,
  `crates/engine/tests/buy_orders.rs:492`,
  `crates/engine/tests/buy_orders.rs:511`,
  `crates/engine/src/session.rs:1121`,
  `docs/evidence/buy-orders-v1.md:96`,
  `docs/evidence/session-digest-v1.md:47`,
  `docs/evidence/undo-orders-v1.md:46`.)
- **Determinism.** The added cases use fixed synthetic inputs, click
  timestamps and session ticks. The only modified test that reads files
  is the existing Bath–Gloucester case, which still skips when either
  install input is unset. I ran the head and the independently rebuilt
  mutations with separate private Cargo targets. The installation and save
  were read-only. No emulator or oracle was started.
- **Gates.** Formatting, Clippy, diff whitespace, the evidence skip
  regression and all 309 fixture-free workspace tests passed. The
  install-backed evidence check passed, with optional comparisons for
  additional saves skipped. The evidence checker created and removed
  its temporary comparisons beside the artifacts. All four changed
  suites passed with the install and track save enabled (5 client/session,
  10 dispatch, 9 undo and 9 buy). The full install-enabled workspace run
  finished with 306 passing and three failures in the unchanged observer
  suite. The three tests waited for a loopback address, and a direct
  socket check returned `Operation not permitted` in the sandbox.
  All 14 install-backed CLI session tests passed. GitHub's `check`
  passed on the verified SHA.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47401322451/job/145280194255).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #176 (merge `11df2df`) on this clean round, at head `919d373`
(2642ed2 plus this review), closing #166, #169, #172 and #175: the
non-blocking follow-ups of the four M9 C5 slices (PRs #165, #168, #171,
#174). CI `check` passed on the head. `make fmt`, `make clippy` and
`make test` with RT3_HOME and RT3_TRACK_SAVE set, on a private target
directory, at 2642ed2: exit 0, 309 passed and 0 failed. Finding 1 of this
round is #177.

— Claude Opus 5.5 (claude-opus-5-5), implementer
