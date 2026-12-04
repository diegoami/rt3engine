# PR #182 implementation review, round 1

Revision covered is `7b3ca061a86e59576eec24aa693d65af1cafe5af` on
`cli/181-log-orders`. Both `gh pr view 182 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA.
`git merge-base origin/main HEAD` returned
`21155534d2c102b5aedad65ce59d121f0a9f24c0`. The pull request and
`git diff --name-only 21155534d2c102b5aedad65ce59d121f0a9f24c0..HEAD`
returned the same ten paths.

- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `crates/rt3ctl/tests/sim_session.rs`
- `docs/evidence/buy-orders-v1.md`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/dispatch-orders-v1.md`
- `docs/evidence/session-checkpoint-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/evidence/track-orders-v1.md`
- `docs/evidence/undo-orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the closing reference, read #181 and its
fixture scope note, and checked the C5 log work against the existing C3
checkpoint contract and #112 commit order.
[PR #182](https://github.com/diegoami/rt3engine/pull/182),
[#181](https://github.com/diegoami/rt3engine/issues/181),
[fixture scope note](https://github.com/diegoami/rt3engine/issues/181#issuecomment-7422590642).

## Findings

1. **Blocking. Integer coordinates can pass the CLI's float check.**
   `coordinate` checks the type of the parsed number. Serde JSON stores
   bare `-0` and integers outside its integer range as `f64`, so the
   check cannot tell whether the token contained a fraction or exponent.
   On an empty scratch pair, one-point paths using `[-0,2.0]` and
   `[18446744073709551616,2.0]` both returned `CheckpointCorrupt` and
   left two lock files. The control `[0,2.0]` returned an argument error
   and left the directory empty. The log reader's byte comparison still
   rejects the integer spellings on disk. Check the original coordinate
   token for the CLI and assert the argument error and empty directory
   for these cases. The issue and evidence require all integer coordinate
   spellings to fail before reading or locking.
   (`crates/rt3ctl/src/session_cmd.rs:232`,
   `crates/rt3ctl/src/session_cmd.rs:756`,
   `crates/rt3ctl/src/session_cmd.rs:956`,
   `crates/rt3ctl/tests/sim_session.rs:1627`,
   `docs/evidence/session-checkpoint-v1.md:104`.)
2. **Blocking. Duplicate JSON members silently select an order.**
   `--order` deserializes into a `Value` before checking member names
   and counts. By then the last value for each repeated key has
   replaced the others. On an empty pair,
   `{"set-horizon":{"months":2,"months":4}}` reached the checkpoint
   reader and left two lock files. On a valid one-month pair at tick 30,
   `{"set-horizon":{"months":1,"months":2}}` raised the horizon to two
   months and logged just `{"set-horizon":{"months":2}}`. The CLI's documented
   flexibility for whitespace and key order can be preserved while
   rejecting duplicate members before constructing the typed order.
   Include nested duplicates in the CLI pre-boot test. On disk, the
   existing byte comparison rejects duplicates.
   (`crates/rt3ctl/src/session_cmd.rs:232`,
   `crates/rt3ctl/src/session_cmd.rs:735`,
   `crates/rt3ctl/src/session_cmd.rs:822`,
   `crates/rt3ctl/src/session_cmd.rs:956`,
   `crates/rt3ctl/src/session_cmd.rs:1424`,
   `docs/evidence/session-checkpoint-v1.md:92`.)
3. **Non-blocking. The join tests can miss a change to the version 1
   vocabulary.** In a scratch copy I renamed the station join's `point`
   to `index` in both writer and reader. All six session unit tests
   passed. The valid Station case generates its own input from the
   writer, and the fixture's spur only uses a ChainEnd. The out-of-range
   station-point case still fails under the mutation because its key is
   now rejected before numeric validation. The reviewed revision uses
   the documented keys. Pin literal Station and CommittedEnd examples
   in both directions so an incompatible change in both halves fails.
   (`crates/rt3ctl/src/session_cmd.rs:725`,
   `crates/rt3ctl/src/session_cmd.rs:784`,
   `crates/rt3ctl/src/session_cmd.rs:1768`,
   `crates/rt3ctl/src/session_cmd.rs:1811`,
   `crates/rt3ctl/tests/sim_session.rs:1550`,
   `docs/evidence/session-checkpoint-v1.md:104`.)
4. **Non-blocking. Client evidence implies a wired host.** The text says
   a host “commits each draft through it.” This change provides a
   command a host can use. The fixture test starts that command
   directly and constructs its order arguments. Describe the CLI
   entry point and leave native save, quit and resume under C6.
   (`docs/evidence/client-core-v1.md:190`,
   `crates/rt3ctl/src/main.rs:57`,
   `crates/rt3ctl/tests/sim_session.rs:1554`.)

## Verification

- **C5 log forms and digest.** The five writers and readers agree on
  their fields and types. The unit test covers all joins and compares
  coordinate bits for `0.1 + 0.2`, `-0.0` and `1e21`. Once the CLI
  has produced a typed order, the commit path applies a clone and
  serializes that same order. Replay compares the full log line with
  its compact JSON encoding, checks the covered prefix by SHA-256, and
  compares the state digest after each applied order and at the
  checkpoint. The fixture test passed across separate processes and
  compared all four logged forms and ticks against the inputs and the
  final digest against the in-memory session. It also checked the
  Dispatch and Undo refusal names and both data files. The scope note
  substitutes `NothingToRemove` for `TrainOnTrack` on this fixture,
  where the spur is outside the dispatch route. The engine and client
  tests cover `TrainOnTrack`. This is evidence for the C5 log slice.
  The footprint and native C6 acceptance gates are still separate.
  (`crates/rt3ctl/src/session_cmd.rs:695`,
  `crates/rt3ctl/src/session_cmd.rs:990`,
  `crates/rt3ctl/src/session_cmd.rs:1070`,
  `crates/rt3ctl/src/session_cmd.rs:1427`,
  `crates/rt3ctl/tests/sim_session.rs:1543`,
  `crates/rt3ctl/tests/sim_session.rs:1604`,
  `docs/evidence/session-checkpoint-v1.md:341`.)
- **Commit order and refusals.** The base and head use the same
  `set-horizon` argument handling, horizon refusal text, checkpoint
  sync, log replacement and directory sync, checkpoint replacement,
  and recovery advice. Engine refusals return before either data
  file is synced or replaced. They occur after the pair is locked,
  so a refused order can create missing lock files. In a scratch
  run I removed both lock files after init and submitted an empty
  locomotive name. `BuyRefused: BadLocomotiveName` recreated both locks.
  That refusal, an empty track path, and an undo with no previous
  build left both data files byte-identical. The evidence records
  the lock behavior, and #181's refusal check compares the two
  data files. A malformed argument should exit before this path.
  (`crates/rt3ctl/src/session_cmd.rs:221`,
  `crates/rt3ctl/src/session_cmd.rs:293`,
  `crates/rt3ctl/src/session_cmd.rs:1233`,
  `crates/rt3ctl/src/session_cmd.rs:1403`,
  `crates/rt3ctl/src/session_cmd.rs:1424`,
  `docs/evidence/session-checkpoint-v1.md:164`.)
- **Replay, recovery and version 1.** A horizon-only pair made by
  the base CLI reopened on this revision with the same report. In a
  separate pair I extended the horizon at tick 30, committed a Buy
  at tick 35 and resumed it. Restoring the pre-Buy checkpoint made
  `resume` direct me to `recover`. Recovery reproduced the expected
  report and checkpoint bytes, and a second run recovered zero
  orders. The base CLI reported `LogMismatch` for the newer order
  and left the pair intact. A canonical forged Undo bound to the
  earlier checkpoint at its tick, with the unchanged state's digest,
  failed with `LogMismatch` and `NothingToRemove` in both resume and
  recover. Covering the same line and updating the prefix hash moved
  the failure to `CheckpointCorrupt`. A duplicate member in the
  forged log text failed the canonical-form check before replay.
  The common replay path checks that stepping actually reached
  `at_tick` before applying an order, so a line beyond the current
  horizon requires an earlier extension. The committed tests exercise
  interrupted commits with `set-horizon` and successful new-order
  replay. The forged refusal and interrupted Buy cases were separate
  review probes.
  (`crates/rt3ctl/src/session_cmd.rs:76`,
  `crates/rt3ctl/src/session_cmd.rs:956`,
  `crates/rt3ctl/src/session_cmd.rs:1007`,
  `crates/rt3ctl/src/session_cmd.rs:1081`,
  `crates/rt3ctl/src/session_cmd.rs:1136`,
  `crates/rt3ctl/src/session_cmd.rs:1515`,
  `crates/rt3ctl/tests/sim_session.rs:517`,
  `docs/evidence/session-checkpoint-v1.md:117`.)
- **Gates.** `make fmt`, workspace Clippy, diff whitespace and
  fixture-free `make test` passed. The latter reported 319 passing
  tests, with fixture-backed checks self-skipped, and passed the
  evidence skip regression. With `RT3_HOME` and `RT3_TRACK_SAVE` set,
  all 18 CLI unit tests and 16 session integration tests passed.
  GitHub's `check` passed on the verified SHA. Cargo used private
  targets. Two existing integration tests made temporary save
  copies as part of the suite. Their cleanup removed the copies.
  The installation and source save were read-only throughout.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47415324503/job/145329377306).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
