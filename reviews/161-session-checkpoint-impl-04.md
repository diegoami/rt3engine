# PR #161 implementation review, round 4

Revision covered is `d22d407960eca5beadba81d4de2b5b94f0e02734` on
`cli/160-session-checkpoint`. Both `gh pr view 161 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `fd7c8e701a3248150c9f680dda34ac76d8d581bb`. The pull request
file list and `git diff --name-only fd7c8e701a3248150c9f680dda34ac76d8d581bb..HEAD`
returned the same 15 paths.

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
- `reviews/161-session-checkpoint-impl-02.md`
- `reviews/161-session-checkpoint-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. I read the builder's replies to rounds 1–3 and
the owner's decision to fix all four round 3 findings, including the
log format change, and run round 4. PR #161 lists #160 as its closing
issue. The #147 tracking comment records the CLI slice and the remaining
client order work. [PR #161](https://github.com/diegoami/rt3engine/pull/161),
[issue #160](https://github.com/diegoami/rt3engine/issues/160),
[issue #112](https://github.com/diegoami/rt3engine/issues/112),
[owner decision](https://github.com/diegoami/rt3engine/pull/161#issuecomment-7380069070),
[round 3 fixes](https://github.com/diegoami/rt3engine/pull/161#issuecomment-7381084241),
[#147 progress](https://github.com/diegoami/rt3engine/issues/147#issuecomment-7377837874).

## Findings

1. **Blocking. Recovery through a log symlink syncs the wrong directory.**
   I initialized a pair in separate directories and added a symlink to
   the log from a third directory. With the log directory at mode
   `0300`, a horizon raise to four months replaced the log, reported the
   directory-sync failure and left the checkpoint at zero orders. Recovery
   through the original log path refused because it could not sync the
   directory. Recovery through the symlink succeeded and advanced the
   checkpoint by one order while the original log directory was still
   unsyncable. Restoring the header-only log to model loss of the unsynced
   rename made the original pair fail with `LogMismatch`. The file open
   follows the symlink, while the directory sync uses the parent of the
   path passed on the command line. The same split affects the base
   checkpoint sync in `set-horizon`. Require the validated file, its lock,
   and the directory entry being synced or replaced to agree, or refuse a
   data-path symlink before proceeding. The direct-path sync-failure test
   does not exercise this case.
   (`crates/rt3ctl/src/session_cmd.rs:530`,
   `crates/rt3ctl/src/session_cmd.rs:1111`,
   `crates/rt3ctl/src/session_cmd.rs:1184`,
   `crates/rt3ctl/src/durable.rs:148`,
   `crates/rt3ctl/tests/sim_session.rs:1242`,
   `docs/evidence/session-checkpoint-v1.md:151`.)

2. **Blocking. A stale copy of the log can still strand a committed
   order on the original pair.** I initialized a two-month session and
   made an ordinary file copy of its header-only log. With the checkpoint
   directory at mode `0500`, I raised the horizon to four months on the
   original pair. The CLI reported that sequence 1 was committed and the
   checkpoint was unchanged. After restoring directory permissions, I
   raised the horizon to three months using the original checkpoint and
   the copied log. That command exited 0 and wrote its own sequence 1.
   Recovery of the originally committed four-month order then refused on
   the prefix hash. The new ID and header distinguish independent inits,
   while a copy of only the log retains both the matching header and the
   matching committed prefix. The evidence's caveat about copying a
   whole pair does not cover this case, which shares one checkpoint
   between two histories. Bind writes and recovery to the checkpoint's
   log location so a stale log at a different path cannot advance the
   shared checkpoint. The regression should copy the log alone and test
   recovery of the original committed order.
   (`crates/rt3ctl/src/session_cmd.rs:306`,
   `crates/rt3ctl/src/session_cmd.rs:735`,
   `crates/rt3ctl/src/session_cmd.rs:1077`,
   `crates/rt3ctl/src/session_cmd.rs:1122`,
   `crates/rt3ctl/tests/sim_session.rs:1224`,
   `docs/evidence/session-checkpoint-v1.md:60`.)

3. **Blocking. A named refusal can create a readable log through a data
   path that points to a sidecar.** I gave `step` a malformed checkpoint and
   an `orders.jsonl` symlink pointing to the checkpoint's absent lock
   sidecar. `step` exited 1 with `CheckpointCorrupt`. Before the command the
   log path was dangling. Afterwards it opened as an empty file. The
   collision guard compares the final names under their canonical parents.
   The lock open then creates a regular sidecar at the destination of the
   data symlink. The round 3 test exercises the reverse direction, a
   sidecar symlink pointing at the log. Add the data-path case to the
   no-write check.
   (`crates/rt3ctl/src/session_cmd.rs:930`,
   `crates/rt3ctl/src/session_cmd.rs:1051`,
   `crates/rt3ctl/src/durable.rs:227`,
   `crates/rt3ctl/src/durable.rs:308`,
   `crates/rt3ctl/tests/sim_session.rs:1155`,
   `docs/evidence/session-checkpoint-v1.md:125`,
   `docs/evidence/session-checkpoint-v1.md:169`.)

4. **Non-blocking. An out-of-range station slot passes checkpoint
   validation.** A canonical checkpoint with `boot.stations` set to
   `[[2,"out of range"]]` reached `InstallMissing` without an installation
   root. With the installation present, it reached `BootFailed` with
   “station slot 2 is out of the declared 0 and 1 slots.” Init cannot
   produce that checkpoint. The reader checks the array length, uniqueness
   and labels, while the boot helper enforces the supported slots after
   reading the map. This leaves an input that should be classified as
   `CheckpointCorrupt` under the evidence's stated rule. The current
   malformed-pair test puts slot 2 in a three-element array, which is
   rejected for length alone.
   (`crates/rt3ctl/src/session_cmd.rs:451`,
   `crates/rt3ctl/src/session_cmd.rs:471`,
   `crates/rt3ctl/src/boot_cmd.rs:408`,
   `crates/rt3ctl/src/boot_cmd.rs:576`,
   `crates/rt3ctl/tests/sim_session.rs:1006`,
   `docs/evidence/session-checkpoint-v1.md:178`.)

## Round 3 findings

1. **Partly resolved.** Recovery now calls `sync_existing` unconditionally
   before advancing. Direct-path sync failure preserves the checkpoint.
   Finding 1 shows that a successful sync can still apply to the wrong
   directory entry.
2. **Partly resolved.** Header-only logs for other sessions, missing logs
   and empty logs are refused. The existing test keeps the original
   committed suffix recoverable after those attempts. Finding 2 shows the
   remaining #112 failure when the other path holds a stale copy of the
   original log.
3. **Partly resolved.** The new session-only lock open refuses the static
   sidecar symlink from round 3, and direct data/sidecar name collisions
   still refuse. Finding 3 reaches the data path from the opposite
   direction. The order commands continue to use their original lock open.
4. **Resolved for the reported combination.** A recorded saved route and
   declared stations now produce `CheckpointCorrupt` before boot. Finding 4
   concerns the remaining slot-range check.

## Verification

- For ordinary paths, `init` publishes a file-synced header and syncs
  its directory before publishing the checkpoint. I exercised both
  directory-sync failures with the files in separate directories. A
  mode-`0300` log directory leaves only the header, and the next init
  refuses it. A mode-`0300` checkpoint directory leaves both files
  visible, and `recover` reports `recovered: 0` after access is restored.
  The checked-in test also exercises failure to publish the checkpoint
  and verifies that the surviving header prevents another init. Keeping
  either lock held separately blocked a second writer. Directory-sync
  guarantees here are Unix guarantees. The shared helper is a no-op on
  other platforms, as it was for #112.
  (`crates/rt3ctl/src/session_cmd.rs:975`,
  `crates/rt3ctl/src/session_cmd.rs:1006`,
  `crates/rt3ctl/src/session_cmd.rs:1213`,
  `crates/rt3ctl/src/durable.rs:50`,
  `crates/rt3ctl/src/durable.rs:136`,
  `crates/rt3ctl/tests/sim_session.rs:1268`.)
- Compared the moved helpers with `origin/main`. The replacement,
  publication, permissions, sync, lock-key, lock-pair and shell-quoting
  bodies match. The legacy lock open and its error mapping also match
  after extracting `take_lock`, and the old recovery command renders
  the same text. In `sim boot`, the parser, save/calendar checks,
  startup validation order and diagnostics, three session constructors,
  and report/run logic preserve the existing behavior.
  (`crates/rt3ctl/src/orders_cmd.rs:25`,
  `crates/rt3ctl/src/durable.rs:36`,
  `crates/rt3ctl/src/durable.rs:176`,
  `crates/rt3ctl/src/durable.rs:270`,
  `crates/rt3ctl/src/boot_cmd.rs:46`,
  `crates/rt3ctl/src/boot_cmd.rs:161`,
  `crates/rt3ctl/src/boot_cmd.rs:381`.)
- Replay checks canonical bytes before dispatching versions, validates
  the header and every entry's structure, and hashes the covered prefix
  before boot. It compares the save's bytes to the recorded hash,
  steps to each exact order tick, then checks the applied state at each
  line and the checkpoint digest and summary fields at its tick.
  The covered-line test recomputes the prefix hash after changing a
  line's digest, so it exercises the replay check itself. Recovery
  accepts one additional line only when it names the exact checkpoint
  bytes and tick, and verifies its post-order digest again. The tests
  exercise crossed sessions and a stale checkpoint from the same
  session. The earlier recovery advice still carries the explicit
  installation root and is exercised as printed.
  (`crates/rt3ctl/src/session_cmd.rs:410`,
  `crates/rt3ctl/src/session_cmd.rs:593`,
  `crates/rt3ctl/src/session_cmd.rs:683`,
  `crates/rt3ctl/src/session_cmd.rs:735`,
  `crates/rt3ctl/src/session_cmd.rs:812`,
  `crates/rt3ctl/src/session_cmd.rs:847`,
  `crates/rt3ctl/tests/sim_session.rs:574`,
  `crates/rt3ctl/tests/sim_session.rs:728`,
  `crates/rt3ctl/tests/sim_session.rs:802`.)
- C3's CLI comparison reaches tick 90 and month 3 after raising the
  horizon at tick 60. It checks the CLI result against the uninterrupted
  in-memory session, so shifting the logged tick or extending the clock
  alone would fail. An additional tick changes the digest. The engine
  test separately perturbs a cargo price, company cash, the AI's next
  start and train distance, so dropping the corresponding field from
  the digest would fail. Ordinary-path write-fault tests check that a
  failed log write commits nothing, a committed suffix is recovered
  once, a new order waits for a durable base, and named refusals preserve
  the pair's bytes. Findings 1–3 cover paths outside those tests.
  (`crates/rt3ctl/tests/sim_session.rs:340`,
  `crates/rt3ctl/tests/sim_session.rs:391`,
  `crates/rt3ctl/tests/sim_session.rs:509`,
  `crates/rt3ctl/tests/sim_session.rs:600`,
  `crates/rt3ctl/tests/sim_session.rs:642`,
  `crates/engine/src/session.rs:964`.)
- On the verified head, all 13 install-backed `sim_session` tests, all
  17 `sim_orders` tests, all 14 install-backed `boot` tests, all 15
  `rt3ctl` unit tests and the engine digest perturbation test passed.
  Workspace formatting, workspace Clippy with warnings denied and the
  PR diff whitespace check passed. The hosted `check` was green. I ran
  those local suites directly and left the full `make test` gate to the
  recorded runs. The installation was read-only. Scratch files and the
  private build directory were removed. No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47124108768/job/144315664386)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Three blocking findings remain.
