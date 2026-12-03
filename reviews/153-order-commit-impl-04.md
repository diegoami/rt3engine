# PR #153 implementation review, round 4

Revision covered is `146fd2bee764cf2703b77bfbe40d454bcfd60127` on
`engine/112-order-commit`. Both `gh pr view 153 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same eight paths.

- `crates/rt3ctl/Cargo.toml`
- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `docs/evidence/orders-v1.md`
- `reviews/153-order-commit-impl-01.md`
- `reviews/153-order-commit-impl-02.md`
- `reviews/153-order-commit-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I read rounds 1–3 and both issues, and verified that the PR
lists #112 as a closing issue. Its acceptance requires recovery after a
write failure, agreement about the outcome, at-most-once application, and
continued detection of damaged or incompatible logs. The 2026-12-03 owner
decision calls for the float fix and accepts ACL preservation as a documented
limit. #156 tracks ACLs, lock-key aliases and Windows quoting.
[Issue #112](https://github.com/diegoami/rt3engine/issues/112),
[owner decision](https://github.com/diegoami/rt3engine/pull/153#issuecomment-7363046780),
[issue #156](https://github.com/diegoami/rt3engine/issues/156)

## Round 3 findings

1. **Resolved.** I removed write access from the checkpoint directory and
   ran `sim build-track` with `2.0118345022201534` and
   `902.3603313679029` on separate pairs. Each command reported seq 1
   committed and left the checkpoint at seq 0, with the original decimal in
   the sole log line. Order entry refused to append again. After restoring
   access, replay returned seq 1, recovery applied one order without altering
   the log bytes, a second recovery applied zero, and train purchase reached
   seq 2. Replay from the original checkpoint still returned seq 1 before
   the purchase. Both base-written seq-1 checkpoints loaded, and both
   base-written logs replayed and recovered from seq 0. I ran the exact
   expanded test in a scratch copy of the current code with only the feature
   disabled. It failed on the replayed state hash at `2.0118345022201534`.
   (`crates/rt3ctl/Cargo.toml:12`, `crates/rt3ctl/src/orders_cmd.rs:411`,
   `crates/rt3ctl/src/orders_cmd.rs:560`, `crates/rt3ctl/src/orders_cmd.rs:936`,
   `crates/rt3ctl/tests/sim_orders.rs:1199`.)
2. **Accepted as a documented limit, with a wording correction below.**
   On ext4, both files started at mode `0640` with a POSIX access ACL, a
   read mask, and zero access for the owning group. The base kept the ACLs.
   This revision published plain `0640`, granting the owning group read
   access under the mode bits. The sandbox maps one UID, so I verified the
   ACL entries and mode directly. The evidence now states that the original
   ACL and other extended attributes are omitted when publishing the
   replacement. Finding 3 covers what happens when the replacement inherits
   a default ACL. (`crates/rt3ctl/src/orders_cmd.rs:683`,
   `crates/rt3ctl/src/orders_cmd.rs:708`, `docs/evidence/orders-v1.md:54`.)
3. **Resolved for the reproduced late-arrival race.** I stopped init just
   before the log hard link. A second init with a different checkpoint and
   the same log was refused while the log lock was held. I placed an
   incompatible log at the destination and resumed init. It preserved that
   log byte for byte, reported that one had appeared, and left a seq-0
   checkpoint. Recovery refused the incompatible log. Finding 2 covers a
   second error source that reaches the new diagnostic.
   (`crates/rt3ctl/src/orders_cmd.rs:334`,
   `crates/rt3ctl/src/orders_cmd.rs:363`, `crates/rt3ctl/src/orders_cmd.rs:696`.)
4. **Unchanged and tracked in #156.** On ext4, init refused distinct
   destinations `data` and `DATA` before publishing either. The base
   initialized them, and this revision replayed that pair. The lock key
   still derives from the lowercased basename. Windows short-path aliases
   remain unverified. (`crates/rt3ctl/src/orders_cmd.rs:812`,
   `crates/rt3ctl/src/orders_cmd.rs:869`, `docs/evidence/orders-v1.md:121`.)
5. **Unchanged and tracked in #156.** I copied the printed recovery
   command into `sh` with spaces and an apostrophe in the paths. It recovered
   the one committed order. The Windows formatter still leaves `$` and
   `%VAR%` inside double quotes, where PowerShell and cmd.exe respectively
   can expand them. Both native shell launches failed at the sandbox's WSL
   interop socket, so the Windows branch was checked by inspection.
   (`crates/rt3ctl/src/orders_cmd.rs:888`,
   `crates/rt3ctl/src/orders_cmd.rs:898`, `docs/evidence/orders-v1.md:71`.)

## Findings

1. **blocking. The lock regression test can fail under the normal parallel
   unit gate after it drops its lock handle.** I saw the final build in
   `a_held_lock_refuses_a_second_writer` fail with “another rt3ctl command”
   once in the install-backed suite and in 1 of 32 parallel runs without the
   install environment. The repeated runs each had a private temporary
   directory. All 32 serial runs passed. The test holds a Unix file lock in
   the harness while other tests spawn CLI subprocesses. A forked child can
   retain the lock's open file description until exec even with
   close-on-exec set. I reproduced that mechanism by stopping a child
   immediately after fork, closing the parent's descriptor and invoking
   recovery. Recovery was refused until the child exited. An explicit unlock
   released the lock while the child was stopped. Applying that unlock
   before the final build in a scratch copy passed all 32 parallel runs.
   The product contention checks behaved as intended. The intermittent
   failure is in the new test and makes the required unit gate unreliable.
   (`crates/rt3ctl/tests/sim_orders.rs:31`,
   `crates/rt3ctl/tests/sim_orders.rs:1165`,
   `crates/rt3ctl/tests/sim_orders.rs:1186`,
   `crates/rt3ctl/src/orders_cmd.rs:853`.)
2. **non-blocking. Temporary-name exhaustion can be reported as a log
   appearing.** I stopped init at checkpoint publication and occupied all
   64 temporary names for its PID in the separate log directory. It
   reported that a log had appeared, although the log path had stayed
   vacant and the seq-0 checkpoint was usable. `publish_new` returns the
   same `AlreadyExists` error kind for a failed hard link and for
   preparation that exhausts the temporary names. The new diagnostic
   should identify a collision at the destination specifically. This
   required exhausting the scratch namespace, and recovery succeeded.
   (`crates/rt3ctl/src/orders_cmd.rs:363`,
   `crates/rt3ctl/src/orders_cmd.rs:696`,
   `crates/rt3ctl/src/orders_cmd.rs:733`,
   `crates/rt3ctl/src/orders_cmd.rs:748`.)
3. **non-blocking. The ACL limit overstates when an entry disappears.**
   The replacement can inherit a matching ACL from the directory. With a
   default ACL on the directory, I observed the matching entry on the
   checkpoint after replacement, while a different file-specific entry
   on the log was replaced by the inherited one. The distinction is that
   the old file's ACL is never copied and access can change even at the
   same numeric mode. The claim that copying requires a dependency is
   also too narrow. #156 lists platform calls as an option because the Rust
   standard library has no ACL API. These are wording issues within the
   owner's accepted limit. (`docs/evidence/orders-v1.md:59`,
   `crates/rt3ctl/src/orders_cmd.rs:710`,
   `crates/rt3ctl/src/orders_cmd.rs:730`.)

## Verification

- I reproduced the original #112 failure on the base. Denying writes to the
  checkpoint file left 149 bytes in the log and the checkpoint at seq 0.
  Base replay reported seq 1 and base order retry failed after restoring
  access. Current recovery advanced that pair. With independent Unix
  directory `fsync` faults, the order reported uncertainty after each
  respective publication. Recovery synced the log and its directory before
  checkpoint publication. Failing the recovery checkpoint directory sync
  left seq 1 visible. A no-op retry synced log, log directory, checkpoint
  and checkpoint directory in that order. Paused recovery excluded another
  recovery, an order and init on the shared log, and terminating the
  stopped process released the locks. The populated temporary file had mode
  `0600` before permission copying. Both replacements retained ordinary
  mode `0600`. Re-init preserved the existing pair byte for byte.
- From a seq-0 snapshot, the base and head replayed the same three-order
  history with identical state digests, including Unicode, a quote and a
  backslash in the consist, and dwell `18446744073709551615`. The exposed
  track length changed from the base's `902.3603313679027` to the original
  `902.3603313679029`. Recovery applied three orders and then zero on
  retry. For a seq-1 snapshot, replay, recovery and order entry refused a
  CRLF prefix, a CRLF suffix, a missing final LF, an extra top-level field
  and a bad suffix digest without altering either file. A base pair with
  missing sidecars reported denied directory access on recovery and still
  replayed. After sidecar creation, no-op recovery also worked with the
  directories and sidecars read-only.
- `cargo tree --offline --workspace -e features -i serde_json` showed that
  only `rt3ctl` depends on serde_json and that the feature reaches all its
  reads, including test readers. I checked the locked serde_json 1.0.154
  source. The feature changes numeric deserialization, including oversized
  integers routed through the floating-point parser. The ordinary integer
  branches and serialization are unchanged. The production readers are the
  order log, the checkpoint, and the observer's control body. The latter
  uses action strings and `as_u64` for speed and ticks
  (`crates/rt3ctl/src/observe_cmd.rs:430`). A parser comparison using the
  two actual builds confirmed the same integer acceptance and fallback inputs
  for integral, fractional, exponent and out-of-range values. The feature
  also accepts some correctly rounded finite values near the `f64` maximum
  that the old parser rejected. For example, an ignored observer property of
  `1.7976931348623158e308` no longer causes the whole body to be rejected.
  The corresponding token yields no `as_u64` value, so a speed request still
  fails and a step request can now reach its one-tick default. I found no
  regression in supported controls or persisted histories.
- `cargo test --workspace --offline` passed with the install environment
  unset. The install-backed workspace run stopped on three observer tests
  at listener startup. A direct loopback bind and the same observer launch
  on the base and head each returned “Operation not permitted”. The isolated
  install-backed `sim_orders` retry passed all 17 tests, including the fixture
  and decimal write faults. The five suites scheduled after the observer,
  apart from the separately run `sim_orders`, passed when run directly with
  the supplied fixtures. Checks requiring other saves self-skipped.
  Formatting, Clippy with warnings denied, `git diff --check` and the
  evidence skip regression passed. The install-backed evidence check passed
  in an archived copy with `RT3_TRACK_SAVE` set. Optional control and
  inventory save checks without fixtures skipped. The installation was
  read-only. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
A blocking finding remains.
