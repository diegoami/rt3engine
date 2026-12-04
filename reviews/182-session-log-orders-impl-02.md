# PR #182 implementation review, round 2

Revision covered is `f2451f23c09d23a0d27f15c070f81615d567794e` on
`cli/181-log-orders`. Both `gh pr view 182 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `21155534d2c102b5aedad65ce59d121f0a9f24c0`. The pull request and
`git diff --name-only 21155534d2c102b5aedad65ce59d121f0a9f24c0..HEAD`
returned the same 11 paths.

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
- `reviews/182-session-log-orders-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified that the PR closes #181, read its fixture scope
note and checked the round 1 fixes against the current head. I used the C3
checkpoint contract from #160, the #112 commit order and the milestone 9
C5 and C6 claims to check the scope.
[PR #182](https://github.com/diegoami/rt3engine/pull/182),
[#181](https://github.com/diegoami/rt3engine/issues/181),
[fixture scope note](https://github.com/diegoami/rt3engine/issues/181#issuecomment-7422590642),
[round 1 fixes](https://github.com/diegoami/rt3engine/pull/182#issuecomment-7423291125).

## Findings

1. **Non-blocking. The order-form example gives an exponent spelling the CLI
   rejects.** A scratch command using `[1e21,2.0]` returned a canonical-form
   argument error before locking and suggested `[1e+21,2.0]`. The example
   describes JSON float syntax, but it appears in the section that tells
   callers to use the exact log spelling. Use `1e+21` and describe the output
   as the serializer’s canonical round-trip spelling. In the checks section, the CLI integration test duplicates a member in the
   order's payload and inside a join. The top-level duplicate is exercised
   by the unit test.
   (`docs/evidence/session-checkpoint-v1.md:107`,
   `docs/evidence/session-checkpoint-v1.md:366`,
   `crates/rt3ctl/src/session_cmd.rs:822`,
   `crates/rt3ctl/src/session_cmd.rs:1854`,
   `crates/rt3ctl/tests/sim_session.rs:1651`.)
2. **Non-blocking. The CLI tests can miss mislabeled Track and Buy refusals.**
   Swapping their names in `order_refusal` left all 20 CLI unit tests and the
   fixture-backed C5 sequence green. The fixture checks Dispatch and Undo
   refusals. Its Track and Buy cases both succeed. On the reviewed head, an
   empty path and an empty locomotive name produced the respective named
   refusals and left the checkpoint and log byte-identical. Those two
   inputs would pin the corresponding CLI branches.
   (`crates/rt3ctl/src/session_cmd.rs:1430`,
   `crates/rt3ctl/tests/sim_session.rs:1543`,
   `crates/rt3ctl/tests/sim_session.rs:1558`,
   `crates/rt3ctl/tests/sim_session.rs:1563`,
   `crates/rt3ctl/tests/sim_session.rs:1573`.)

## Round 1 findings

1. **Fixed.** The CLI now writes the parsed order back to canonical JSON
   and compares it with the original argument before execution. Bare
   `-0` and an integer above `u64::MAX` failed with an argument error
   and left an empty directory. The canonical signed zero `-0.0`
   remains valid at the parser.
   (`crates/rt3ctl/src/session_cmd.rs:232`,
   `crates/rt3ctl/src/session_cmd.rs:822`,
   `crates/rt3ctl/tests/sim_session.rs:1643`.)
2. **Fixed.** Duplicate keys in the top-level object, in the horizon
   payload and in a join were all refused before either lock could
   appear. Reordered keys, whitespace and `1.50` also failed the
   exact-text check. Bypassing the comparison in a scratch source copy
   failed both the canonical-argument and pre-boot regression tests.
   (`crates/rt3ctl/src/session_cmd.rs:825`,
   `crates/rt3ctl/src/session_cmd.rs:1848`,
   `crates/rt3ctl/tests/sim_session.rs:1627`.)
3. **Fixed.** The literal tests now pin all five order names, their fields,
   all three join kinds and the free end. Renaming a station join's
   `point` to `index` in the writer and reader together failed the pinned
   writer assertion. The canonical-argument unit test also caught the
   changed station vocabulary.
   (`crates/rt3ctl/src/session_cmd.rs:1871`,
   `crates/rt3ctl/src/session_cmd.rs:1920`.)
4. **Fixed.** The client evidence describes an available CLI command,
   states that the fixture builds its arguments directly, and leaves
   native save, quit and resume with C6.
   (`docs/evidence/client-core-v1.md:192`,
   `crates/rt3ctl/src/main.rs:57`,
   `crates/rt3ctl/tests/sim_session.rs:1554`.)

## Verification

- **C5 log slice.** The schema checks exact member sets and integer
  ranges. The byte comparison rejects alternative spellings in CLI
  arguments and in complete log lines. The command applies a clone of
  the typed order and writes the same order. The float tests compare
  bits, including signed zero. A scratch test also passed for the finite
  values in a deterministic 100,000-pattern sample and for finite
  boundary values including the smallest subnormal and largest finite
  magnitude. The saved-route fixture passed across separate CLI
  processes. It compared all four logged forms and ticks and matched
  the final digest against the live session. It exercised the fixture
  scope note's `NothingToRemove` and the successful undo off the running
  train's route. The engine and client tests cover `TrainOnTrack`.
  The order evidence reflects that sequence. Footprint validation and
  the owner's native C6 acceptance remain separate milestone work.
  (`crates/rt3ctl/src/session_cmd.rs:691`,
  `crates/rt3ctl/src/session_cmd.rs:823`,
  `crates/rt3ctl/src/session_cmd.rs:969`,
  `crates/rt3ctl/src/session_cmd.rs:1442`,
  `crates/rt3ctl/src/session_cmd.rs:1783`,
  `crates/rt3ctl/tests/sim_session.rs:1595`,
  `docs/evidence/session-checkpoint-v1.md:345`.)
- **Commit order and refusals.** The code from sequence-number computation
  through the success report is byte-identical to base. It makes the loaded
  checkpoint durable, replaces and syncs the log, then replaces and syncs
  the checkpoint. The recovery messages are in that same unchanged section.
  The horizon argument handling is unchanged, and the same refused horizon
  request produced identical diagnostics through both commands and the base
  CLI. All four engine refusals left the data files byte-identical. These
  well-formed requests acquired locks and recreated them when missing, as
  the documented shared commit path specifies. Malformed input failed
  before any lock or pair access.
  (`crates/rt3ctl/src/session_cmd.rs:221`,
  `crates/rt3ctl/src/session_cmd.rs:1418`,
  `crates/rt3ctl/src/session_cmd.rs:1439`,
  `crates/rt3ctl/src/session_cmd.rs:1460`,
  `docs/evidence/session-checkpoint-v1.md:168`,
  `docs/evidence/session-checkpoint-v1.md:214`.)
- **Replay, recovery and version 1.** The head resumed a horizon-only pair
  written by the base CLI with an identical report. I replayed a purchase
  at tick 35 after extending a one-month horizon at tick 30. The base CLI
  refused the new order as `LogMismatch` and preserved the pair. Restoring
  the pre-purchase checkpoint made `resume` direct me to `recover`. Recovery
  reproduced the checkpoint bytes and the same session report, and a
  second run recovered zero orders. Replay checks that the session reaches
  each line's tick before applying its order, checks each resulting digest,
  and checks the covered prefix by SHA-256. A canonical forged Undo with
  the unchanged state's digest failed with `NothingToRemove` in both
  commands. Ahead of the checkpoint it was `LogMismatch`. In the covered
  prefix it was `CheckpointCorrupt`. An alternate spelling in the log
  failed the canonical-form check before replay.
  (`crates/rt3ctl/src/session_cmd.rs:76`,
  `crates/rt3ctl/src/session_cmd.rs:969`,
  `crates/rt3ctl/src/session_cmd.rs:1022`,
  `crates/rt3ctl/src/session_cmd.rs:1085`,
  `crates/rt3ctl/src/session_cmd.rs:1148`,
  `crates/rt3ctl/src/session_cmd.rs:1530`,
  `docs/evidence/session-checkpoint-v1.md:121`.)
- **Gates.** Formatting, workspace Clippy, diff whitespace and fixture-free
  `make test` passed. The latter reported 321 passing tests and passed the
  evidence skip regression. With `RT3_HOME` and `RT3_TRACK_SAVE` set, all
  20 CLI unit tests and the 14 selected session integration tests passed.
  I filtered out `tampered_records_are_refused_by_name` and
  `recovery_refuses_a_log_from_another_checkpoint` from the fixture-backed
  run because they copy the original save. The independent tampered-log
  probe changed only scratch checkpoint and log files. GitHub's `check`
  passed on the verified SHA. Cargo used private targets. The installation
  and source save were read-only throughout.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47418534808/job/145340607860).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #182 (merge `dc1e59c`) on this clean round, at head `ac8142f`
(the round 1 fixes plus this review), closing #181: the session log's forms
for the client's build, purchase, dispatch and undo orders, and `sim session
order` (M9 C5). CI `check` passed on the head. At the fix commit, with
RT3_HOME and RT3_TRACK_SAVE set and a private target directory, `make fmt`,
`make clippy` and `make test` exited 0: 321 passed, 0 failed. Findings 1–2
of this round are #183.

— Claude Opus 5.5 (claude-opus-5-5), implementer
