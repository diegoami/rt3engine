# PR #158 implementation review, round 4

Revision covered is `e92280ae8b1e9574b438c01dd176dcdbf3dc52f2` on
`client/c2-track-tool`. Both `gh pr view 158 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `2c8ff538be35dba915bb65480311b106ab53534f`. The pull request
file list and `git diff --name-only 2c8ff538be35dba915bb65480311b106ab53534f..HEAD`
returned the same 13 paths.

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
- `reviews/158-client-core-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. PR #158 lists #157 as its closing issue. I reviewed
the first track slice of milestone 9 claim C2 against #157's done-when
and sections 1, 2 and 4 of the client design. This round follows the owner's
December 3 decision to fix all three round 3 findings and require a clean
round 4. [Issue #157](https://github.com/diegoami/rt3engine/issues/157),
[Owner decision](https://github.com/diegoami/rt3engine/pull/158#issuecomment-7371554554)

## Findings

1. **Non-blocking.** The checked-in suite leaves two click-distance cases
   uncovered. Removing the release-distance check for a press with no
   `PointerMove` events left all 35 tests green. Comparing the second click's
   position to a fixed eight world units also left all 35 green. At Z2,
   a scratch probe verified that a press released 24 world units away
   produces no click even without a move event. A second probe verified
   that two clicks 23 world units apart (exactly 8 px) and 400 ms apart
   produce `Click{2}`, while 24 units or 401 ms yields `Click{1}`. Both probes
   failed against their corresponding mutations. The reviewed implementation
   handles both cases, and the required order and refusal sequences are
   covered.
   (`crates/client-core/src/input.rs:116`,
   `crates/client-core/src/input.rs:139`,
   `crates/client-core/src/input.rs:152`,
   `crates/client-core/src/input.rs:237`,
   `crates/client-core/src/input.rs:265`,
   `crates/client-core/src/input.rs:287`.)

## Round 3 findings

1. **Resolved.** Pan and Zoom tell the recogniser to forget the last click
   and mark an in-flight press as a drag, as the owner decided. At Z2 with
   A₁ and V in the draft, panning 100 world units or zooming one level
   around the view centre before clicking V again leaves `[A₁, V]` and an
   empty order list. A press that spans the pan leaves Track idle. Retaining
   the click, retaining the press as a click candidate, and omitting the
   zoom notification each failed the checked-in input-sequence test in
   scratch.
   (`crates/client-core/src/lib.rs:104`,
   `crates/client-core/src/input.rs:195`,
   `crates/client-core/tests/track_tool.rs:842`,
   `docs/evidence/client-core-v1.md:45`.)
2. **Resolved.** A refused free bend now reports the whole attempted
   draft's first failure. In the wet-slope sequence, the preview and first
   release both gave `InWater { point: 1 }`, ahead of the steep interval.
   The paired release was absorbed and retained the refusal, the original
   one-point draft and the empty order list. Returning the prefix's result
   instead failed the assertion. The separate refused sharp-bend sequence
   still prevents the second release from committing the prior vertices.
   (`crates/client-core/src/track.rs:286`,
   `crates/client-core/src/track.rs:313`,
   `crates/client-core/src/track.rs:610`,
   `crates/client-core/tests/track_tool.rs:771`,
   `crates/client-core/tests/track_tool.rs:912`,
   `docs/evidence/client-core-v1.md:64`.)
3. **Resolved.** The new segment test checks a collapsed segment on, at
   the end of and off a nonzero segment, coincident and distinct points,
   and collinear overlap, end contact and separation. It also checks
   crossing and parallel segments. Forcing point segments to miss failed
   the test. Removing the collinear and touching cases from the helper
   failed it too.
   (`crates/client-core/src/track.rs:703`,
   `crates/client-core/src/track.rs:759`.)

## Verification

- `cargo tree -p client-core` reproduced `client-core → engine → rt3-kit`.
  The declared click, snap, grade, turn, length, sample-spacing and zoom
  constants match their use in code. The view tests check clamped levels,
  an off-centre zoom anchor and the pan direction. The client core has
  no graphics or window dependency. This verifies the dependency check
  and the input-sequence check for #157's track slice of C2.
  (`docs/evidence/client-core-v1.md:12`,
  `docs/evidence/client-core-v1.md:25`,
  `crates/client-core/src/track.rs:8`,
  `crates/client-core/src/view.rs:104`.)
- The station sequence emits exactly `[A₁, V, B₀]` with the two
  station joins. Its unsnapped mirror reports `Unconnected`. The
  off-target double click followed by Enter leaves exactly one order.
  Enter and the button produce the same order, and Esc drops the draft.
  Refusal sequences check payloads, the draft and order count. An
  independent probe previewed a legal multi-vertex draft at its last
  vertex and produced the corresponding exact order with Enter.
  (`crates/client-core/tests/track_tool.rs:234`,
  `crates/client-core/tests/track_tool.rs:284`,
  `crates/client-core/tests/track_tool.rs:299`,
  `crates/client-core/tests/track_tool.rs:314`,
  `crates/client-core/tests/track_tool.rs:330`,
  `crates/client-core/tests/track_tool.rs:420`.)
- Committing preserves the new start, keeps free and station ends live,
  and records extended or consumed ends and committed path interiors as
  contacts. Legal snap targets take precedence. Validation checks map,
  water, footprint, grade, turn, length and overlap before connectivity,
  junction and loop checks. Forcing a fixed world-unit snap radius,
  skipping group relabeling, and only absorbing snap outcomes each
  failed the associated input-sequence assertion in scratch.
  (`crates/client-core/src/track.rs:386`,
  `crates/client-core/src/track.rs:412`,
  `crates/client-core/src/track.rs:475`,
  `crates/client-core/src/track.rs:538`,
  `crates/client-core/src/track.rs:605`,
  `crates/client-core/tests/track_tool.rs:520`,
  `crates/client-core/tests/track_tool.rs:745`,
  `crates/client-core/tests/track_tool.rs:959`.)
- Scratch probes verified footprint contact along an edge and at a
  corner, point segments inside and outside the footprint, and nearest
  points on a segment, beyond its end and on a collapsed segment.
  (`crates/client-core/src/track.rs:718`,
  `crates/client-core/src/track.rs:745`.)
- Formatting, workspace Clippy with warnings denied, `git diff --check`,
  the install-backed evidence check and its skip regression passed.
  Optional controls without fixture variables followed the normal skip
  path. I ran the gate recipes directly, using a private Cargo target
  directory for each build. The install-backed workspace run with
  `--no-fail-fast` passed 242 tests, including all 35 client-core tests.
  Three observer tests stopped at server startup. Direct invocation
  returned `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`.
  GitHub's `check` passed on the reviewed SHA. The installation was used
  read-only. Scratch sources and private build outputs were removed.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47064126608/job/144106632301)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking findings remain.

## Completion

Merged as PR #158 (merge `a26fab8`) on this clean round, closing #157 (M9
claim C2, first slice: input recognition, view state, the track tool and
draft validation). Round 4 was the owner's decision after round 3 (PR
comment, 2026-12-03). Finding 1 of this round, non-blocking, is tracked in
#159. CI `check` green on the head. `make fmt`, `make clippy` and
`make test` with RT3_HOME and RT3_TRACK_SAVE set, on a private target
directory: exit 0, 245 passed and 0 failed on the third run; the first two
runs each failed a different set of `rt3-kit` install-reading tests with
`OutOfMemory` (os error 12) on reads under the WSL `/mnt/c` mount, while
the branch left `rt3-kit` unchanged and main passed the same tests (PR
comment). The engine's adoption of `BuildTrackPath` is C5's.

— Claude Opus 5.5 (claude-opus-5-5), implementer
