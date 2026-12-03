# PR #161 implementation review, round 2

Revision covered is `15a41418bd5b4151ae52a8b483b00edb70851155` on
`cli/160-session-checkpoint`. Both `gh pr view 161 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `fd7c8e701a3248150c9f680dda34ac76d8d581bb`. The pull request
file list and `git diff --name-only fd7c8e701a3248150c9f680dda34ac76d8d581bb..HEAD`
returned the same 13 paths.

- `crates/engine/src/economy.rs`
- `crates/engine/src/session.rs`
- `crates/rt3ctl/src/boot_cmd.rs`
- `crates/rt3ctl/src/durable.rs`
- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/src/session_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `crates/rt3ctl/tests/sim_session.rs`
- `docs/evidence/README.md`
- `docs/evidence/session-checkpoint-v1.md`
- `docs/evidence/session-digest-v1.md`
- `reviews/161-session-checkpoint-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #161 lists #160 as a closing issue. I reviewed the
round 1 fix and the full CLI change against #160, milestone 9 claim C3,
section 5 of the client design and #112's recovery contract.
[PR #161](https://github.com/diegoami/rt3engine/pull/161),
[issue #160](https://github.com/diegoami/rt3engine/issues/160),
[issue #112](https://github.com/diegoami/rt3engine/issues/112),
[issue #147](https://github.com/diegoami/rt3engine/issues/147).

## Findings

1. **Blocking. Recovery still adopts another independently initialized
   session's log.** I initialized A and B in separate directories from
   the same save path with the same options. Their checkpoints were
   byte-identical. I raised B's horizon from two months to four at tick 0,
   copied B's log beside A's checkpoint and ran `recover` on A. It wrote
   A's checkpoint at horizon four with `orders: 1` and `recovered: 1`.
   The checkpoint hash binds the line to those bytes, which can belong
   to multiple independent sessions. The new test changes the tick or
   canonical save path, so it only exercises byte-distinct checkpoints.
   Give independent initializations a persisted identity included in the
   binding, and test crossed logs from identical boot inputs and ticks.
   (`crates/rt3ctl/src/session_cmd.rs:291`,
   `crates/rt3ctl/src/session_cmd.rs:728`,
   `crates/rt3ctl/src/session_cmd.rs:974`,
   `crates/rt3ctl/tests/sim_session.rs:712`,
   `crates/rt3ctl/tests/sim_session.rs:731`,
   `docs/evidence/session-checkpoint-v1.md:84`.)

2. **Blocking. An order can commit against a checkpoint that has yet to
   become durable.** With the files in separate directories, I deprived
   the checkpoint directory of read permission so renames succeeded
   and its directory sync failed. Two successive horizon raises each
   reported a committed order and an unsynced checkpoint. Both log
   lines were durable. I restored the last synced checkpoint's bytes
   to model a crash that loses both unsynced renames. `recover`
   refused the two-line suffix. One failed step sync followed by one
   raise had the same problem with just one durable line. The line
   bound to the visible but unsynced tick 30 checkpoint, and recovery
   refused it beside the last synced checkpoint at tick 0. I simulated
   the post-crash file state using temporary files.
   A later writer can see a matching visible pair and commit a new
   log despite advice from the preceding command to run `recover`.
   Make the exact base checkpoint durable under the locks before
   committing a new log entry. Exercise the sequential failure with
   separate directories so a log-directory sync cannot also flush
   the checkpoint rename.
   (`crates/rt3ctl/src/session_cmd.rs:828`,
   `crates/rt3ctl/src/session_cmd.rs:925`,
   `crates/rt3ctl/src/session_cmd.rs:951`,
   `crates/rt3ctl/src/session_cmd.rs:982`,
   `crates/rt3ctl/src/session_cmd.rs:1044`,
   `crates/rt3ctl/src/durable.rs:36`,
   `docs/evidence/session-checkpoint-v1.md:113`.)

3. **Blocking. An invalid relative save path is accepted and written
   back.** I changed `boot.save` in a valid checkpoint to a relative
   path and kept its canonical JSON rendering. From a directory where
   that path resolved to the original save, `step` succeeded and
   replaced the checkpoint at tick 1, still with the relative path.
   From another working directory the same pair returned `MapMismatch`.
   The documented boot field is an absolute path, and no session
   writer emits a relative one from `init`. Enforce that invariant
   when reading the checkpoint, before consulting the filesystem for
   the recorded save. The canonical JSON check concerns the spelling
   of JSON and permits this value.
   (`crates/rt3ctl/src/session_cmd.rs:419`,
   `crates/rt3ctl/src/session_cmd.rs:453`,
   `crates/rt3ctl/src/session_cmd.rs:777`,
   `crates/rt3ctl/src/session_cmd.rs:862`,
   `crates/rt3ctl/src/session_cmd.rs:925`,
   `docs/evidence/session-checkpoint-v1.md:43`.)

4. **Blocking. A named refusal can create the requested log.** In an
   empty scratch directory apart from a malformed checkpoint, I passed
   its computed lock sidecar path as the log. `step` returned
   `CheckpointCorrupt` and created the previously absent log as an
   empty file. The lock is created before validation and occupies
   a user-supplied data path. Check for collisions between data paths
   and their lock paths before opening either sidecar. This concerns
   the new session command's promise to leave both requested data
   paths untouched on a named refusal.
   (`crates/rt3ctl/src/durable.rs:162`,
   `crates/rt3ctl/src/durable.rs:176`,
   `crates/rt3ctl/src/durable.rs:186`,
   `crates/rt3ctl/src/session_cmd.rs:925`,
   `docs/evidence/session-checkpoint-v1.md:136`.)

5. **Non-blocking. A duplicate version can produce the wrong refusal.**
   A checkpoint with the recognized format name and two `version`
   members, first 1 and then 2, returned `CheckpointVersion`. The
   parsed JSON map takes the last value, and the version return precedes
   the duplicate-detecting canonical comparison. The command still
   refuses before boot or a data write. Keep early version dispatch for
   actual version changes and detect ambiguous version members before
   dispatching.
   (`crates/rt3ctl/src/session_cmd.rs:394`,
   `crates/rt3ctl/src/session_cmd.rs:404`,
   `crates/rt3ctl/src/session_cmd.rs:419`,
   `docs/evidence/session-checkpoint-v1.md:30`.)

6. **Non-blocking. The requested #147 tracking update is still open.**
   Issue #147 has no comments and its body still lists writing
   `at_tick` as proposed work. The new evidence identifies this
   slice and explicitly leaves the client orders open. Record the CLI
   slice on #147 without closing the remaining work.
   (`docs/evidence/session-checkpoint-v1.md:3`,
   `docs/evidence/session-checkpoint-v1.md:59`,
   `docs/evidence/session-checkpoint-v1.md:238`.)
   [Issue #147](https://github.com/diegoami/rt3engine/issues/147)

## Round 1 findings

1. **Partly resolved.** The tick-30 versus tick-60 case, a different
   canonical save path with identical state and a second suffix line
   are covered. Identical independent boots still share a binding,
   and the single-suffix assumption depends on the base checkpoint's
   durability. See findings 1 and 2.
2. **Resolved.** The recovery advice carries the explicit installation
   path. The permission fault test exercises the advised shell command
   with spaces in the checkpoint path and `RT3_HOME` unset.
   (`crates/rt3ctl/src/session_cmd.rs:815`,
   `crates/rt3ctl/tests/sim_session.rs:467`.)
3. **Partly resolved.** Current-version checkpoints and log lines are
   compared with their canonical renderings, and malformed log digest
   strings are rejected before boot. An ambiguous version still slips
   through the early version dispatch as described in finding 5.
   (`crates/rt3ctl/src/session_cmd.rs:404`,
   `crates/rt3ctl/src/session_cmd.rs:419`,
   `crates/rt3ctl/src/session_cmd.rs:535`.)
4. **Resolved for init.** A UTF-8 link to a non-UTF-8 real save name is
   refused before publication. Finding 3 concerns the reader's separate
   path invariant.
   (`crates/rt3ctl/src/session_cmd.rs:862`,
   `crates/rt3ctl/tests/sim_session.rs:906`.)
5. **Resolved.** The live engine run crosses the old horizon at the same
   order tick and supplies an independent tick, month, order count and
   digest reference. The engine's four isolated perturbations change the
   cargo price, player cash, competitor next-start and moving train
   distance while holding the tick fixed.
   (`crates/rt3ctl/tests/sim_session.rs:227`,
   `crates/rt3ctl/tests/sim_session.rs:355`,
   `crates/engine/src/session.rs:960`.)
6. **Resolved.** The covered-line test changes the line digest and
   recomputes the covered-prefix hash, so a stale prefix cannot make
   the test pass. The fixture-free test separately checks `BootFailed`.
   (`crates/rt3ctl/tests/sim_session.rs:630`,
   `crates/rt3ctl/tests/sim_session.rs:804`.)
7. **Resolved for the original cases.** The evidence records the
   creation of sidecars, failures before reading the pair, the visible
   checkpoint after a failed step sync and the CLI's read/write
   support. Findings 2 and 4 identify remaining guarantees that the
   current text overstates.
   (`docs/evidence/session-checkpoint-v1.md:105`,
   `docs/evidence/session-checkpoint-v1.md:126`,
   `docs/evidence/session-checkpoint-v1.md:136`,
   `docs/evidence/session-digest-v1.md:79`.)

## Verification

- The format and version checks precede boot. Sequence and complete
  canonical lines establish framing, and the prefix hash checks the exact
  bytes the checkpoint covers. The save hash checks the selected save's
  identity. The installation checks establish root and asset availability,
  and the state hash establishes reproduction within the digest's documented
  coverage. Replay checks that order ticks are monotone and reachable, that
  each order is accepted and that each post-order digest matches. It then
  checks the checkpoint tick, month, horizon, finished flag and state
  digest. A covered line's historical checkpoint hash is syntax-checked
  and covered by the prefix hash. Recovery compares the outstanding line's
  checkpoint hash to the current file. `LogMismatch` covers malformed
  lines, count or prefix mismatch and an invalid outstanding line.
  `CheckpointCorrupt` covers state discrepancies after the covered prefix
  matches. `MapMismatch`, `InstallMissing`, `BootFailed` and
  `HorizonNotRaised` are exercised separately in the suite.
  (`crates/rt3ctl/src/session_cmd.rs:386`,
  `crates/rt3ctl/src/session_cmd.rs:535`,
  `crates/rt3ctl/src/session_cmd.rs:603`,
  `crates/rt3ctl/src/session_cmd.rs:650`,
  `crates/rt3ctl/src/session_cmd.rs:766`,
  `crates/rt3ctl/src/session_cmd.rs:951`.)
- The shared write helpers create private temporary files, write, set
  permissions and sync the contents before publication. Failures before
  publication preserve the destination. Init publishes the checkpoint
  first, so an absent log is usable at zero orders, and hard-link
  publication preserves an existing target. For a raise, a log rename
  failure preserves the pair. A failed log directory sync stops before
  the checkpoint write. Recovery verifies the pair before syncing it
  and syncs the log before publishing the advanced checkpoint. Step
  writes only the checkpoint. A checkpoint directory sync failure
  leaves the new file visible, so a matching pair can use `recover`
  to sync it with zero orders advanced. Finding 2 covers a later
  command after such a failure. With the log's lock held externally,
  step, recover and init sharing only the log refused. Resume is a
  lock-free reader and can see an intermediate pair and refuse with
  `LogMismatch`. Directory sync is a no-op on non-Unix, as in the
  inherited helper.
  (`crates/rt3ctl/src/durable.rs:36`,
  `crates/rt3ctl/src/durable.rs:50`,
  `crates/rt3ctl/src/durable.rs:62`,
  `crates/rt3ctl/src/durable.rs:136`,
  `crates/rt3ctl/src/durable.rs:176`,
  `crates/rt3ctl/src/session_cmd.rs:882`,
  `crates/rt3ctl/src/session_cmd.rs:925`,
  `crates/rt3ctl/src/session_cmd.rs:982`,
  `crates/rt3ctl/src/session_cmd.rs:1019`,
  `crates/rt3ctl/src/session_cmd.rs:1044`.)
- Compared with `origin/main`. Thirteen moved helpers match after
  normalizing visibility. The lock-key hash still renders the same
  lower-case hex and the parameterized formatter preserves the original
  `sim recover` string. The orders integration file differs by one doc
  comment. For `sim boot`, the parser still takes the same command name
  and startup keeps the map, track, stations, cargo, consist and
  constructor checks in their original order. Base and head matched
  status and output for declared stations, saved route and consist, the
  calendar option, an invalid save and a missing source map. The invalid
  months diagnostic matched before the expanded CLI usage text.
  (`crates/rt3ctl/src/boot_cmd.rs:47`,
  `crates/rt3ctl/src/boot_cmd.rs:160`,
  `crates/rt3ctl/src/boot_cmd.rs:377`,
  `crates/rt3ctl/src/orders_cmd.rs:25`,
  `crates/rt3ctl/src/durable.rs:15`,
  `crates/rt3ctl/src/durable.rs:239`.)
- The timed-order comparison observes the moment the run passes the old
  horizon and checks the resulting month and digest against a live
  in-memory session. The tamper checks distinguish line digest failure
  from prefix hash failure and check the recorded summary separately.
  In a scratch copy, omitting cargo price from the digest failed the
  isolated economy perturbation, and removing canonical log comparison
  failed the duplicate-sequence assertion. The checked-in suite lacks
  the crash sequence, identical independent init, relative-path and
  lock-path collision cases reproduced above.
  (`crates/rt3ctl/tests/sim_session.rs:283`,
  `crates/rt3ctl/tests/sim_session.rs:630`,
  `crates/rt3ctl/src/session_cmd.rs:1172`,
  `crates/engine/src/session.rs:964`.)
- With the installation and track save supplied, all eight session
  integration tests and 17 legacy order tests passed. The permission
  fault tests ran as an unprivileged user. Separate probes also passed
  recovery from each init directory-sync failure, refusal to advance
  while the log could not be synced, and a zero-order recovery retry
  after the checkpoint rename in recovery could not be synced. The
  release workspace run stopped at three observer failures. Direct
  invocations on both base and head reported
  `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`.
  The other test binaries and six compile-fail doctests passed,
  including the 14 boot tests and the engine perturbation check.
  Only the supplied optional track-save fixture was set. Formatting,
  workspace Clippy with warnings denied, `git diff --check`, the
  install-backed evidence check and its skip regression passed. Make
  was unavailable, so I ran Cargo and the evidence scripts directly.
  The evidence check ran in a scratch copy against the reviewed
  release binary. The installation was read-only. Scratch sources and
  private build outputs were removed. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
