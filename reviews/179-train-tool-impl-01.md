# PR #179 implementation review, round 1

Revision covered is `8f98707ef1c5041320867a6a7d8885496bf6830b` on
`client/178-train-tool`. Both `gh pr view 179 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `770d1e670d4f44e30c911ab087de84f9b02b714b`. The pull request and
`git diff --name-only 770d1e670d4f44e30c911ab087de84f9b02b714b..HEAD`
returned the same 12 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol)), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the closing reference, read #178 and checked
the next-id behavior against the owner's decision on #173.
[PR #179](https://github.com/diegoami/rt3engine/pull/179),
[#178](https://github.com/diegoami/rt3engine/issues/178),
[owner decision on #173](https://github.com/diegoami/rt3engine/issues/173#issuecomment-7419096204).

## Findings

1. **Blocking. A successful Undo can swallow the first click of the
   next track draft.** In a synchronized core and session, I clicked
   A₁, V and B₀, applied the track order, called Undo and applied the
   undo order. The first click on B₀ after Undo, 200 ms after the
   previous click, left the tool idle. The next click snapped to
   station B. Undo clears the Track tool's draft and absorption flag
   while retaining the recogniser's prior click. The recogniser
   delivers the new click as `Click{2}`, which tries to commit the now
   absent draft. This breaks #178's post-undo snapping requirement
   through the normal Ctrl+Z host binding. Reset the recogniser on a
   successful Undo and exercise the next click in the same tool,
   inside the double-click window. The existing test changes tools
   and waits past that window, so it masks the defect.
   (`crates/client-core/src/lib.rs:234`,
   `crates/client-core/src/track.rs:62`,
   `crates/client-core/src/track.rs:97`,
   `crates/client-core/tests/train_tool.rs:395`.)

2. **Blocking. S10 offers invalid next stops after Undo removes the
   first stop's chain.** I built A–B, picked train 0 and chose A as the
   first stop. Undo from Train succeeded and the session removed A–B.
   The draft kept A and S10 offered both saved-chain stations, 5 and 6.
   Choosing 5 produced `StopNotOnChain { station: 0 }` at Dispatch.
   The filter treats an unresolved first stop as an empty selection.
   #178 requires the next-stop list to narrow once a first stop is
   chosen. While the invalid first stop remains in the draft, there
   is no eligible next stop. Distinguish a missing first stop from a
   first stop that has lost its chain and test the Undo sequence.
   (`crates/client-core/src/train.rs:119`,
   `crates/client-core/src/lib.rs:234`,
   `docs/evidence/client-core-v1.md:152`.)

3. **Non-blocking. The host contract needs to state when the two
   track networks agree.** The evidence says snapping agrees after
   Undo and that the session still judges orders from a core that
   starts with a shorter history. With a fresh core over a session
   that had already built A–B, I redrew A₁ → V → B₀. The core emitted
   the order and retained it locally, and `Session::apply` returned
   `Track(JoinMismatch { end: 0 })`. In a second probe the core and
   session both built A–B, then the session alone added an extension.
   Undo removed the extension in the session and A–B in the core.
   The core then snapped A₁ to the station while A–B remained in the
   session. Matching topology requires a fresh pair and the host
   applying each topology draft immediately, in order, as the sole
   writer of session topology. State that precondition in the API and
   evidence. Restoring a core against an existing session history
   belongs with the persistence work outside #178.
   (`docs/evidence/client-core-v1.md:165`,
   `docs/evidence/client-core-v1.md:172`,
   `crates/client-core/src/lib.rs:234`,
   `crates/client-core/src/track.rs:197`,
   `crates/client-core/src/track.rs:225`.)

4. **Non-blocking. The checked-in purchase tests only exercise a
   purchase from train 0.** All four new tests passed against a scratch
   client build that always picked train 1 after purchase. A second
   purchase through the same core and session failed in that build
   with `Some(1)` where `Some(2)` was expected. The reviewed revision
   passed the two-purchase probe. Add that assertion to pin the owner's
   next-id rule past the first purchase.
   (`crates/client-core/src/lib.rs:225`,
   `crates/client-core/tests/train_tool.rs:218`,
   `crates/client-core/tests/train_tool.rs:348`.)

## Verification

- **Session checks and refusal order.** On the same Session state,
  dispatch, purchase and undo accept or refuse exactly as the engine
  does. `check_schedule` and `apply` both call the same unchanged
  dispatch builder. It checks train identity, stop count, placement,
  chain agreement and repeated stops in that order. The extracted
  name check still checks the locomotive before the first bad car.
  Undo checks for an empty path stack before route use. Moving the
  network reconstruction after those checks preserves the accepted
  result and leaves refused orders unchanged. All three refusal paths
  return before session mutation and log append.
  (`crates/engine/src/session.rs:410`,
  `crates/engine/src/session.rs:623`,
  `crates/engine/src/session.rs:634`,
  `crates/engine/src/session.rs:722`,
  `crates/engine/src/session.rs:1107`.)
- **C2 and C5 order sequence.** The synthetic input sequence produced
  the build, buy and dispatch in order, with the session logging the
  names, train 1, stops A then B and dwell 5. The existing track-tool
  test pins the full path and joins. The bought train moved and replay
  matched the digest. Changing only the converted dwell to 0 failed
  the session log assertion. The existing client tests retain their
  assertions, adapting to the expanded order enum and wrapped track
  refusal. The saved-leg test still distinguishes an off-leg click
  that snaps and refuses from the session's acceptance of a free end
  at the raw coordinate. That distinction predates the changed
  refusal type.
  (`crates/client-core/tests/train_tool.rs:207`,
  `crates/client-core/tests/train_tool.rs:265`,
  `crates/client-core/tests/track_tool.rs:250`,
  `crates/client-core/tests/session_orders.rs:379`.)
- **Tool state and topology.** Picking clears the stops. The dwell
  starts at 5 and is retained across picks, successful dispatches and
  tool changes. A tool change clears the pick and stops. A refused
  dispatch retains the draft and records the engine enum. Successful
  dispatch returns to TrainPick. In a scratch sequence I removed an
  incorrect stop, dispatched with dwell 17 after the second purchase,
  and undid an extension off A–B. Both networks retained A–B, and the
  next click on B found its re-exposed committed end. The next undo
  was refused with `TrainOnTrack { train: 2 }`, retaining the core's
  live draft and the session's state text. Undo is exposed from each
  tool and the host owns the Ctrl+Z mapping. The evidence's engine
  check references and wiring updates agree with the code. Findings
  1–3 cover the gaps in the client evidence.
  (`crates/client-core/src/lib.rs:133`,
  `crates/client-core/src/lib.rs:167`,
  `crates/client-core/src/lib.rs:186`,
  `crates/client-core/src/train.rs:66`,
  `crates/client-core/src/train.rs:92`,
  `docs/evidence/client-core-v1.md:161`.)
- **Gates.** Formatting, diff whitespace and workspace Clippy passed.
  All 145 tests and doctests from `cargo test --locked -p client-core -p engine`
  passed with `RT3_HOME` and `RT3_TRACK_SAVE` set, using a private Cargo
  target. The normal dependency tree was `client-core → engine → rt3-kit`,
  with no graphics or window crate. The installation and save were
  read-only. GitHub's `check` passed on the verified SHA.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47407064789/job/145300348148).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
