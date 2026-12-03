# PR #158 implementation review, round 1

Revision covered is `f85bba0f377fb4b1adb0020178e5ca4d6810ee54` on
`client/c2-track-tool`. Both `gh pr view 158 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `2c8ff538be35dba915bb65480311b106ab53534f`. The pull request
file list and `git diff --name-only 2c8ff538be35dba915bb65480311b106ab53534f..HEAD`
returned the same ten paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. Scope is the first slice of milestone 9 claim C2.
I read the open issue and used its done-when, the C2 check and the track
portion of the client design. [Issue #157](https://github.com/diegoami/rt3engine/issues/157)

## Findings

1. **Blocking.** The track tool accepts invalid starts and bends into the
   draft. A first click at `[150, 600]` in the test world's water or at
   `[-10, 600]` outside its map returned no refusal and created a
   one-point draft. After `A1 → V`, hovering over `[900, 1300]` correctly
   previewed `TooSharp { vertex: 1, … }`, but clicking appended the point
   and returned no refusal. Enter then refused the draft with the bad
   vertex already in it. The design requires either invalid start
   to leave the tool idle and a sharp bend to leave the prior draft intact.
   A later valid click cannot repair the accepted bad start, and a later
   valid vertex cannot remove the accepted sharp bend.
   (`crates/client-core/src/track.rs:245`,
   `crates/client-core/src/track.rs:273`,
   `crates/client-core/src/track.rs:313`,
   `docs/evidence/client-core-v1.md:48`.)
   [Track laying and refusal state](../docs/m9-client-ui.md#laying-track-declared-model)

2. **Blocking.** A snap commit onto an existing chain end leaves the
   continuation at an already consumed endpoint. Click free ground at
   `[1000, 1650]`, then saved chain 0's piece 10 at `[1000, 2000]`. The
   first order joins at piece 10. Click `[1000, 2300]` and press Enter.
   The second order starts at that same already joined location with
   `CommittedEnd { path: 0, end: 1 }`, although `record` did not register
   it as an available end. Adding a third leg there requires a junction.
   A related case persists after Esc. Commit `A1 → V` and extend it to
   `[1400, 1300]`. After Esc, start from B₀ and aim the new path exactly
   at V. Enter accepts an order with a free far end because consuming
   the first path's end removed it from the lookup entirely. V now
   meets an interior point and must be refused. Preserve the continuation
   location while enforcing endpoint availability, and preserve consumed
   endpoints as interior contacts for later drafts.
   (`crates/client-core/src/track.rs:324`,
   `crates/client-core/src/track.rs:365`,
   `crates/client-core/src/track.rs:390`,
   `crates/client-core/src/track.rs:469`,
   `docs/evidence/client-core-v1.md:66`.)

3. **Blocking.** Interior pieces compete with legal snap targets, and
   the topology validator reverses two refusals. At Z2, click
   `[1020, 2000]` in the test world. Chain end 10 at `[1000, 2000]` is
   within the snap radius, yet the draft starts at interior piece 11
   at `[1030, 2000]`. Section 4 makes chain ends and unattached station
   points eligible for this snap. Interior contact detection is also
   needed for refusals. For a geometrically valid path with one free
   end and one interior contact, zero ends join. Issue #157 and the
   evidence put `Unconnected` first, but the explicit exception returns
   `JunctionUnsupported`. The integration test at line 269 enshrines
   that exception. Test the precedence conflict separately from a
   junction on a draft whose opposite end legally joins.
   (`crates/client-core/src/track.rs:338`,
   `crates/client-core/src/track.rs:347`,
   `crates/client-core/src/track.rs:390`,
   `crates/client-core/tests/track_tool.rs:269`,
   `docs/evidence/client-core-v1.md:57`.)

4. **Blocking.** Cancellation leaves the click history armed. Click A₁,
   cancel with Esc or `InputEvent::Cancel`, and click A₁ again within
   400 ms. The tool stays idle because the recogniser classifies the
   attempted new start as `Click{2}` and the idle tool handles it as
   commit. A right click reproduced the same result. Esc
   also leaves a primary press in flight: pressing, hitting Esc and
   releasing started a draft on release. Reset the pending gesture at
   cancellation and assert that only a fresh click starts a draft.
   (`crates/client-core/src/input.rs:142`,
   `crates/client-core/src/input.rs:168`,
   `crates/client-core/src/track.rs:260`,
   `crates/client-core/src/track.rs:272`,
   `crates/client-core/tests/track_tool.rs:235`.)

5. **Blocking.** The refusal tests leave #157's input-sequence
   done-when incomplete. The all-reasons table calls `TrackTool::validate`
   with constructed endpoint classifications and compares names. It
   cannot show which input triggers the refusal, whether the draft changed,
   or whether the core appended an order. It also leaves payloads such as
   the footprint type and provenance unchecked. The test titled
   `committed_paths_join_chains_and_refuse_loops` builds one path and
   supplies an already attached station directly to `validate`, even
   though the click path cannot snap to that station point. Deleting the
   group-relabeling loop left all 13 integration tests green. A loop test
   should merge two chains using real clicks, then attempt closure at
   their remaining ends. The same suite passed with a fixed 16-world-unit
   snap radius and with grade sampled only at segment endpoints. Add
   event-driven refusal and state assertions, including a zoom where an
   off-centre click distinguishes a pixel radius from a world radius
   and a profile with a steep interior interval between flat endpoints.
   (`crates/client-core/tests/track_tool.rs:295`,
   `crates/client-core/tests/track_tool.rs:381`,
   `crates/client-core/tests/track_tool.rs:419`,
   `crates/client-core/src/track.rs:452`,
   `crates/client-core/src/track.rs:547`,
   `docs/evidence/client-core-v1.md:78`.)

6. **Non-blocking.** The click rule and evidence need to state how a
   drag that returns to the press point is classified. Issue #157 and
   section 4 specify distance between press and release. A press at
   `[0, 0]` and release there produced a click with no move event, but
   adding an intermediate move to `[10, 0]` at one world unit per pixel
   suppressed it. An explicit drag rule makes sense for the Select pan
   binding. The implementation and its test already choose that
   behavior, and the evidence table describes only the endpoints.
   (`crates/client-core/src/input.rs:128`,
   `crates/client-core/src/input.rs:136`,
   `crates/client-core/src/input.rs:264`,
   `docs/evidence/client-core-v1.md:29`.)

7. **Non-blocking.** Two boundary inputs panic in debug builds. An
   `InputEvent::Zoom` with `steps: i32::MAX` at the default Z2
   overflows before the clamp. Calling public `TrackTool::validate`
   with an empty slice underflows before it reaches `TooShort`.
   Ordinary wheel steps and gesture-produced drafts avoid these cases.
   (`crates/client-core/src/view.rs:82`,
   `crates/client-core/src/track.rs:382`,
   `crates/client-core/src/track.rs:494`.)

## Verification

- All 20 client-core tests passed. The checked-in synthetic sequence
  produced the exact station-to-station draft and the automatic next
  start. The free mirror produced `Unconnected`. The free double click
  plus Enter produced one order, and the Commit button matched Enter.
  Removing snap-pair absorption in scratch made the refused-snap
  double-click test fail. The separate successful-snap test still passed
  under that mutation because the next draft had only one point.
  (`crates/client-core/tests/track_tool.rs:153`,
  `crates/client-core/tests/track_tool.rs:179`,
  `crates/client-core/tests/track_tool.rs:195`,
  `crates/client-core/tests/track_tool.rs:211`,
  `crates/client-core/tests/track_tool.rs:467`.)
- External probes exercised collinear overlap and separation, endpoint
  and polygon corner touches, collinear contact with a polygon edge,
  point segments on and off other segments, and point segments inside
  and outside a polygon. All returned the expected result. Restricting
  intersections to strict crossings in scratch failed the checked-in
  `SelfOverlap` case. The constants for slop, timing, snap, grade,
  turn, spacing, zoom and length match the evidence. The view's anchor
  and pan tests passed. `cargo tree -p client-core` reproduced the
  documented chain `client-core → engine → rt3-kit`.
  (`crates/client-core/src/track.rs:545`,
  `crates/client-core/src/track.rs:583`,
  `crates/client-core/src/view.rs:104`,
  `docs/evidence/client-core-v1.md:12`,
  `docs/evidence/client-core-v1.md:25`.)
- The crate's order drafts and dependency tree cover the track slice
  of C2. The broader world picking and train/dispatch sequence remain
  outside #157. Engine order adoption, `NoCompany` and undo are also
  outside this slice.
  (`crates/client-core/src/lib.rs:23`,
  `docs/evidence/client-core-v1.md:71`.)
- Formatting, workspace Clippy with warnings denied, `git diff --check`,
  the install-backed evidence check and its skip regression passed.
  Optional controls without fixture variables followed the normal skip
  path. I ran the Makefile recipes directly because Make was unavailable.
  The evidence script ran from a scratch copy of the exact revision.
  Three observer tests failed at server startup. Direct invocation
  reported `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`.
  Across the workspace run and the follow-up suites skipped by Cargo after
  the observer failure, 227 tests passed, including all six doctests.
  GitHub's check status was unavailable from this session. The installation
  was used read-only. Scratch sources and private build outputs were
  removed. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Five blocking findings remain.
