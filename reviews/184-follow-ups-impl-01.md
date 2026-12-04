# PR #184 implementation review, round 1

Revision covered is `bee687f2df5f5f2b2a200a88812ca1ed91ffa05a` on
`follow-ups/177-180-183`. Both `gh pr view 184 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `4b9af8fc12a3a7140ad00dbdcdfc5603c1ef55fb`. The pull request and
`git diff --name-only 4b9af8fc12a3a7140ad00dbdcdfc5603c1ef55fb..HEAD`
returned the same six paths.

- `crates/client-core/src/lib.rs`
- `crates/client-core/tests/train_tool.rs`
- `crates/rt3ctl/tests/sim_session.rs`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/session-checkpoint-v1.md`
- `docs/evidence/track-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified all three closing references and read the issues
and their originating round 2 reviews.
[PR #184](https://github.com/diegoami/rt3engine/pull/184),
[#177](https://github.com/diegoami/rt3engine/issues/177),
[#180](https://github.com/diegoami/rt3engine/issues/180),
[#183](https://github.com/diegoami/rt3engine/issues/183).

## Findings

1. **Blocking. The refused-Undo test omits the two-build sequence required
   by #180.** The new test builds A–B once and goes directly to dispatch and
   the refused Undo. It therefore checks a network that has never been
   rebuilt by a successful Undo. Changing the core to discard its entire
   local network on a successful Undo left all eight Train-tool tests green.
   In a scratch copy I added a spur from the saved chain, applied its
   successful Undo to the session, then kept the existing dispatch and
   refused-Undo sequence. It passed on the reviewed code. The same mutation
   then returned A's station point where the test expected the surviving
   committed end. Use the two-build sequence and check that the surviving
   snap target is the same before and after the refused Undo.
   (`crates/client-core/tests/train_tool.rs:538`,
   `crates/client-core/tests/train_tool.rs:554`,
   `crates/client-core/src/lib.rs:252`,
   `crates/client-core/src/track.rs:55`.)
2. **Blocking. The refused-Undo test can pass when the recogniser is
   reset.** Moving only the recogniser reset above the refusal check left
   the new test green. In the unmodified code the second click pairs with
   the first and returns `None` because the draft has just one point. With
   the reset it acts as a single click and returns
   `Some(Refused(TooShort { length: 0.0 }))`. Both paths preserve the draft,
   and the test discards the differing result. Asserting that the click
   returns `None` passed on the head and failed with the reset.
   That assertion would support the evidence's claim that the click still
   pairs.
   (`crates/client-core/tests/train_tool.rs:567`,
   `docs/evidence/client-core-v1.md:270`,
   `crates/client-core/src/lib.rs:253`,
   `crates/client-core/src/track.rs:97`,
   `crates/client-core/src/track.rs:170`.)
3. **Non-blocking. “Shortest text” overstates the coordinate rule.**
   The paragraph's own counterexample, `1e21`, is a shorter float
   spelling that reads back to the same value as `1e+21`. The CLI
   rejects it because it compares against the serializer's exact output.
   The canonical example and usage advice are correct. Describe the
   serializer's round-trip spelling without promising minimum text length.
   (`docs/evidence/session-checkpoint-v1.md:106`,
   `crates/rt3ctl/src/session_cmd.rs:822`.)

## Verification

- **#177, met.** Both introductions make a saved leg an interior candidate.
  The core checks legal targets inside the radius first, then picks the
  nearest interior candidate inside the radius. The engine includes both
  saved-leg projections and committed path segments. At Close zoom, a
  scratch probe one unit from a saved-leg midpoint returned
  `JunctionUnsupported` with `Contact::Path` when the committed path was
  nearer.
  (`docs/evidence/client-core-v1.md:16`,
  `docs/evidence/track-orders-v1.md:21`,
  `crates/client-core/src/track.rs:223`,
  `crates/engine/src/track.rs:346`.)
- **#180, partly met.** The five-tick sequence is unchanged. The new
  test keeps dwell 17 through refusal and checks the actual accepted
  order in the session's log. Forcing the setter to keep five and resetting
  dwell to five only on dispatch refusal each failed at the dwell
  assertion. Moving draft cancellation, the recogniser reset and the local
  network pop together before the Undo check failed at the draft
  assertion. Moving only the pop failed at the fresh snap target. Findings
  1 and 2 cover the gaps that remain.
  (`crates/client-core/tests/train_tool.rs:207`,
  `crates/client-core/tests/train_tool.rs:517`,
  `crates/client-core/tests/train_tool.rs:565`,
  `crates/client-core/tests/train_tool.rs:575`.)
- **#180 wording, met.** Undo keeps the core's local network aligned with
  the session's when the host starts them together and applies the core's orders in order as the
  sole track writer. The refusal returns before any track or recogniser
  change. Dispatch and Undo forward to the session checks, and Buy calls
  the shared purchase check. Track wraps the gesture's outcome, and the
  saved-leg test shows the core refusing the snapped click while the
  session accepts the raw point as a free end. Emitting an order clears the
  message.
  (`crates/client-core/src/lib.rs:77`,
  `crates/client-core/src/lib.rs:124`,
  `crates/client-core/src/lib.rs:201`,
  `crates/client-core/src/lib.rs:233`,
  `crates/client-core/src/lib.rs:244`,
  `crates/client-core/src/lib.rs:263`,
  `crates/client-core/src/lib.rs:302`,
  `crates/client-core/src/train.rs:34`,
  `crates/client-core/tests/session_orders.rs:379`,
  `docs/evidence/client-core-v1.md:142`,
  `docs/evidence/client-core-v1.md:172`.)
- **#183, met.** The fixture exercises an empty path and an empty
  locomotive name. Each call checks the exit status, diagnostic name and
  both files' bytes. The Track check also compares the engine's reason
  and the Buy check pins `BadLocomotiveName`. Swapping the two names
  failed at `TrackRefused`, which was reported as `BuyRefused`. Replacing
  only the Buy reason failed the reason assertion. Appending a newline
  to the log on Buy refusal failed the byte comparison.
  The CLI rejected `[1e21,2.0]` and printed `[1e+21,2.0]` as the
  canonical spelling. The latter and `-0.0` passed argument validation
  and proceeded to checkpoint lookup. The integration cases repeat a
  member in a payload and in a join. The unit test covers the top-level
  duplicate. Finding 3 covers the remaining wording imprecision.
  (`crates/rt3ctl/tests/sim_session.rs:157`,
  `crates/rt3ctl/tests/sim_session.rs:1572`,
  `crates/rt3ctl/tests/sim_session.rs:1675`,
  `crates/rt3ctl/src/session_cmd.rs:825`,
  `crates/rt3ctl/src/session_cmd.rs:1854`,
  `docs/evidence/session-checkpoint-v1.md:106`,
  `docs/evidence/session-checkpoint-v1.md:369`.)
- **Scope and gates.** The only production Rust diff is in doc comments,
  so runtime behaviour is unchanged. Formatting, workspace Clippy, diff
  whitespace, the fixture-free workspace tests and the evidence skip
  regression passed. The evidence check and the changed CLI fixture test
  passed with both install inputs set. The client/session suite and the
  malformed-argument integration test also passed.
  GitHub's `check` passed at the verified SHA. Cargo used private targets
  and all mutations were in scratch copies. The installation and save
  were read-only throughout.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47422500037/job/145354401324).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
