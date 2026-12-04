# PR #161 implementation review, round 3

Revision covered is `c99674792409b2cb73463e247ec9a507ee3b796f` on
`cli/160-session-checkpoint`. Both `gh pr view 161 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `fd7c8e701a3248150c9f680dda34ac76d8d581bb`. The pull request
file list and `git diff --name-only fd7c8e701a3248150c9f680dda34ac76d8d581bb..HEAD`
returned the same 14 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. PR #161 lists #160 as a closing issue. I reviewed the fix
and the full CLI slice against #160, milestone 9 claim C3, section 5 of
the client design and #112's recovery contract.
[PR #161](https://github.com/diegoami/rt3engine/pull/161),
[issue #160](https://github.com/diegoami/rt3engine/issues/160),
[issue #112](https://github.com/diegoami/rt3engine/issues/112).

## Findings

1. **Blocking. Recovery can advance the checkpoint without making the log
   durable.** With the files in separate directories, I made the log
   directory searchable and writable but unreadable (mode `0300`).
   `set-horizon --months 4` replaced the log, reported the directory-sync
   failure, and left the checkpoint at zero orders. I started `recover`
   and removed search permission on the log directory after an inotify
   close event confirmed the log had been read. The log path then returned
   `PermissionDenied` on lookup. Recovery exited 0 with `recovered: 1`
   and installed a one-order checkpoint. Restoring the old empty log
   bytes to model loss of the unsynced rename produced `LogMismatch`.
   The metadata `.is_ok()` gate conflates an inaccessible log with an
   absent one and skips both syncs. Require a successful log sync before
   advancing from a validated suffix. The missing-log exception applies
   to an empty zero-order pair. A failure during log revalidation or
   sync must preserve the checkpoint.
   (`crates/rt3ctl/src/session_cmd.rs:501`,
   `crates/rt3ctl/src/session_cmd.rs:1056`,
   `crates/rt3ctl/src/session_cmd.rs:1117`,
   `crates/rt3ctl/src/session_cmd.rs:1120`,
   `crates/rt3ctl/src/session_cmd.rs:1130`,
   `docs/evidence/session-checkpoint-v1.md:132`.)

2. **Blocking. A different empty log can strand a committed first order.**
   I initialized a two-month session with one checkpoint and its empty
   log in separate directories. With the checkpoint directory mode
   `0500`, a raise to four logged sequence 1 durably and failed to
   replace the checkpoint. After restoring permissions, I gave a raise
   to three the same checkpoint and a different, absent log path. It
   succeeded and wrote its own sequence 1. `recover` with the original
   paths now returns `LogMismatch` on the prefix hash. Both logs hold a
   committed sequence 1 and the original pair cannot recover through
   the documented command. At zero orders the checkpoint binds no
   particular log path or empty log identity. The session ID binds a
   suffix to a checkpoint when it is offered for replay. It cannot
   detect a committed suffix at the intended path when a different
   empty log is supplied. Preserve the checkpoint's association with
   its log across the first commit and partial init, and exercise this
   retry with ordinary distinct filenames.
   (`crates/rt3ctl/src/session_cmd.rs:303`,
   `crates/rt3ctl/src/session_cmd.rs:501`,
   `crates/rt3ctl/src/session_cmd.rs:672`,
   `crates/rt3ctl/src/session_cmd.rs:845`,
   `crates/rt3ctl/src/session_cmd.rs:941`,
   `crates/rt3ctl/src/session_cmd.rs:1074`,
   `docs/evidence/session-checkpoint-v1.md:128`.)

3. **Blocking. A lock sidecar symlink still lets a named refusal create
   the requested log.** I put malformed JSON in the checkpoint, left
   the requested log absent, and made the checkpoint's computed
   sidecar a dangling symlink to that log path. `step` returned
   `CheckpointCorrupt` and created the requested log as an empty file.
   The new guard compares names in canonical parent directories. The
   subsequent create-enabled lock open follows the sidecar's final
   symlink component. The direct filename collision test passes on
   this head and misses this instance of the same data-path refusal
   guarantee. Keep the requested data paths untouched when opening
   session locks, including through an existing sidecar symlink.
   (`crates/rt3ctl/src/session_cmd.rs:865`,
   `crates/rt3ctl/src/durable.rs:186`,
   `crates/rt3ctl/src/durable.rs:219`,
   `crates/rt3ctl/tests/sim_session.rs:1037`,
   `docs/evidence/session-checkpoint-v1.md:109`,
   `docs/evidence/session-checkpoint-v1.md:148`.)

4. **Non-blocking. The reader accepts contradictory boot inputs that
   init refuses.** I added `[[0,"contradictory"]]` to the canonical
   `boot.stations` field of a saved-route checkpoint. `step` succeeded
   and wrote the same contradictory inputs back. The CLI parser
   rejects `--saved-route` with any `--station`, while the checkpoint
   reader accepts both and startup ignores the station list in
   saved-route mode. The resulting simulation is deterministic, so
   the state digest will never detect this edit. Enforce the boot-input
   combination when reading the checkpoint if the format requires
   those inputs to be ones init could have accepted.
   (`crates/rt3ctl/src/boot_cmd.rs:142`,
   `crates/rt3ctl/src/boot_cmd.rs:401`,
   `crates/rt3ctl/src/session_cmd.rs:443`,
   `crates/rt3ctl/src/session_cmd.rs:468`.)

## Round 2 findings

1. **Resolved for crossed suffixes from independent inits.** The
   checkpoint keeps a per-init session ID, and a suffix must name the
   exact checkpoint bytes and its tick. The install-backed test
   exercises two independent inits with identical inputs and state,
   refuses the crossed suffix, and recovers it beside its own
   checkpoint. Finding 2 concerns selection of the log before any
   suffix has been presented.
   (`crates/rt3ctl/src/session_cmd.rs:305`,
   `crates/rt3ctl/src/session_cmd.rs:750`,
   `crates/rt3ctl/src/session_cmd.rs:882`,
   `crates/rt3ctl/tests/sim_session.rs:820`.)
2. **Resolved for a new order against an unsynced checkpoint.**
   `set-horizon` syncs its base checkpoint and directory under the
   pair locks before it touches the log. The separate-directory
   permission test reaches a visible unsynced tick 30, refuses the
   append, and succeeds at tick 30 after access is restored. Finding 1
   is in recovery's separate ordering guarantee.
   (`crates/rt3ctl/src/session_cmd.rs:1010`,
   `crates/rt3ctl/src/session_cmd.rs:1045`,
   `crates/rt3ctl/tests/sim_session.rs:613`.)
3. **Resolved.** A relative save path is `CheckpointCorrupt` before
   boot. Init still refuses an unrepresentable canonical save path.
   (`crates/rt3ctl/src/session_cmd.rs:461`,
   `crates/rt3ctl/src/session_cmd.rs:922`,
   `crates/rt3ctl/tests/sim_session.rs:896`,
   `crates/rt3ctl/tests/sim_session.rs:1012`.)
4. **Partly resolved.** Directly naming the sidecar as the requested log
   is refused before lock creation by both tested writers. Finding 3
   reproduces the same data-write failure through an alias.
   (`crates/rt3ctl/src/session_cmd.rs:865`,
   `crates/rt3ctl/tests/sim_session.rs:1037`.)
5. **Resolved.** A duplicate version is `CheckpointCorrupt` because
   the canonical byte comparison precedes version dispatch. A
   canonical object with an unrecognized numeric version
   produces `CheckpointVersion`. Malformed log digests are still
   classified as `LogMismatch` before boot, closing the remaining
   format issue from round 1.
   (`crates/rt3ctl/src/session_cmd.rs:401`,
   `crates/rt3ctl/src/session_cmd.rs:420`,
   `crates/rt3ctl/src/session_cmd.rs:590`,
   `crates/rt3ctl/tests/sim_session.rs:896`.)
6. **Resolved.** The builder recorded the CLI slice and the remaining
   client order work on #147, which stays open.
   [Issue #147 progress comment](https://github.com/diegoami/rt3engine/issues/147#issuecomment-7377837874)

## Verification

- The format check rejects duplicate members and noncanonical bytes.
  Log framing and sequence checks establish what constitutes a
  record, then the prefix hash checks the exact covered bytes. The
  installation check establishes availability and the save hash
  checks the recorded save's identity. Replay checks each order tick
  is monotone and reachable, that the order succeeds, and that its
  post-order digest matches. It then verifies checkpoint tick, month,
  horizon, finished flag and session digest. A covered line's
  historical checkpoint hash is syntax-checked and protected by the
  prefix hash. Only an outstanding line's binding is checked against
  the current checkpoint hash. The covered-line test recomputes the
  prefix hash after changing the line's digest, so it reaches the
  replay check. The suite exercises all seven named refusals,
  including a matching-hash unsupported save for `BootFailed` and
  the unchanged live horizon for `HorizonNotRaised`.
  (`crates/rt3ctl/src/session_cmd.rs:393`,
  `crates/rt3ctl/src/session_cmd.rs:551`,
  `crates/rt3ctl/src/session_cmd.rs:619`,
  `crates/rt3ctl/src/session_cmd.rs:666`,
  `crates/rt3ctl/src/session_cmd.rs:782`,
  `crates/rt3ctl/tests/sim_session.rs:664`,
  `crates/rt3ctl/tests/sim_session.rs:896`.)
- Temporary creation, write, permission setting and file sync precede
  publication. Pre-rename errors preserve the target. Init uses
  no-replacement publication and a checkpoint-only partial init can
  resume with an absent log. Separate-directory probes exercised
  both init sync failures, a failed log sync that left the checkpoint
  unchanged, a recovery that refused while log sync failed, and
  a successful zero-order retry after recovery's checkpoint rename
  was visible but unsynced. The tested shell advice preserves a
  quoted explicit installation path with `RT3_HOME` unset. A held
  log-side lock excluded all four writers, including with a different
  checkpoint path. Resume reads without that lock. The evidence's
  stated guarantees have the exceptions in findings 1–3. The
  inherited directory sync is a no-op on non-Unix, and the known
  case-folded basename and Windows quoting limits are recorded in #156.
  (`crates/rt3ctl/src/durable.rs:36`,
  `crates/rt3ctl/src/durable.rs:50`,
  `crates/rt3ctl/src/durable.rs:62`,
  `crates/rt3ctl/src/durable.rs:136`,
  `crates/rt3ctl/src/durable.rs:176`,
  `crates/rt3ctl/src/session_cmd.rs:833`,
  `crates/rt3ctl/src/session_cmd.rs:984`,
  `crates/rt3ctl/src/session_cmd.rs:1115`,
  `crates/rt3ctl/tests/sim_session.rs:480`.)
  [Issue #156](https://github.com/diegoami/rt3engine/issues/156)
- Compared with `origin/main`. Thirteen moved helper bodies and the
  write failure enum are identical after normalizing visibility. The
  digest formatter still renders the same lock key, and the shared
  command formatter preserves the original `sim recover` string.
  The legacy orders integration file differs by one doc comment.
  The extracted boot loader retains the startup checks and their
  order. I compiled both revisions and compared status, stdout and
  stderr for declared stations, saved route and consist with
  calendar output, an invalid save and a missing source map. All
  matched. The top-level usage gained the session commands.
  (`crates/rt3ctl/src/durable.rs:15`,
  `crates/rt3ctl/src/durable.rs:239`,
  `crates/rt3ctl/src/orders_cmd.rs:25`,
  `crates/rt3ctl/src/boot_cmd.rs:47`,
  `crates/rt3ctl/src/boot_cmd.rs:377`,
  `crates/rt3ctl/src/main.rs:54`.)
- The live engine reference and separate-process CLI run cross the
  old horizon with an order at tick 60, then match tick, month,
  order count and digest. An extra tick and another order tick give
  different digests. The four isolated engine perturbations hold
  the tick fixed and independently change a cargo price, company cash,
  the AI start schedule and train movement. In scratch, the tests
  failed on the intended assertions when I removed the base
  checkpoint sync, assigned every init the same identity and removed
  the direct lock-path guard. The checked-in suite has no probes
  for the three failure sequences above.
  (`crates/rt3ctl/tests/sim_session.rs:283`,
  `crates/rt3ctl/tests/sim_session.rs:613`,
  `crates/rt3ctl/tests/sim_session.rs:770`,
  `crates/rt3ctl/tests/sim_session.rs:1037`,
  `crates/engine/src/session.rs:964`.)
- The install-backed release workspace run reported 256 passing tests
  and three observer failures. All 10 session CLI tests, 17 legacy
  order tests and 14 boot tests passed, with optional fixtures other
  than the supplied track save unset. Both base and head reported
  `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`
  when invoking the observer directly. Formatting, workspace Clippy
  with warnings denied, `git diff --check`, the install-backed
  evidence check and its skip regression passed. Make was unavailable,
  so I ran the constituent commands directly. The hosted `check`
  passed on the reviewed head. Cargo used a private target directory
  in this worktree. I ran the evidence check and mutations in scratch
  and removed the scratch files and private build outputs. The
  installation was read-only. No emulator or oracle was started.
  [Hosted check](https://github.com/diegoami/rt3engine/actions/runs/47107123752/job/144255776136)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
