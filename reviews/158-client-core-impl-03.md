# PR #158 implementation review, round 3

Revision covered is `9663d72308b8d41184799250961dea78ca3cc594` on
`client/c2-track-tool`. Both `gh pr view 158 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `2c8ff538be35dba915bb65480311b106ab53534f`. The pull request
file list and `git diff --name-only 2c8ff538be35dba915bb65480311b106ab53534f..HEAD`
returned the same 12 paths.

- `Cargo.lock`
- `Cargo.toml`
- `crates/client-core/Cargo.toml`
- `crates/client-core/src/input.rs`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/track.rs`
- `crates/client-core/src/view.rs`
- `crates/client-core/tests/track_tool.rs`
- `docs/evidence/README.md`
- `docs/evidence/client-core-v1.md`
- `reviews/158-client-core-impl-01.md`
- `reviews/158-client-core-impl-02.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. PR #158 lists #157 as its closing issue. I reviewed
the track slice of C2 against #157 and sections 1, 2 and 4 of the client
design. [Issue #157](https://github.com/diegoami/rt3engine/issues/157)

## Findings

1. **Blocking.** Panning or zooming between two clicks can append a
   track order even when the clicks are farther than 8 logical px apart.
   I started at A₁, clicked V, panned 100 world units at Z2, then clicked
   V again 200 ms after the previous release. V moved about 35 logical
   px on screen. The second release produced one order for `[A₁, V]`.
   Repeating with a Z2-to-Z3 zoom anchored at the view centre moved V
   about 185 px and produced the same order. The view changes leave
   the prior press and click coordinates in the recogniser, which compares
   world points using only the current scale. Preserve the pixel-distance
   requirement across view changes and cover the unintended commit with
   an input-sequence check.
   (`crates/client-core/src/lib.rs:104`,
   `crates/client-core/src/input.rs:116`,
   `crates/client-core/src/input.rs:152`,
   `crates/client-core/src/view.rs:82`,
   `crates/client-core/src/view.rs:95`.)
   [Design, input events](../docs/m9-client-ui.md#input-events)

2. **Blocking.** A double click can report a later geometry rule than
   the first failing rule on the attempted path. In a synthetic world
   with a snapped start at `[300, 600]`, a wet endpoint at `[150, 600]`
   and a steep interval between them, the live preview returned
   `InWater { point: 1 }`. The first release returned
   `TooSteep { segment: 0, grade: 1.0 }`. The second release 200 ms later
   was absorbed, leaving `TooSteep` in the message state and zero orders.
   The prefix check correctly allows water at an intermediate vertex,
   but the double-click commit needs the endpoint rule. Preserve the
   round 2 guarantee against committing to the preceding vertex and
   report the first failing whole-draft rule for the intended endpoint.
   (`crates/client-core/src/track.rs:258`,
   `crates/client-core/src/track.rs:283`,
   `crates/client-core/src/track.rs:313`,
   `crates/client-core/src/track.rs:589`,
   `crates/client-core/src/track.rs:607`,
   `docs/evidence/client-core-v1.md:82`.)
   [Design, laying track](../docs/m9-client-ui.md#laying-track-declared-model)

3. **Non-blocking.** The checked-in suite leaves the geometry helper's
   point-segment behavior unpinned. A scratch mutation that made
   `segments_intersect` return false whenever either segment collapsed to
   a point left all 25 track integration tests green. A direct scratch
   probe verified that the reviewed helper handles coincident points and
   a point lying on a nonzero segment. The ordinary click path now
   discards repeated free vertices, so this gap is outside the required
   event-sequence checks.
   (`crates/client-core/src/track.rs:308`,
   `crates/client-core/src/track.rs:698`,
   `crates/client-core/tests/track_tool.rs:801`.)

## Round 2 findings

1. **Resolved for the reported input sequences.** The refused bend makes
   the second click a no-op, preserving the refusal and the empty order
   list. Enter and the Commit button both preserve absorption after a
   refused snap. Removing either part in scratch caused the corresponding
   checked-in test to fail. Finding 2 covers a different case where a
   prefix refusal and the commit's refusal differ.
   (`crates/client-core/src/track.rs:283`,
   `crates/client-core/src/track.rs:294`,
   `crates/client-core/src/lib.rs:97`,
   `crates/client-core/tests/track_tool.rs:770`,
   `crates/client-core/tests/track_tool.rs:784`.)

2. **Resolved.** After one multi-vertex commit, preview and click
   refuse an approach from B₀ both at V and midway along the second
   segment. Both preserve the single order. Disabling committed-path
   projections made the regression fail.
   (`crates/client-core/src/track.rs:446`,
   `crates/client-core/src/track.rs:485`,
   `crates/client-core/tests/track_tool.rs:745`.)

3. **Resolved.** Every successful commit leaves a one-point draft at
   its end. Free and station ends are live committed ends. I extended
   the synthetic station-to-station order from B₀, checked the exact
   second order's join to path 0, and verified that Esc followed by a
   click at B₀ now yields `JunctionUnsupported`. Joining a world chain
   end or a live committed end makes that contact interior. The tests
   assert the next start for both. With an eligible opposite end the
   interior start fails as a junction, and with no eligible end it
   fails the earlier `Unconnected` rule. The transition follows the
   state machine and preserves the chain's degree limit.
   (`crates/client-core/src/track.rs:380`,
   `crates/client-core/src/track.rs:480`,
   `crates/client-core/src/track.rs:559`,
   `crates/client-core/tests/track_tool.rs:234`,
   `crates/client-core/tests/track_tool.rs:267`,
   `crates/client-core/tests/track_tool.rs:624`,
   `crates/client-core/tests/track_tool.rs:869`.)

4. **Resolved.** A separate click on the last free vertex leaves it in
   the draft once, and the next bend is accepted. Re-enabling duplicate
   vertices in scratch failed the regression.
   (`crates/client-core/src/track.rs:308`,
   `crates/client-core/tests/track_tool.rs:801`.)

5. **Resolved.** A tool change drops the pending press and click
   history. Both the rapid Select-to-Track click and release of a press
   started in Select are covered. Removing the reset failed the test.
   (`crates/client-core/src/lib.rs:87`,
   `crates/client-core/tests/track_tool.rs:809`.)

6. **Resolved.** The steep, sharp and overlap checks now check the
   payload, recorded refusal, draft vertices and order count. The house
   case expects corroborated provenance and the station case expects
   declared provenance. Forcing declared provenance failed the house
   case. The refusal helpers compare draft vertices and order count.
   Successful sequence tests compare the exact order list.
   (`crates/client-core/tests/track_tool.rs:194`,
   `crates/client-core/tests/track_tool.rs:234`,
   `crates/client-core/tests/track_tool.rs:433`,
   `crates/client-core/tests/track_tool.rs:501`,
   `crates/client-core/tests/track_tool.rs:710`,
   `docs/evidence/client-core-v1.md:109`.)

## Verification

- `cargo tree -p client-core` reproduced the documented
  `client-core → engine → rt3-kit` dependency chain. The declared zoom,
  click, snap, grade, turn, sample-spacing and length constants match
  the code. The suite exercises the exact synthetic order, its
  unconnected mirror, the free double-click followed by Enter, and
  each named refusal within #157. Joined groups remain joined when
  attempting to close the two-chain loop. The full-draft validator
  applies geometry and topology in table order. Moving water behind
  grade in scratch failed the preview assertion. The failing probes
  exercise recognition and validation through input events. Picking,
  train actions and turning drafts into session orders remain outside
  #157.
  (`docs/evidence/client-core-v1.md:12`,
  `docs/evidence/client-core-v1.md:25`,
  `crates/client-core/src/track.rs:469`,
  `crates/client-core/src/track.rs:599`,
  `crates/client-core/tests/track_tool.rs:234`,
  `crates/client-core/tests/track_tool.rs:284`,
  `crates/client-core/tests/track_tool.rs:299`,
  `crates/client-core/tests/track_tool.rs:420`,
  `crates/client-core/tests/track_tool.rs:869`.)
  [Milestone claims](../docs/milestones.md)
- Scratch probes passed for collinear overlap and separation, endpoint
  and polygon corner contact, contact along a polygon edge, coincident
  and separated point segments, and point segments on or off a segment
  and inside or outside a polygon. Projection handled an interior
  point, clamping to an end, and a collapsed segment. A zero-length
  grade returned zero, and reversal returned 180 degrees.
  (`crates/client-core/src/track.rs:661`,
  `crates/client-core/src/track.rs:678`,
  `crates/client-core/src/track.rs:698`,
  `crates/client-core/src/track.rs:713`,
  `crates/client-core/src/track.rs:741`.)
- Formatting, workspace Clippy with warnings denied, `git diff --check`,
  the install-backed evidence check and its skip regression passed.
  I ran the Makefile recipes directly because Make was unavailable.
  The install-backed workspace run passed 239 tests, including all 32
  client-core tests. Three observer tests failed at server startup.
  A direct run returned `cannot bind 127.0.0.1:0: Operation not permitted
  (os error 1)`. One focused rerun reused a scratch test binary.
  Separate fresh targets reproduced the scratch results and confirmed
  all 32 checked-in client-core tests passed. GitHub's `check` passed on
  the reviewed SHA. The installation was used read-only. Scratch
  sources and private build outputs were removed. The emulator and
  oracle stayed off.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47020762948/job/143961564112)

Round 3 goes to the owner under the round limit.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
