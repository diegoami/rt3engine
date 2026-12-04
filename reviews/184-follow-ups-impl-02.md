# PR #184 implementation review, round 2

Revision covered is `e166fa7d59b8553e7fb8f67581ab7a6b55490b07` on
`follow-ups/177-180-183`. Both `gh pr view 184 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `4b9af8fc12a3a7140ad00dbdcdfc5603c1ef55fb`. The pull request and
`git diff --name-only 4b9af8fc12a3a7140ad00dbdcdfc5603c1ef55fb..HEAD`
returned the same seven paths.

- `crates/client-core/src/lib.rs`
- `crates/client-core/tests/train_tool.rs`
- `crates/rt3ctl/tests/sim_session.rs`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/session-checkpoint-v1.md`
- `docs/evidence/track-orders-v1.md`
- `reviews/184-follow-ups-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified all three closing references, read the issues
and their originating reviews, and checked the round 1 fixes at this head.
[PR #184](https://github.com/diegoami/rt3engine/pull/184),
[#177](https://github.com/diegoami/rt3engine/issues/177),
[#180](https://github.com/diegoami/rt3engine/issues/180),
[#183](https://github.com/diegoami/rt3engine/issues/183).

## Findings

1. **Non-blocking. The two-build test can miss a spur left in the core
   after a successful undo.** Both fresh clicks probe the A end of A–B,
   which remains a live end even if the core retains the spur at B. I
   changed the core to keep its old network whenever the rebuilt network
   still contained a path. The current test passed. A scratch assertion
   that a fresh click on the spur's former endpoint yields `End::Free`
   passed on the head and saw `CommittedEnd { path: 1, end: 1 }` under the
   mutation. This gap concerns successful-undo removal of the second
   path. The requested refused-undo state checks and the regression for
   losing the first path both work.
   (`crates/client-core/tests/train_tool.rs:547`,
   `crates/client-core/tests/train_tool.rs:560`,
   `crates/client-core/tests/train_tool.rs:570`,
   `docs/evidence/client-core-v1.md:270`,
   `crates/client-core/src/track.rs:55`.)
2. **Non-blocking. The snapping introductions omit the range limit on
   interior candidates.** Both now describe competition correctly.
   “The nearest wins” also needs “within the snap radius.” The core
   filters both lists by that radius and uses a free end when neither
   list has a candidate in range. The existing Close-zoom regression
   commits a free end 30 units beside the saved leg. The refusal
   example in the message-area paragraph would be more precise if it
   identified the one-unit click as the Close-zoom fixture example.
   (`docs/evidence/client-core-v1.md:18`,
   `docs/evidence/client-core-v1.md:147`,
   `docs/evidence/track-orders-v1.md:22`,
   `crates/client-core/src/track.rs:223`,
   `crates/client-core/tests/session_orders.rs:379`,
   `crates/client-core/tests/session_orders.rs:412`.)

## Round 1 findings

1. **Fixed.** The test commits A–B and a spur joined to B's committed
   end, then applies the successful undo to the session before dispatch
   on A–B. A draft near A joins the surviving committed end before and
   after the `TrainOnTrack` refusal. Making the accepted undo discard
   the core's entire network failed at the first snap assertion.
   Moving only the network pop ahead of the refusal check failed at the
   final snap assertion.
   (`crates/client-core/tests/train_tool.rs:546`,
   `crates/client-core/tests/train_tool.rs:577`,
   `crates/client-core/tests/train_tool.rs:595`.)
2. **Fixed.** The click 200 ms after the draft starts must return
   `None` and preserve the draft. Moving just the recogniser reset
   above the check failed because that click returned
   `Some(Refused(TooShort { length: 0.0 }))`. Moving the cancellation,
   reset and pop together, or moving only cancellation, failed at the
   draft assertion. The head passed.
   (`crates/client-core/tests/train_tool.rs:581`,
   `crates/client-core/tests/train_tool.rs:590`,
   `crates/client-core/src/lib.rs:252`.)
3. **Fixed.** The evidence says the coordinate uses the serializer's
   exact text. In a scratch CLI probe, `[1e21,2.0]` was rejected
   before any files appeared and the diagnostic gave `[1e+21,2.0]`.
   With that spelling, and with `-0.0`, parsing proceeded to checkpoint
   lookup.
   (`docs/evidence/session-checkpoint-v1.md:106`,
   `crates/rt3ctl/src/session_cmd.rs:822`.)

## Verification

- **#177, met.** Both introductions make a saved leg compete with other
  interior candidates after legal targets have been considered. The
  core searches the legal list first, then the interior list, which
  includes projections onto saved legs and committed segments. A Close-zoom
  scratch probe one unit from the saved-leg midpoint returned
  `JunctionUnsupported` with `Contact::Path` when a committed segment was
  nearer. Finding 2 records the remaining range wording.
  (`docs/evidence/client-core-v1.md:16`,
  `docs/evidence/track-orders-v1.md:22`,
  `crates/client-core/src/track.rs:223`,
  `crates/engine/src/track.rs:346`.)
- **#180, met.** The original five-tick sequence is intact. The separate
  dwell test sets 17, keeps it through a refused dispatch, then inspects
  the accepted order in the session's log. Forcing the setter to keep
  five and resetting dwell only on refusal each failed at the dwell
  assertion. Hard-coding five on the emitted order failed at the log
  assertion. The refused-undo mutations failed as described above.
  The Undo wording conditions parity on the host keeping both networks
  in step and accurately describes the refusal's early return. The
  `Session` implementation supplies the Dispatch and Undo checks, and
  Buy shares the engine purchase check. Track wraps the gesture's
  refusal and an emitted order clears the message.
  (`crates/client-core/tests/train_tool.rs:235`,
  `crates/client-core/tests/train_tool.rs:515`,
  `crates/client-core/src/lib.rs:124`,
  `crates/client-core/src/lib.rs:233`,
  `crates/client-core/src/lib.rs:244`,
  `crates/client-core/src/lib.rs:263`,
  `crates/client-core/src/lib.rs:302`,
  `crates/client-core/src/train.rs:34`,
  `crates/engine/src/session.rs:1142`,
  `docs/evidence/client-core-v1.md:142`,
  `docs/evidence/client-core-v1.md:172`.)
- **#183, met.** The fixture exercises an empty path and an empty
  locomotive name. Each case checks failure status, the diagnostic
  and both files' bytes. The Track case compares against the engine
  reason and the Buy case pins `BadLocomotiveName`. Swapping the two
  names failed at the empty path, which came back as `BuyRefused`.
  Changing only the Buy reason failed the reason assertion.
  The canonical spelling is correct and the checks section correctly
  attributes payload and join duplicates to the integration test and
  the top-level duplicate to the unit test.
  (`crates/rt3ctl/tests/sim_session.rs:157`,
  `crates/rt3ctl/tests/sim_session.rs:1572`,
  `crates/rt3ctl/tests/sim_session.rs:1675`,
  `crates/rt3ctl/src/session_cmd.rs:1854`,
  `docs/evidence/session-checkpoint-v1.md:106`,
  `docs/evidence/session-checkpoint-v1.md:370`.)
- **Scope and gates.** The production Rust diff changes doc comments
  only. Formatting, workspace Clippy, diff whitespace and fixture-free
  `make test` passed (323 tests reported passing, zero failures, and
  the evidence skip regression passed). With `RT3_HOME` and
  `RT3_TRACK_SAVE` set, the install-backed evidence check and the changed
  CLI fixture test passed. The malformed-argument integration test
  passed. The fixture-backed run was targeted so it would not run tests
  that copy the original save. All mutations used scratch sources and
  Cargo used private targets under this worktree's `target/`. GitHub's
  `check` passed at the verified SHA.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47425362020).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #184 (merge `5b38507`) on this clean round, at head `f5a2441`
(the round 1 fixes plus this review), closing #177, #180 and #183. CI
`check` passed on the head. At the fix commit, with RT3_HOME and
RT3_TRACK_SAVE set and a private target directory, `make fmt`, `make
clippy` and `make test` exited 0: 323 passed, 0 failed. Findings 1–2 of
this round are #185.

— Claude Opus 5.5 (claude-opus-5-5), implementer
