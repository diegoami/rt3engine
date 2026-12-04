# PR #179 implementation review, round 2

Revision covered is `c0a727cce909ba5eb725c5a3e7973cdf0cab9000` on
`client/178-train-tool`. Both `gh pr view 179 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `770d1e670d4f44e30c911ab087de84f9b02b714b`. The pull request and
`git diff --name-only 770d1e670d4f44e30c911ab087de84f9b02b714b..HEAD`
returned the same 13 paths.

- `crates/client-core/src/lib.rs`
- `crates/client-core/src/track.rs`
- `crates/client-core/src/train.rs`
- `crates/client-core/tests/session_orders.rs`
- `crates/client-core/tests/track_tool.rs`
- `crates/client-core/tests/train_tool.rs`
- `crates/engine/src/session.rs`
- `docs/evidence/buy-orders-v1.md`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`
- `reviews/179-train-tool-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the closing reference, read #178 and the
owner's purchase decision, and checked each round 1 finding and the
builder's “Fixes for round 1” comment against the current revision.
[PR #179](https://github.com/diegoami/rt3engine/pull/179),
[#178](https://github.com/diegoami/rt3engine/issues/178),
[owner decision on #173](https://github.com/diegoami/rt3engine/issues/173#issuecomment-7419096204).

## Findings

1. **Non-blocking. The Train tests miss a dwell control stuck at five.**
   The only test that calls `set_dwell` sets the default, and the refusal
   cases assert the picked train and stops but omit the dwell. All 45
   client-core tests passed when I changed the setter to keep the default.
   On the reviewed head, a scratch test set dwell to 17, kept it through a
   refusal, and logged a later accepted dispatch with 17. Keep the
   design's five-tick sequence and pin a non-default value in a separate
   assertion. The head implements the setter and preserves the draft.
   (`crates/client-core/tests/train_tool.rs:235`,
   `crates/client-core/tests/train_tool.rs:327`,
   `crates/client-core/src/train.rs:112`.)
2. **Non-blocking. The client test of refused Undo misses lost track
   state.** The current `TrainOnTrack` case switches to Train, which
   clears the live track draft, and ends after checking the refusal and
   order count. All 45 client-core tests passed when I moved the draft
   cancellation, recogniser reset and network pop ahead of the refusal
   check. A scratch two-build test at the head restored the previous
   committed end after Undo, then verified that a refused Undo from
   Track preserved the live draft and the same snap target on a fresh
   click. That sequence would pin the local state as well as the refusal.
   (`crates/client-core/tests/train_tool.rs:487`,
   `crates/client-core/src/lib.rs:245`,
   `crates/client-core/src/track.rs:55`.)
3. **Non-blocking. The short API descriptions overstate the parity
   guarantee.** The `undo` doc and the evidence's success bullet say the
   networks agree again, although the host-contract section correctly
   explains that a successful Undo can pop different paths when the
   networks already differ. Also, `last_refusal` wraps Track gesture
   refusals in the session enum. Its “as the session would give it”
   description is too broad for Track. The saved-leg test demonstrates
   that a click one unit off the leg snaps and refuses in the core while
   the session accepts a free end at the raw coordinate. Scope the Undo
   sentence to a synchronized pair, and describe Track's contribution to
   S13 as a gesture refusal using the shared type. Dispatch, Buy and Undo
   do use the session's exact checks.
   (`crates/client-core/src/lib.rs:124`,
   `crates/client-core/src/lib.rs:239`,
   `crates/client-core/src/lib.rs:302`,
   `docs/evidence/client-core-v1.md:165`,
   `docs/evidence/client-core-v1.md:174`,
   `crates/client-core/tests/session_orders.rs:379`.)

## Round 1 findings

1. **Fixed.** Successful Undo clears the recogniser as well as the
   Track draft and absorption flag. The regression ends the path with
   a single click, then clicks the same point 200 ms later in the same
   tool after the host applies Undo. Removing the reset alone failed at
   the assertion that the next click starts a draft. The head passed
   and joined B's station point.
   (`crates/client-core/src/lib.rs:249`,
   `crates/client-core/tests/train_tool.rs:385`.)
2. **Fixed.** A first stop that has lost its chain yields an empty
   offer list. No first stop still offers every placed station. Returning
   all places on the failed lookup reproduced the old failure in the
   regression. The head kept A while offering nothing, then offered
   5 and 6 after A was removed.
   (`crates/client-core/src/train.rs:121`,
   `crates/client-core/tests/train_tool.rs:417`.)
3. **Fixed.** The API and evidence state the synchronization contract
   and the limits of this slice. I reproduced both examples. A fresh
   core over an already built A–B path emitted a duplicate that the
   session refused with `Track(JoinMismatch { end: 0 })`. The core had
   already recorded the draft locally and received no feedback from
   the session refusal. After a second writer extended A–B, the
   original core undid A–B while the session
   undid the extension. The next click in the core joined A as a
   station point while A–B remained in the session. Finding 3 covers
   the shorter descriptions that still need the same qualification.
   (`crates/client-core/src/lib.rs:77`,
   `crates/client-core/src/track.rs:197`,
   `docs/evidence/client-core-v1.md:174`.)
4. **Fixed.** The test applies the first purchase before buying again
   and checks train 2 in both the core and the session. Hard-coding
   train 1 failed with `Some(1)` where `Some(2)` was expected. The
   head passed.
   (`crates/client-core/src/lib.rs:235`,
   `crates/client-core/tests/train_tool.rs:373`.)

## Verification

- **Session parity.** The core forwards the same train, stops and dwell
  to the unchanged dispatch builder used by `Session::apply`. The
  builder checks train identity, stop count, placement of all stops,
  chain agreement and repeated stops in that order. Purchase still
  checks the locomotive before the first bad car. Undo still checks for
  an empty network before route use. Moving network reconstruction after
  those checks preserves the accepted result and avoids rebuilding on a
  refused Undo. All three refusal paths return before mutating session
  state or appending to its log. The existing engine order tests verify
  the rejected state and the accepted cases.
  (`crates/engine/src/session.rs:410`,
  `crates/engine/src/session.rs:623`,
  `crates/engine/src/session.rs:634`,
  `crates/engine/src/session.rs:722`,
  `crates/engine/src/session.rs:1107`.)
- **C2 and C5 sequence.** The synthetic input sequence exercised the
  absorbed second click, then a purchase and dispatch. An independent
  saved chain exercises the narrowing of the S10 list. The order list
  and session log contained the build, buy and train 1 schedule with
  stops A then B and dwell 5. The bought train moved and replay matched
  the digest. The existing Track test pins the full path and joins.
  Its assertions and the session integration assertions survive the
  expanded enum and wrapped refusal. The existing pixel-snap versus
  world-space endpoint check is preserved. The engine evidence updates
  match the public checks and core wiring, and leave the CLI and
  save-derived footprints as open work.
  (`crates/client-core/tests/train_tool.rs:207`,
  `crates/client-core/tests/train_tool.rs:265`,
  `crates/client-core/tests/track_tool.rs:243`,
  `crates/client-core/tests/session_orders.rs:379`,
  `docs/evidence/buy-orders-v1.md:26`,
  `docs/evidence/dispatch-orders-v1.md:64`,
  `docs/evidence/track-orders-v1.md:216`,
  `docs/evidence/undo-orders-v1.md:20`.)
- **Tool state and topology.** Picks and purchases clear the stops,
  refusals retain the schedule, successful dispatch returns to
  `TrainPick`, and changing tools drops the pick and stops. Dwell
  starts at five and persists across these transitions. In the
  two-build probe I dispatched on the older path, undid the extension,
  then attempted to undo under the train. Both the core and the session
  returned `TrainOnTrack { train: 0 }`, and the session text, core
  draft and committed snap target survived. The host owns the Ctrl+Z
  binding, which invokes the same Undo as S4 from any tool.
  (`crates/client-core/src/lib.rs:143`,
  `crates/client-core/src/lib.rs:191`,
  `crates/client-core/src/lib.rs:239`,
  `crates/client-core/src/train.rs:66`,
  `crates/client-core/src/train.rs:92`,
  `docs/evidence/client-core-v1.md:161`.)
- **Dependencies and gates.** `cargo tree -p client-core --edges normal`
  showed only `client-core → engine → rt3-kit`. Formatting, workspace
  Clippy, diff whitespace and all 315 fixture-free workspace tests
  passed. The install-backed evidence check and its skip regression
  passed in a scratch copy. The evidence check skipped optional
  comparisons for additional saves. The install-enabled workspace run
  passed all 141 client-core and engine unit and integration tests.
  It stopped in the unchanged observer suite with 266 passing and
  three failures. Those three expected a loopback address, and a
  direct TCP socket probe returned `Operation not permitted` in the
  sandbox. The 40 remaining CLI tests passed in a separate
  install-enabled run. GitHub's `check` passed on the verified SHA.
  All Cargo runs used private targets. The installation and save
  were read-only.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47409746638/job/145309760711).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #179 (merge `9d1b90a`) on this clean round, at head `ad6e3be`
(c0a727c plus this review), closing #178: the client core's Train tool,
purchase, dispatch and undo (M9 C2 and C5). CI `check` passed on the head.
`make fmt`, `make clippy` and `make test` with RT3_HOME and RT3_TRACK_SAVE
set, on a private target directory, at c0a727c: exit 0, 315 passed and 0
failed. Findings 1–3 of this round are #180.

— Claude Opus 5.5 (claude-opus-5-5), implementer
