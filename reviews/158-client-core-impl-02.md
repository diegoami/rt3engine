# PR #158 implementation review, round 2

Revision covered is `8037bf271f96e222437dcfeddb653458d830502a` on
`client/c2-track-tool`. Both `gh pr view 158 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `2c8ff538be35dba915bb65480311b106ab53534f`. The pull request
file list and `git diff --name-only 2c8ff538be35dba915bb65480311b106ab53534f..HEAD`
returned the same 11 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. PR #158 lists #157 as its closing issue. I reviewed
the first slice of C2 against the issue and the client design sections 1, 2
and 4. [Issue #157](https://github.com/diegoami/rt3engine/issues/157)

## Findings

1. **Blocking.** A double-click on a refused bend builds to the previous
   vertex. I clicked A₁, then V, then double-clicked `[900, 1300]` with
   releases 200 ms apart. The first release returned `TooSharp` and
   preserved `[A₁, V]`. The second appended a path ending at V and
   cleared the refusal. The design's double-click commit assumes the
   first click added the endpoint. Preserve the refusal and the order list
   when that click fails. Also keep a refused snap's second click absorbed
   across Enter or Commit. With a free draft `[260, 600] → [350, 600]`,
   clicking A₁ returned `CrossesFootprint`, Enter returned
   `Unconnected`, and the second click on A₁ repeated `Unconnected`.
   Enter clears the absorption flag while the recogniser still considers
   the next click part of the same pair.
   (`crates/client-core/src/input.rs:152`,
   `crates/client-core/src/track.rs:278`,
   `crates/client-core/src/track.rs:295`,
   `crates/client-core/src/track.rs:335`,
   `crates/client-core/src/lib.rs:129`,
   `crates/client-core/tests/track_tool.rs:435`,
   `crates/client-core/tests/track_tool.rs:578`.)
   [Design, tool state machine](../docs/m9-client-ui.md#tool-state-machine)

2. **Blocking.** A later draft can commit with its endpoint on the
   interior of a path this tool already built. I committed
   `A₁ → V → [1400, 1250]` in one order, pressed Esc, started from B₀
   and clicked V. Enter appended `[B₀, V]` with joins
   `[Some(Station B), None]`. In a clean repeat, clicking
   `[1250, 1200]`, the midpoint of the second segment, produced the same
   acceptance. The rubber-band preview gave no refusal in either case.
   `record` stores the two ends of each path, so `snap` sees consumed
   ends but misses the interior created by a multi-vertex commit. With B₀
   joined, this contact should yield `JunctionUnsupported` and leave the
   order list unchanged. Add event coverage using a path committed in one
   order, including a contact between vertices.
   (`crates/client-core/src/track.rs:253`,
   `crates/client-core/src/track.rs:404`,
   `crates/client-core/src/track.rs:447`,
   `crates/client-core/src/track.rs:523`,
   `crates/client-core/tests/track_tool.rs:639`.)
   [Design, supported topology](../docs/m9-client-ui.md#supported-topology-declared)

3. **Blocking.** The new transition to idle after a joined end conflicts
   with #157's next-start requirement and the design's explicit transition
   back to drafting after a snap commit. The tests now require idle after
   both station and chain-end joins. Going idle removes the unsafe
   continuation from round 1. At a consumed chain end, another leg would
   exceed the degree limit. For a station, the design also excludes
   attached station points from snap eligibility. Those restrictions
   govern joins. The issue and the state machine still require the new end
   to become the next start. Deliver a topology-safe transition that
   follows the stated contract, or record the owner's decision to change
   the contract and align the issue, design and tests with it. The
   builder's evidence note records the current behavior.
   (`crates/client-core/src/track.rs:362`,
   `crates/client-core/src/track.rs:388`,
   `crates/client-core/src/track.rs:397`,
   `crates/client-core/tests/track_tool.rs:225`,
   `crates/client-core/tests/track_tool.rs:619`,
   `docs/evidence/client-core-v1.md:69`.)
   [Issue #157](https://github.com/diegoami/rt3engine/issues/157),
   [Design, tool state machine](../docs/m9-client-ui.md#tool-state-machine)

4. **Non-blocking.** Repeating a free vertex in a separate click can
   leave the draft unable to accept another bend. With clicks one second
   apart, `[A₁, V, V]` was accepted. Clicking `[1400, 1250]` then
   returned `SelfOverlap { segments: [0, 2] }` and left the duplicate
   in the draft. The zero-length middle segment separates the two real
   segments by index, so the intersection check counts the shared bend
   as a self-intersection. The same path with V once committed. This
   occurs when two distinct clicks land at exactly the same world point.
   (`crates/client-core/src/track.rs:293`,
   `crates/client-core/src/track.rs:605`,
   `crates/client-core/src/track.rs:612`,
   `crates/client-core/src/track.rs:641`.)

5. **Non-blocking.** Tool switches clear the draft but preserve the
   pending press and double-click history. A Select click at A₁ followed
   by a switch to Track and an A₁ click 200 ms later left the tool idle.
   A press begun in Select and released after switching to Track started
   a draft. The tool-change test checks that leaving Track drops the draft
   and delays its next click by four seconds.
   (`crates/client-core/src/lib.rs:87`,
   `crates/client-core/src/lib.rs:115`,
   `crates/client-core/src/track.rs:282`,
   `crates/client-core/src/input.rs:139`,
   `crates/client-core/tests/track_tool.rs:303`.)

6. **Non-blocking.** The evidence says every refusal test checks the
   outcome, last refusal, draft and order list. The steep, sharp and
   overlap cases check their outcome and draft, with the overlap case
   checking only the remaining vertex count. All synthetic footprints
   carry `Declared`. Hard-coding that value in the refusal payload
   left all 20 checked-in integration tests green. The current code
   forwards the supplied provenance.
   (`docs/evidence/client-core-v1.md:100`,
   `crates/client-core/tests/track_tool.rs:88`,
   `crates/client-core/tests/track_tool.rs:424`,
   `crates/client-core/tests/track_tool.rs:435`,
   `crates/client-core/tests/track_tool.rs:475`,
   `crates/client-core/src/track.rs:581`.)

## Round 1 findings

1. **Resolved for the reported clicks.** The start checks reject water
   and off-map clicks without creating a draft. The bend check rejects
   the sharp turn without appending its vertex. The new double-click
   failure after that refusal is finding 1.
   (`crates/client-core/src/track.rs:295`,
   `crates/client-core/src/track.rs:315`,
   `crates/client-core/tests/track_tool.rs:382`,
   `crates/client-core/tests/track_tool.rs:435`.)
2. **Partly resolved.** The snap onto existing piece 10 can no longer
   leave an extendable start there. A continued committed end remains
   detectable as an interior contact after Esc. The new idle transition
   leaves the next-start contract open in finding 3. Finding 2 covers
   interior points that were never ends.
   (`crates/client-core/src/track.rs:362`,
   `crates/client-core/src/track.rs:388`,
   `crates/client-core/src/track.rs:533`,
   `crates/client-core/tests/track_tool.rs:600`,
   `crates/client-core/tests/track_tool.rs:639`.)
3. **Resolved.** Legal targets beat nearer interior contacts.
   `Unconnected` wins with zero legal joins, and the same interior
   contact yields `JunctionUnsupported` when the opposite end joins.
   Both cases go through input events.
   (`crates/client-core/src/track.rs:422`,
   `crates/client-core/src/track.rs:447`,
   `crates/client-core/tests/track_tool.rs:524`,
   `crates/client-core/tests/track_tool.rs:546`.)
4. **Resolved.** Esc and Cancel clear both pending recogniser fields.
   Right-click release clears the press and click history. The tests
   exercise the immediate restart for all three and the release of a
   press interrupted by Esc.
   (`crates/client-core/src/input.rs:139`,
   `crates/client-core/src/input.rs:174`,
   `crates/client-core/tests/track_tool.rs:320`.)
5. **Resolved for the issue's input-sequence check.** All named reasons
   are exercised through input events. The synthetic and free
   double-click plus Enter tests compare exact orders, and the
   refused-snap test makes absorption observable. The sequence that
   joins two chains and tries to close them detects broken group
   relabeling. The two zoom cases detect a fixed world-space snap
   radius, and the flat-ended profile detects endpoint-only grade
   sampling. Finding 6 records the remaining limits of the assertions.
   (`crates/client-core/tests/track_tool.rs:210`,
   `crates/client-core/tests/track_tool.rs:273`,
   `crates/client-core/tests/track_tool.rs:382`,
   `crates/client-core/tests/track_tool.rs:496`,
   `crates/client-core/tests/track_tool.rs:578`,
   `crates/client-core/tests/track_tool.rs:735`.)
6. **Resolved.** The evidence now states the intervening-motion rule
   for a drag that returns to the press point. The recogniser test
   verifies that rule and scales the threshold at a second zoom.
   (`docs/evidence/client-core-v1.md:29`,
   `crates/client-core/src/input.rs:131`,
   `crates/client-core/src/input.rs:273`.)
7. **Resolved.** Zoom widens the sum before clamping. Validation guards
   inputs shorter than two points before indexing. Both extremes of zoom
   and the empty validation input have regression assertions.
   (`crates/client-core/src/view.rs:82`,
   `crates/client-core/src/view.rs:117`,
   `crates/client-core/src/track.rs:437`,
   `crates/client-core/tests/track_tool.rs:799`.)

## Verification

- `cargo tree -p client-core` reproduced the documented chain
  `client-core → engine → rt3-kit`. The zoom, timing, click slop, snap
  radius, grade bands and sampling, turn and path-length declarations
  match the implementation. The view tests check anchor retention,
  clamping and the pan direction. The validation code runs the
  full-draft rules in table order. The preview uses that validator.
  The broader picking and train sequence in C2 and engine adoption in
  C5 are outside #157.
  (`docs/milestones.md:336`,
  `docs/evidence/client-core-v1.md:12`,
  `docs/evidence/client-core-v1.md:25`,
  `crates/client-core/src/view.rs:104`,
  `crates/client-core/src/track.rs:253`,
  `crates/client-core/src/track.rs:437`,
  `crates/client-core/src/track.rs:563`.)
- Scratch geometry probes passed for collinear overlap and separation,
  segment endpoint and polygon corner contact, contact along a polygon
  edge, coincident and separated point segments, and point segments on
  or off a segment and inside or outside a polygon. Zero-length grade
  and a reversal angle also returned the expected values. Finding 4
  concerns how draft validation uses otherwise correct intersections.
  (`crates/client-core/src/track.rs:623`,
  `crates/client-core/src/track.rs:641`,
  `crates/client-core/src/track.rs:661`,
  `crates/client-core/src/track.rs:692`.)
- Each of the nine mutations listed in the evidence failed a checked-in
  assertion when applied in scratch. I tested retaining the last click
  on Esc or Cancel and retaining it on right click separately. Skipping
  absorption for a refused snap also failed its assertion. In addition
  to the mutations, scratch input sequences reproduced findings 1, 2,
  4 and 5 on the reviewed code.
  (`docs/evidence/client-core-v1.md:114`,
  `crates/client-core/tests/track_tool.rs:320`,
  `crates/client-core/tests/track_tool.rs:578`.)
- Formatting, workspace Clippy with warnings denied, `git diff --check`,
  the install-backed evidence check and its skip regression passed.
  Optional controls without fixture variables followed the normal skip
  path. I ran the Makefile recipes directly because Make was unavailable
  and used `--no-fail-fast` for the workspace tests. The install-backed
  run passed 234 tests, including all 27 client-core tests. Three
  observer tests failed at server startup. Direct invocation returned
  `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`.
  GitHub's `check` passed on the reviewed SHA. The installation was used
  read-only. Scratch sources and private build outputs were removed.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47018073369/job/143952527153)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Three blocking findings remain.
