# PR #165 implementation review, round 2

Revision covered is `0b30223fe184279bbde9b8bed2e3392970f7e3cd` on
`engine/164-build-track-path`. Both `gh pr view 165 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `773f5ec1e88ea7083e5a015116e698e881959c1d`, which is also
`origin/main`. The pull request and
`git diff --name-only 773f5ec1e88ea7083e5a015116e698e881959c1d..HEAD`
returned the same 16 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #165 lists #164 as its closing issue. I reviewed the first
slice of milestone 9 claim C5 against #164's scope and done-when, sections 2,
4, 5 and 9 of the client design, and the changed evidence.
[PR #165](https://github.com/diegoami/rt3engine/pull/165),
[issue #164](https://github.com/diegoami/rt3engine/issues/164).

## Findings

1. **Blocking. A free end can land on the saved chain between piece anchors.**
   The widened check sees projected contacts along committed segments, while
   `SessionTrackWorld` supplies the saved chain as isolated point targets. I
   used the integration test's straight four-piece chain at z = 2000.
   From station B's west point `[1552, 1000]`, a click at `[1045, 2000]`
   (between pieces 1 and 2, both interior) at Close zoom refused
   `JunctionUnsupported { contact: Piece { piece: 1, chain: 0 } }`. Submitting
   those same coordinates with a station join at the start and a free end
   returned `Ok(())` and recorded the path. The endpoint lies on the straight
   saved leg. This permits the same unsupported junction that round 1's
   committed-midpoint fix prevents on new track. Recognize actual contacts
   between saved piece anchors in the session's declared chain geometry and
   cover the case through apply and replay. Preserve the client-facing target
   selection and whole-path refusal order.
   (`crates/engine/src/track.rs:319`, `crates/engine/src/track.rs:355`,
   `crates/engine/src/track.rs:562`, `crates/client-core/src/track.rs:215`,
   `crates/client-core/tests/session_orders.rs:52`,
   `docs/evidence/track-orders-v1.md:60`.)

2. **Blocking. Coincident legal targets can change the outcome of loop
   validation.** The client takes the first equally close target. The
   session accepts any exact candidate with the supplied identity. I declared
   A0 at `[500, 600]` and A1 followed by B0 at `[900, 600]`, with flat
   terrain and no footprints. Clicking A0 then the shared point refused
   `LoopUnsupported` because the client always selects A1 over B0 there.
   The same points with joins A0 and B0 returned `Ok(())` from
   `Session::apply`. Both station points are valid declarations in the
   current API. The evidence says the session validates the path with the
   ends the client would give it, but a submitted order can choose the
   unreachable identity and avoid the client's loop refusal. Define and
   test how coincident targets resolve in both entry points, accounting for
   the client also creating a next start directly after a commit.
   (`crates/client-core/src/track.rs:195`,
   `crates/client-core/src/track.rs:215`, `crates/engine/src/track.rs:371`,
   `crates/engine/src/track.rs:415`, `crates/engine/src/track.rs:519`,
   `docs/evidence/track-orders-v1.md:46`.)

3. **Non-blocking. The free-end rule has a narrower compatibility guarantee
   than the evidence states.** At Game zoom, after both sides committed the
   extension `[1090, 2000] → [1090, 2700]`, the client's click from B0 to
   `[1091, 2350]` refused `JunctionUnsupported` on the extension's
   interior. The session accepted that coordinate as free, one unit from
   the track. That difference follows the documented distinction between a
   world-space contact and a pixel snap. In the other direction, the public
   `TrackTool` accepts a caller's scale. At `10⁻⁸` units per pixel it
   emitted a path from piece 3 to `[1552.0000005, 1000]` with a free end.
   The session refused it with `JoinMismatch { end: 1 }`. This scale is
   outside the four supported `ClientCore` zoom levels. Qualify the
   evidence's guarantee by the supported scales and the fact that replay
   validates a submitted world-space order without repeating a click.
   (`crates/client-core/src/track.rs:75`,
   `crates/client-core/src/track.rs:215`, `crates/client-core/src/view.rs:66`,
   `crates/engine/src/track.rs:23`, `crates/engine/src/track.rs:355`,
   `docs/evidence/track-orders-v1.md:60`.)

## Round 1 findings

1. **Fixed.** Both save entry modes now capture the whole graph path before
   any itinerary crop. The install-backed regression ran with the supplied
   save and checked the full target count and both true graph ends against the
   shorter itinerary. (`crates/engine/src/session.rs:467`,
   `crates/engine/src/session.rs:517`, `crates/engine/tests/track_orders.rs:540`.)
2. **Fixed for the reported committed-path case.** A free endpoint exactly
   on its midpoint is now classified as an interior contact and refused.
   A free endpoint on a legal target independently gets `JoinMismatch`.
   Round 2 finding 1 covers the remaining case on the saved chain.
   (`crates/engine/src/track.rs:355`,
   `crates/engine/tests/track_orders.rs:313`,
   `crates/engine/tests/track_orders.rs:378`.)
3. **Fixed.** A declared join requires equality with the target coordinates.
   The test refuses the dry point 5 × 10⁻⁷ units from the target with
   `JoinMismatch` and refuses the exact target with `InWater`.
   (`crates/engine/src/track.rs:371`,
   `crates/engine/tests/track_orders.rs:518`.)
4. **Fixed.** The recognized interior identity reaches `validate` as
   `End::Interior`. The tests cover `OutsideMap` and `Unconnected`
   taking precedence, and `JunctionUnsupported` when the far end joins.
   (`crates/engine/src/track.rs:378`, `crates/engine/src/track.rs:405`,
   `crates/engine/tests/track_orders.rs:297`.)
5. **Resolved by owner decision.** Version 3 is retained. The `SetHorizon`
   format and existing checkpoint order vocabulary remain compatible. The
   new variant contributes an order line only when applied. The decision
   replaces the issue's requested version bump.
   (`crates/engine/src/session.rs:24`, `crates/engine/src/session.rs:240`,
   `crates/rt3ctl/src/session_cmd.rs:663`,
   `docs/evidence/session-digest-v1.md:124`.)
   [Owner decision on #164](https://github.com/diegoami/rt3engine/issues/164#issuecomment-7411860054),
   [PR fix summary](https://github.com/diegoami/rt3engine/pull/165#issuecomment-7412250752).
6. **Fixed.** The terrain test supplies a NaN corner, and the digest test
   compares a coordinate with its adjacent representable value. In a scratch
   copy, removing the NaN predicate and rounding coordinates to three places
   each failed its respective test. Restoring tolerance for legal joins also
   failed the water-boundary join test.
   (`crates/engine/src/track.rs:812`, `crates/engine/tests/track_orders.rs:471`,
   `crates/engine/tests/track_orders.rs:518`.)

## Verification

- Compared with `origin/main`. The extracted thresholds, geometry,
  whole-draft rule order and network updates preserve client behavior. The
  candidate vectors preserve enumeration order and the client retains
  nearest-target selection, pixel radius and gesture flow. The refusal enum
  adds `JoinMismatch` for submitted orders. For the same stable world and
  commit history at supported zooms, a core-emitted join names an exact legal
  target, including the next start supplied after commit. Any click-classified
  free end has cleared every candidate by more than the minimum snap radius
  of 23 world units, which exceeds the session tolerance. The endpoint and
  geometry checks therefore accept those emitted orders. The reverse
  implication has the exceptions above.
  (`crates/client-core/src/track.rs:162`, `crates/client-core/src/track.rs:195`,
  `crates/client-core/src/view.rs:66`, `crates/engine/src/track.rs:274`,
  `crates/engine/src/track.rs:394`, `crates/engine/src/track.rs:455`.)
- Terrain coordinates and heights match the decoded sampler and the local
  city corpus reference. X selects the column and Z the row at 92 units per
  cell. Bounds require a full cell, both implementations split it on the
  same diagonal with the same tie, and the session tests all three selected
  corners for zero or NaN. Saved track uses its first two origin values
  `+12/+16` as `(x, z)`, distinct from the ordinary map object's
  `[x, y, z]` tuple. The core/engine chain extension test also pins this
  axis choice with a different third value.
  (`crates/rt3-kit/src/cities.rs:484`, `crates/rt3-kit/src/rail.rs:534`,
  `crates/engine/src/session.rs:265`, `crates/engine/src/track.rs:540`,
  `crates/engine/src/track.rs:583`, `crates/client-core/tests/session_orders.rs:52`.)
- A refusal returns before applying mutations or appending the order;
  reset clears both the network and log. The tests compare the entire state
  text and network after each refusal, and the footprint test swaps the
  accepted and refused paths between 0° and 30°. The order text distinguishes
  point count, ordered finite coordinates, both tagged joins and application
  tick. With the same boot inputs that order history determines the built
  network. Replay steps to each tick and calls `apply`. The test restores the
  network and digest on an intact log, observes a different digest on a
  dropped path, and gets a track refusal on an altered path. An altered but
  still valid path requires comparing the resulting digest with the expected
  digest, as the checkpoint design specifies. Track persistence through
  `rt3ctl sim session` stays outside this slice. Its log still reads and
  writes `set-horizon`.
  (`crates/engine/src/session.rs:245`, `crates/engine/src/session.rs:542`,
  `crates/engine/src/session.rs:635`, `crates/engine/src/session.rs:667`,
  `crates/engine/src/session.rs:875`, `crates/engine/tests/track_orders.rs:230`,
  `crates/engine/tests/track_orders.rs:416`, `crates/engine/tests/track_orders.rs:483`,
  `crates/rt3ctl/src/session_cmd.rs:663`, `docs/evidence/track-orders-v1.md:156`.)
- The install-backed `cargo test --offline --locked -p client-core -p engine
  --lib --tests` passed all 102 tests, including the 27 unchanged track-tool
  tests. Formatting, workspace Clippy with warnings denied and the diff
  whitespace check passed. The normal client dependency tree contains only
  `engine` and `rt3-kit`. I did not rerun the full workspace test or evidence
  regeneration gates. The installation and save were read-only. Scratch
  sources and the private Cargo target were removed. No emulator or oracle
  was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
