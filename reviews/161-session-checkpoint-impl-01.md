# PR #161 implementation review, round 1

Revision covered is `688a1ff1c796b8d68fe188af62111fb0d63b417b` on
`cli/160-session-checkpoint`. Both `gh pr view 161 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `fd7c8e701a3248150c9f680dda34ac76d8d581bb`. The pull request
file list and `git diff --name-only fd7c8e701a3248150c9f680dda34ac76d8d581bb..HEAD`
returned the same nine paths.

- `crates/rt3ctl/src/boot_cmd.rs`
- `crates/rt3ctl/src/durable.rs`
- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `crates/rt3ctl/tests/sim_session.rs`
- `docs/evidence/README.md`
- `docs/evidence/session-checkpoint-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #161 lists #160 as a closing issue. I reviewed the CLI
slice against #160, milestone 9 claim C3, section 5 of the client design
and the #112 recovery contract. The client UI and additional client
orders are outside this slice. #147 is open and its issue body still
describes recording `at_tick` as proposed work.
[PR #161](https://github.com/diegoami/rt3engine/pull/161),
[issue #160](https://github.com/diegoami/rt3engine/issues/160),
[issue #112](https://github.com/diegoami/rt3engine/issues/112),
[issue #147](https://github.com/diegoami/rt3engine/issues/147).

## Findings

1. **Blocking. Recovery can adopt another session's log and overwrite a valid
   checkpoint.** I forked two file pairs from the same boot. A saved tick 30
   with zero orders. B saved tick 60, then successfully raised its horizon
   from two months to four. I placed B's log beside A's checkpoint. `recover`
   on A returned tick 60, month 2, one order, and `recovered: 1`. Its checkpoint
   now records B's order, even though A never submitted it. B's line was
   internally consistent, and A's empty prefix hash and tick-30 digest also
   matched. Those checks establish replayability, while the suffix carries no
   evidence connecting it to the checkpoint that authorized the append.
   A genuine `set-horizon` appends at the tick of the checkpoint it loaded.
   Recovery must distinguish a foreign suffix from an interrupted commit,
   including when an earlier directory sync failed.
   (`crates/rt3ctl/src/session_cmd.rs:572`,
   `crates/rt3ctl/src/session_cmd.rs:618`,
   `crates/rt3ctl/src/session_cmd.rs:691`,
   `crates/rt3ctl/src/session_cmd.rs:898`,
   `crates/rt3ctl/src/session_cmd.rs:985`.)

2. **Blocking. The recovery command drops the explicit installation path.**
   With `RT3_HOME` unset I supplied `--path` and injected a log-directory
   sync failure after the rename. The error told me to run a command that
   exited with `InstallMissing`. Supplying the same `--path` made recovery
   possible. The same formatter supplies the command for a lagging
   checkpoint and for init, step and checkpoint-write failures. Carry the
   explicit installation path through the recovery advice and exercise the
   advice with `RT3_HOME` unset. The old `sim recover` has no installation
   argument and its equivalent formatter output is unchanged.
   (`crates/rt3ctl/src/session_cmd.rs:710`,
   `crates/rt3ctl/src/session_cmd.rs:759`,
   `crates/rt3ctl/src/session_cmd.rs:769`,
   `crates/rt3ctl/src/session_cmd.rs:909`,
   `crates/rt3ctl/src/durable.rs:239`,
   `crates/rt3ctl/tests/sim_session.rs:381`.)

3. **Blocking. Duplicate JSON members bypass the format checks.** I
   inserted `"tick": 999, "tick": 60` in a real checkpoint. `resume`
   reported tick 60 and `step` saved tick 61, overwriting the ambiguous
   checkpoint. A log line with duplicate `seq` also resumed when its
   actual bytes matched the stored prefix hash. Both readers deserialize
   to `Value` before checking member names, so the last value silently
   replaces an earlier one at every object level, including the boot
   inputs and the order payload. Reject duplicate members before they
   collapse into a map. Also check the log digest's syntax before boot.
   A log with a one-character `state_sha256` reached boot and returned
   `BootFailed` with a matching-hash unsupported save. The malformed line
   should have been classified as `LogMismatch` first.
   (`crates/rt3ctl/src/session_cmd.rs:356`,
   `crates/rt3ctl/src/session_cmd.rs:380`,
   `crates/rt3ctl/src/session_cmd.rs:487`,
   `crates/rt3ctl/src/session_cmd.rs:525`,
   `crates/rt3ctl/src/session_cmd.rs:547`,
   `crates/rt3ctl/src/session_cmd.rs:1102`,
   `docs/evidence/session-checkpoint-v1.md:48`,
   `docs/evidence/session-checkpoint-v1.md:60`.)

4. **Blocking. Init can publish an unresumable save path.** On Unix I passed
   a UTF-8 symlink to a valid save with a non-UTF-8 byte in its real filename.
   Init succeeded and created both files. Immediate resume failed with
   `MapMismatch`. Canonicalization finds the correct file for boot, but
   the lossy conversion silently writes a different path in the checkpoint.
   Preserve a reversible path or refuse the input before publishing either
   file.
   (`crates/rt3ctl/src/session_cmd.rs:294`,
   `crates/rt3ctl/src/session_cmd.rs:432`,
   `crates/rt3ctl/src/session_cmd.rs:721`,
   `crates/rt3ctl/src/session_cmd.rs:799`.)

5. **Blocking. The checked-in tests omit the live timed-order comparison
   and the four independent digest perturbations.** The uninterrupted CLI
   reference uses a fixed horizon, and the timed-order comparison runs both
   branches through the persisted CLI path. The fixture-free engine replay
   test supplies a live timed-order reference for the engine, but does not
   exercise the CLI's separate replay implementation. I ran a single
   in-memory boot, stepped to tick 60, applied the raise to four months, and
   stepped 30 more ticks. It matched the stock CLI's separate-process run
   at tick 90, month 3 and digest
   `9a37e77ae9c12faf38059d0a07eb3933c07a909827e9d01a918698c699331ed4`.
   Make that comparison durable in the suite for #160.

   The engine goldens constrain the complete digest and the engine has
   an isolated AI-counter test at boot. I found no post-checkpoint
   test that changes economy, company, AI schedule and train movement
   independently and checks the session digest for each as C3 requires.
   A one-tick perturbation can pass on the tick field alone, so it cannot
   supply the other checks. The evidence document overstates the tests
   available for #160. (`crates/rt3ctl/tests/sim_session.rs:164`,
   `crates/rt3ctl/tests/sim_session.rs:192`,
   `crates/rt3ctl/tests/sim_session.rs:239`,
   `crates/rt3ctl/tests/sim_session.rs:260`,
   `crates/rt3ctl/tests/sim_session.rs:277`,
   `docs/evidence/session-checkpoint-v1.md:181`. Existing engine checks
   are in `crates/engine/tests/session.rs:214`,
   `crates/engine/tests/session.rs:319` and
   `crates/engine/src/session.rs:925`. The milestone check is in
   `docs/milestones.md:341`.)

6. **Non-blocking. The tamper tests can pass with covered-line digest
   verification disabled.** I disabled only the digest comparison for
   covered lines in a scratch copy. All six session integration tests
   still passed. Keeping the final checkpoint digest and engine state
   intact, I changed only a covered line's `state_sha256` and recomputed
   the checkpoint's raw prefix hash. The reviewed binary refused
   `CheckpointCorrupt` and the mutant resumed successfully. The checked-in
   mutations of covered lines leave the prefix hash stale, so they exercise
   that gate. The recovery tamper test independently exercises the suffix
   digest gate. Add the covered case to pin the additional check. The new
   `BootFailed` name also has no checked-in refusal assertion. A matching-hash
   unsupported save is sufficient to check it without the private fixture.
   (`crates/rt3ctl/src/session_cmd.rs:590`,
   `crates/rt3ctl/src/session_cmd.rs:633`,
   `crates/rt3ctl/src/session_cmd.rs:640`,
   `crates/rt3ctl/tests/sim_session.rs:411`,
   `crates/rt3ctl/tests/sim_session.rs:526`,
   `crates/rt3ctl/tests/sim_session.rs:607`.)

7. **Non-blocking. The evidence overstates refusal and write-failure
   guarantees.** A first `step` on malformed checkpoint bytes returned
   `CheckpointCorrupt` and left the pair byte-identical while creating two
   persistent lock sidecars. With the sidecars absent and directories
   read-only the same call failed at lock creation before it could name
   the checkpoint error. The byte-preservation contract for the pair
   holds for named refusals in these cases. Also, a step directory-sync
   failure left the new tick visible and recoverable. The old tick is
   preserved by a failure before rename. A valid ahead log leads to the
   documented recovery advice from step, set-horizon and resume. Init
   rejects existing targets separately. Describe those cases explicitly.
   The older digest evidence page also still says the CLI has no session
   log reader or writer.
   (`crates/rt3ctl/src/durable.rs:176`,
   `crates/rt3ctl/src/durable.rs:186`,
   `crates/rt3ctl/src/session_cmd.rs:789`,
   `crates/rt3ctl/src/session_cmd.rs:854`,
   `crates/rt3ctl/tests/sim_session.rs:146`,
   `docs/evidence/session-checkpoint-v1.md:96`,
   `docs/evidence/session-checkpoint-v1.md:104`,
   `docs/evidence/session-checkpoint-v1.md:114`.)

## Verification

- Compared with `origin/main`. The 13 moved write, sync, lock, path and
  quoting helper bodies are identical after normalizing visibility. The
  separate digest helper produces the same lower-case hex and the
  parameterized formatter produces the original order recovery string.
  `sim_orders.rs` differs by one doc comment. For `sim boot`, the parser
  still receives the same command name and the extracted startup keeps
  the map, track, stations, cargo, consist and constructor checks in their
  original order. Base and head agreed on output and exit status for the
  declared-station and saved-route/saved-consist runs, bad save, missing
  source map and invalid months. The invalid-months diagnostic matched
  before the usage text, which adds the new session commands.
  (`crates/rt3ctl/src/boot_cmd.rs:47`,
  `crates/rt3ctl/src/boot_cmd.rs:191`,
  `crates/rt3ctl/src/boot_cmd.rs:377`,
  `crates/rt3ctl/src/orders_cmd.rs:30`,
  `crates/rt3ctl/src/durable.rs:36`.)
- The checkpoint validates format and versions before boot. Parsing
  checks sequence and line framing, and the raw prefix hash commits to
  the exact covered bytes. The save hash checks the selected save's
  identity. The install checks establish availability and the session
  digest checks the reproduced state, within the engine digest's
  documented coverage. Replay checks monotone and reachable order ticks,
  order acceptance and the post-order digest, then compares the final
  tick, digest, month, horizon and finished flag. `LogMismatch` covers
  prefix integrity and invalid suffix replay. `CheckpointCorrupt` covers
  a structurally valid, matching prefix whose state cannot be reproduced.
  `CheckpointVersion`, `MapMismatch`, `InstallMissing`,
  `HorizonNotRaised` and `BootFailed` exercised their stated cases apart
  from the format and precedence gaps above.
  (`crates/rt3ctl/src/session_cmd.rs:372`,
  `crates/rt3ctl/src/session_cmd.rs:566`,
  `crates/rt3ctl/src/session_cmd.rs:618`,
  `crates/rt3ctl/src/session_cmd.rs:647`,
  `crates/rt3ctl/src/session_cmd.rs:710`.)
- Temporary creation, write, permission setting and file sync precede
  rename or publication. Both checked-in permission faults ran as an
  unprivileged user. They distinguish unchanged pair bytes before log
  rename from a committed log with an unchanged checkpoint and demonstrate
  at-most-once recovery for that case. I separately failed directory
  `fsync` in each half of init, each half of set-horizon, step, and
  recovery. Log sync failure left the checkpoint unchanged, including
  on a recovery attempt. Successful recovery synced the log and its
  directory before publishing the checkpoint. With the checkpoint already
  visible after a failed sync, retry recovered zero orders and synced both
  files and directories in order. A checkpoint-only partial init was
  usable with a missing log. While a writer was stopped at log-directory
  sync, step, recover and an init sharing only the log refused its lock.
  A concurrent resume saw `LogMismatch` and succeeded after the writer
  finished. These probes exercised process-visible state and syscall
  ordering. Windows directory sync is a no-op in the inherited helper,
  and the inherited lock-key alias limits were tracked separately in #156.
  (`crates/rt3ctl/src/durable.rs:36`,
  `crates/rt3ctl/src/durable.rs:62`,
  `crates/rt3ctl/src/durable.rs:136`,
  `crates/rt3ctl/src/session_cmd.rs:813`,
  `crates/rt3ctl/src/session_cmd.rs:913`,
  `crates/rt3ctl/src/session_cmd.rs:947`,
  `crates/rt3ctl/src/session_cmd.rs:972`.)
- Formatting, workspace Clippy with warnings denied, `git diff --check`,
  the install-backed evidence check and its skip regression passed. Make
  was unavailable, so I ran its recipes directly. The install-backed
  release workspace run finished with 251 passed and three observer
  failures, including six passing session integration tests, 17 passing
  legacy order tests and 14 passing boot tests. The three observer failures
  stopped at listener setup. Both base and head reported
  `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`
  in direct runs. Optional save fixtures other than the supplied track save
  were unset. Cargo used a private target directory in the worktree.
  Fault injection, the mutation and the uninterrupted reference used
  scratch files. The installation was read-only. Scratch files and private
  build outputs were removed. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
