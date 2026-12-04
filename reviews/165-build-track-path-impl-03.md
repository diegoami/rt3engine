# PR #165 implementation review, round 3

Revision covered is `aeaafcfd860d6b5161fae2908a9d0e80838b4898` on
`engine/164-build-track-path`. Both `gh pr view 165 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `773f5ec1e88ea7083e5a015116e698e881959c1d`, which is also
`origin/main`. The pull request and
`git diff --name-only 773f5ec1e88ea7083e5a015116e698e881959c1d..HEAD`
returned the same 17 paths.

- `Cargo.lock`
- `crates/client-core/Cargo.toml`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/track.rs`
- `crates/client-core/src/view.rs`
- `crates/client-core/tests/session_orders.rs`
- `crates/engine/src/lib.rs`
- `crates/engine/src/session.rs`
- `crates/engine/src/track.rs`
- `crates/engine/tests/track_orders.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `docs/evidence/README.md`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `reviews/165-build-track-path-impl-01.md`
- `reviews/165-build-track-path-impl-02.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #165 lists #164 as its closing issue. I reviewed this
first slice of milestone 9 claim C5 against #164's scope and done-when,
sections 2, 4, 5 and 9 of the client design, and the changed evidence.
[PR #165](https://github.com/diegoami/rt3engine/pull/165),
[issue #164](https://github.com/diegoami/rt3engine/issues/164).

## Findings

1. **Blocking. The client can build onto a saved leg that the session
   refuses at Close zoom.** In a scratch copy of the client integration
   test I changed the four saved anchors' spacing from 30 to 60 world
   units. The graph still forms one chain under its 100-unit run break.
   At Close zoom the snap radius is 23 world units, and the midpoint
   `[1090, 2000]` is 30 units from each adjacent anchor. I clicked station
   B's west point `[1552, 1000]` and double-clicked the midpoint.
   `ClientCore` committed and appended a path joining station B with a
   free far end. Applying that exact emitted order to the same session
   returned `JunctionUnsupported { contact: Piece { piece: 1, chain: 0 } }`.
   The session text and network were unchanged. The client searches saved
   anchors, while `check_order` also projects free ends onto the saved
   legs. The existing test covers a 30-unit leg whose midpoint is already
   within snap range of both anchors. The supported-zoom guarantee in the
   evidence therefore still fails, and a host forwarding the core's
   orders would already have committed a path that the session rejected.
   Resolve the shared free-end rule and cover a saved leg longer than
   twice the Close snap radius through the client's commit and the
   session's `apply`.
   (`crates/client-core/src/track.rs:162`,
   `crates/client-core/src/track.rs:189`,
   `crates/client-core/src/track.rs:215`,
   `crates/client-core/tests/session_orders.rs:83`,
   `crates/client-core/tests/session_orders.rs:242`,
   `crates/engine/src/track.rs:374`,
   `crates/engine/src/track.rs:621`,
   `crates/engine/src/session.rs:649`,
   `docs/evidence/track-orders-v1.md:74`. The existing graph's run-break
   constant is at `crates/rt3-kit/src/rail.rs:505`.)

## Round 2 findings

1. **Fixed for the reported midpoint.** The session resolves the
   `[1045, 2000]` endpoint on the saved leg to piece 1 and refuses it
   through apply and replay. The 10-unit offset in the engine test is
   accepted as free. The Close-zoom test gives the same refusal for that
   click. Finding 1 covers a wider leg.
   (`crates/engine/tests/track_orders.rs:592`,
   `crates/client-core/tests/session_orders.rs:242`.)
2. **Fixed.** For equal target coordinates the session uses the first legal
   candidate, which matches the client's first equal-distance candidate.
   A later candidate at that coordinate can no longer bypass the loop
   refusal. An exact join at the start to the last commit's live far end
   remains valid when that end was installed directly as the next start.
   The engine and client tests cover the alternate station, the loop, and
   the continuation after a commit.
   (`crates/engine/src/track.rs:399`,
   `crates/client-core/src/track.rs:195`,
   `crates/client-core/src/track.rs:218`,
   `crates/engine/tests/track_orders.rs:625`,
   `crates/client-core/tests/session_orders.rs:273`.)
3. **Partly resolved.** The revised evidence describes world-space replay
   and records both the pixel-radius difference for near-track free ends
   and the public `TrackTool` example below supported zoom scales. Its
   remaining assertion about every order emitted at supported zooms is
   covered by finding 1.
   (`docs/evidence/track-orders-v1.md:67`.)
   [Round 2 fix summary](https://github.com/diegoami/rt3engine/pull/165#issuecomment-7412789264).

## Verification

- Compared the extraction with `origin/main`. The thresholds, geometric
  functions, whole-draft refusal order, topology updates and candidate
  enumeration preserve the old behavior. The client retains the same
  distance formula, pixel radius, candidate ranking and gestures. Its
  27 existing track-tool tests are unchanged and passed. The normal
  dependency tree has only `engine` and `rt3-kit`.
  (`crates/client-core/src/track.rs:75`,
  `crates/client-core/src/track.rs:215`, `crates/engine/src/track.rs:281`,
  `crates/engine/src/track.rs:437`, `crates/engine/src/track.rs:498`,
  `crates/engine/src/track.rs:670`.)
- With the same stable world and build history, a snapped join has the
  exact coordinates and candidate identity the session checks. The
  last-live-end exception accounts for the automatic next start. A
  click-classified free end at supported zoom clears the shared
  candidates by more than the minimum 23-unit snap radius, which exceeds
  the session's 10⁻⁶-unit contact tolerance. The additional saved-leg
  projections are the exception in finding 1. In the other direction,
  replay can accept a world-space free end beside track where a click
  would snap within the pixel radius, as the evidence describes. An
  exact join identifying a recognized interior contact reaches
  `validate`, so geometry and `Unconnected` retain their precedence.
  (`crates/engine/src/track.rs:355`, `crates/engine/src/track.rs:419`,
  `crates/engine/src/track.rs:437`,
  `crates/engine/tests/track_orders.rs:297`,
  `crates/engine/tests/track_orders.rs:518`.)
- The terrain adapter matches the decoded city sampler's column X, row Z,
  92-unit spacing, full-cell bounds, diagonal and tie. The water rule
  tests zero and NaN on all three corners of the selected triangle.
  Saved track uses its own anchor fields `+12/+16` as `(x, z)`.
  The supplied save's regression passed and checked all 61 graph pieces
  and both true ends while the train uses the 57-piece itinerary.
  (`crates/engine/src/track.rs:581`, `crates/rt3-kit/src/cities.rs:485`,
  `crates/engine/src/session.rs:265`, `crates/engine/src/session.rs:473`,
  `crates/engine/tests/track_orders.rs:540`,
  `crates/client-core/tests/session_orders.rs:83`.)
- Refusal returns before changing the network or appending an order.
  Tests compare the full state text and network after refusals. The
  footprint test swaps the two paths' outcomes between 0° and 30°.
  Reset clears the built network and the order list together. Replay
  advances to each recorded tick and calls `apply`. The intact log
  restores the network and digest, a dropped build yields a different
  digest, and a build altered to cross the house is refused. For an
  altered order that remains valid, comparing the resulting digest with
  the checkpoint digest detects the change.
  (`crates/engine/src/session.rs:524`, `crates/engine/src/session.rs:635`,
  `crates/engine/src/session.rs:667`,
  `crates/engine/tests/track_orders.rs:232`,
  `crates/engine/tests/track_orders.rs:416`,
  `crates/engine/tests/track_orders.rs:483`.)
- The order line encodes the application tick, point count, ordered
  round-trip coordinates and both tagged joins. The accepted order
  history determines the built network given the same boot inputs.
  `SetHorizon` keeps its existing text and the CLI's persisted order
  vocabulary stays horizon-only. Version 3 follows the recorded owner
  decision, and the installed save-entry golden matched byte for byte.
  CLI and client wiring, dispatch, undo and save-derived track sites
  remain separate C5 slices.
  (`crates/engine/src/session.rs:24`, `crates/engine/src/session.rs:240`,
  `crates/engine/src/session.rs:875`,
  `crates/rt3ctl/src/session_cmd.rs:663`,
  `docs/evidence/session-digest-v1.md:88`,
  `docs/evidence/session-digest-v1.md:124`.)
  [Owner decision on PR #165](https://github.com/diegoami/rt3engine/pull/165#issuecomment-7411861064).
- In scratch builds, omitting saved legs failed the midpoint test.
  Accepting any coincident target and removing the continuation exception
  each failed the coincidence test at its corresponding assertion.
  Rounding coordinates to three decimals failed the adjacent-float
  digest assertion. The wider-leg probe reproduced finding 1.
- The workspace test run without the installation passed 280 tests,
  including doctests. All 106 engine and client-core unit and integration
  tests passed with the installation and track save. I stopped that
  workspace run during the separate installed-map corpus tests, before
  the full evidence check. The save-entry golden comparison, the
  evidence skip regression in scratch, `make fmt`, `make clippy` and
  the diff whitespace check passed. The hosted check was pending when
  queried and GitHub was unreachable on the follow-up. I used the
  installation and save read-only and removed the scratch files and
  private Cargo target. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
