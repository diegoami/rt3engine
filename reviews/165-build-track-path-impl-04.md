# PR #165 implementation review, round 4

Revision covered is `2c47f35bd590df21e9413e7fb9532cdb0fa1d68e` on
`engine/164-build-track-path`. Both `gh pr view 165 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `773f5ec1e88ea7083e5a015116e698e881959c1d`, which is also
`origin/main`. The pull request and
`git diff --name-only 773f5ec1e88ea7083e5a015116e698e881959c1d..HEAD`
returned the same 18 paths.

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
- `reviews/165-build-track-path-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #165 lists #164 as its closing issue. I reviewed this
first slice of milestone 9 claim C5 against #164's scope and done-when,
sections 2, 4, 5 and 9 of the client design, and the changed evidence.
[PR #165](https://github.com/diegoami/rt3engine/pull/165),
[issue #164](https://github.com/diegoami/rt3engine/issues/164).

## Findings

1. **Non-blocking. The evidence still describes client behavior as
   unchanged.** The 27 original track-tool tests use a world with no saved
   legs. For a world that supplies them, the new projection can turn a
   click that was free on `origin/main` into an interior contact. An
   initial click can now refuse a start, and a click while drafting can
   attempt and refuse a commit instead of adding a bend. It can also
   change the point and piece named by a refusal. The detailed snapping
   paragraph records the added candidates, but the introductory claims
   should qualify unchanged behavior to worlds without declared legs.
   The owner authorized the behavioral change in round 3.
   (`docs/evidence/client-core-v1.md:13`,
   `docs/evidence/client-core-v1.md:58`,
   `docs/evidence/track-orders-v1.md:15`,
   `crates/engine/src/track.rs:334`, `crates/client-core/src/track.rs:107`,
   `crates/client-core/src/track.rs:142`.)
   [Round 3 owner decision](https://github.com/diegoami/rt3engine/pull/165#issuecomment-7413263314).

2. **Non-blocking. The evidence omits the gesture restriction on
   intermediate vertices.** In a scratch probe with the 60-unit chain,
   clicking from station B's west point `[1552, 1000]` to `[1090, 2000]`
   at Close zoom refused `JunctionUnsupported` on piece 1 and added no
   vertex. `Session::apply` accepted the order with points
   `[[1552, 1000], [1090, 2000], [900, 2500]]`, joined at B and free at
   the far end. The midpoint is a bend in that order. The shared validator
   checks its geometry, while join and junction checks apply to the two
   ends. The session records a path attached only to B. Section 4 defines
   the junction refusal on ends, so replay need not enforce the gestures
   that could produce each intermediate vertex. The world-space guarantee
   should state this limit alongside its pixel-radius example.
   (`crates/client-core/src/track.rs:107`,
   `crates/client-core/src/track.rs:132`, `crates/engine/src/track.rs:371`,
   `crates/engine/src/track.rs:437`, `crates/engine/src/track.rs:525`,
   `docs/evidence/track-orders-v1.md:74`.)

3. **Non-blocking. The saved-leg regression leaves the in-radius offset
   unpinned.** Restricting saved-leg candidates to projections within
   `CONTACT_TOLERANCE` passed all five client/session integration tests and
   all eleven track-order tests. The wide-gap regression clicks on the
   line and 30 units away, beyond Close's 23-unit radius. On the reviewed
   head, a click one unit beside the midpoint at `[1090, 2001]` snapped
   to piece 1's contact and refused, while the session accepted that same
   coordinate as a free endpoint. The mutated client added a bend for
   that click. An assertion for this offset would catch an accidental
   reduction of the client's snap range to the session contact tolerance.
   (`crates/client-core/tests/session_orders.rs:337`,
   `crates/client-core/tests/session_orders.rs:376`,
   `crates/client-core/src/track.rs:215`, `crates/engine/src/track.rs:334`,
   `crates/engine/src/track.rs:383`.)

## Round 3 finding

1. **Fixed.** `Network::snap_candidates` projects onto the declared saved
   legs for both entry points. At Close zoom the 60-unit leg's midpoint
   is 30 units from either anchor. The client now refuses the click and
   the session refuses the same endpoint declared free, both naming
   piece 1. The 30-unit clearance case emits a free end and applies.
   Removing the shared leg candidates in a scratch build failed the
   regression at the client's refusal assertion. Legal candidates retain
   priority and their original order. Saved anchors and committed
   contacts precede the added leg candidates in the interior list, so
   they retain equal-distance priority. The leg uses the nearer piece,
   with the first piece winning a tie.
   (`crates/engine/src/track.rs:281`, `crates/engine/src/track.rs:334`,
   `crates/engine/src/track.rs:621`, `crates/client-core/src/track.rs:215`,
   `crates/client-core/tests/session_orders.rs:340`.)
   [Round 3 fix summary](https://github.com/diegoami/rt3engine/pull/165#issuecomment-7413583059).

## Verification

- Compared the extraction with `origin/main`. The thresholds, geometric
  functions, prefix and whole-draft validation, refusal order and topology
  updates match. The client keeps the distance formula, pixel radius,
  candidate ranking and gestures. Existing candidates retain their order
  and worlds that use the default empty saved-leg list keep the old snap.
  The new order-specific refusal is `JoinMismatch`. All 27 original
  track-tool tests are unchanged and passed. `cargo tree -p client-core`
  shows only `engine` and `rt3-kit` as dependencies.
  (`crates/client-core/src/track.rs:75`, `crates/client-core/src/track.rs:189`,
  `crates/engine/src/track.rs:99`, `crates/engine/src/track.rs:437`,
  `crates/engine/src/track.rs:498`, `crates/engine/src/track.rs:663`.)
- With the same stable world and build history, each join selected by a
  click is recorded at its target's exact position. Targets with the same
  position tie for every click, so the first exact legal target is also
  the one the client can select there. The automatic next start is the
  latest commit's live far end when free or attached to a station. The
  session explicitly accepts it even if another legal target comes first
  there. The automatic starts on consumed ends are interior and cannot
  produce an accepted client order. A free start or last vertex had to
  clear both candidate lists when clicked. Each supported zoom has a
  radius of at least 23 world units, so such a point clears the shared
  10⁻⁶-unit contact threshold. A later zoom change leaves that classified
  point intact. This covers both direct snap commits and the free-end
  commits made by double-click or the Commit command. Both sides then
  validate the same points and ends. I found no draft the core emits at
  those zooms that the session refuses under these conditions. The public
  `TrackTool` can be driven at a much smaller scale, which the evidence
  acknowledges. A recognized interior end reaches whole-path validation,
  preserving geometry and `Unconnected` ahead of `JunctionUnsupported`.
  `JoinMismatch` is the preliminary refusal for inconsistent endpoint
  declarations. Findings 2 and 3 describe the limits in the other
  direction, when comparing submitted coordinates to gestures.
  (`crates/client-core/src/track.rs:162`, `crates/client-core/src/track.rs:195`,
  `crates/client-core/src/view.rs:66`, `crates/engine/src/track.rs:379`,
  `crates/engine/src/track.rs:437`, `crates/engine/tests/track_orders.rs:297`,
  `crates/engine/tests/track_orders.rs:518`,
  `crates/client-core/tests/session_orders.rs:275`.)
- The terrain adapter matches the decoded sampler's column X, row Z,
  92-unit spacing, full-cell bounds, diagonal and `u >= v` tie. It checks
  zero and NaN on all three corners of the selected triangle for the
  declared water rule. A piece's world point uses the first two path
  coordinates, the `+12/+16` anchor. The save constructor preserves the
  full graph chain before shortening the train's itinerary. The
  install-backed regression checked 61 graph pieces and their two ends
  with the 57-piece itinerary. The client extension test also pins the
  world-axis mapping.
  (`crates/engine/src/track.rs:581`, `crates/engine/src/track.rs:634`,
  `crates/rt3-kit/src/cities.rs:484`, `crates/engine/src/session.rs:265`,
  `crates/engine/src/session.rs:468`, `crates/engine/tests/track_orders.rs:540`,
  `crates/client-core/tests/session_orders.rs:83`.)
- Track refusal returns before recording topology or appending the
  order. The refusal tests compare the state text and complete network.
  The 0° and 30° footprint tests swap both paths' outcomes. Replay steps
  to each order's tick and calls `apply`, preserving validation for both
  geometry and topology. The intact log reconstructs the network and
  digest. Dropping the build changes the digest, and the build altered
  to cross the house is refused. An altered-but-valid log needs the
  caller's checkpoint digest for comparison, as in design section 5.
  (`crates/engine/src/session.rs:635`, `crates/engine/src/session.rs:667`,
  `crates/engine/tests/track_orders.rs:232`,
  `crates/engine/tests/track_orders.rs:416`,
  `crates/engine/tests/track_orders.rs:483`,
  `crates/engine/tests/track_orders.rs:592`.)
- Each accepted build's canonical line carries its tick, point count,
  ordered finite round-trip coordinates, and both tagged joins. The
  adjacent-float test pins coordinate precision and the literal order
  line pins joins. The order history determines the built network given
  the same boot inputs. `SetHorizon` retains its text, the installed
  save-entry golden matched, and the CLI's persisted order vocabulary
  stays horizon-only. Keeping `SESSION_VERSION` at 3 follows the recorded
  owner decision on #164. The evidence correctly scopes out dispatch,
  undo, save-derived station points and footprints, and client and CLI
  order wiring.
  (`crates/engine/src/session.rs:24`, `crates/engine/src/session.rs:240`,
  `crates/engine/src/session.rs:875`, `crates/rt3ctl/src/session_cmd.rs:663`,
  `crates/engine/tests/track_orders.rs:252`,
  `crates/engine/tests/track_orders.rs:471`,
  `docs/evidence/session-digest-v1.md:88`,
  `docs/evidence/session-digest-v1.md:124`.)
  [Owner decision on #164](https://github.com/diegoami/rt3engine/issues/164#issuecomment-7411860054).
- The offline workspace run passed 282 tests, including doctests. A
  separate engine and client-core run passed 113 with the installation
  and track save. `make fmt`, `make clippy`, the diff whitespace check,
  the install-backed evidence check and the evidence skip regression
  passed. The optional save inventory and controlled-save comparisons
  skipped because their separate inputs were unset. GitHub's `check`
  passed on the reviewed head. The installation and save were read-only,
  and the scratch sources, logs and private Cargo targets were removed.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47348676014).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #165 (merge `5496bc0`) on this clean round, at head `8114f0f`
(2c47f35 plus this review), closing #164, the first slice of M9 claim C5.
The later C5 slices (dispatch on built track, undo, footprints and station
points from the save, client and CLI wiring) stay with #147 and the claim.
Round 4 was the owner's decision after round 3 ("one rule", PR comment,
2026-12-04); the owner also decided on round 1 finding 5 to keep session
version 3 (recorded on #164). CI `check` passed on the head. `make fmt`,
`make clippy` and `make test` with RT3_HOME and RT3_TRACK_SAVE set, on a
private target directory, at 2c47f35: exit 0, 281 passed and 0 failed.
Findings 1–3 of this round are #166.

— Claude Opus 5.5 (claude-opus-5-5), implementer
