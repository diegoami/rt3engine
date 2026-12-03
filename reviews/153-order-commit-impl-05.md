# PR #153 implementation review, round 5

Revision covered is `ae85e0eeee6103f3975df258df68dcbb45f71ac1` on
`engine/112-order-commit`. Both `gh pr view 153 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same nine paths.

- `crates/rt3ctl/Cargo.toml`
- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `docs/evidence/orders-v1.md`
- `reviews/153-order-commit-impl-01.md`
- `reviews/153-order-commit-impl-02.md`
- `reviews/153-order-commit-impl-03.md`
- `reviews/153-order-commit-impl-04.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I checked the four prior rounds and confirmed that the PR
lists #112 as a closing issue. #112 requires recovery after a failed
checkpoint write, agreement about the outcome, at-most-once application,
and detection of incompatible or damaged logs. The 2026-12-03 owner
decisions require the float fix, accept ACL preservation as a documented
limit, and require all three round 4 findings to be addressed. #156 tracks
ACLs, lock-key aliases and Windows quoting.
[Issue #112](https://github.com/diegoami/rt3engine/issues/112),
[round 4 owner decision](https://github.com/diegoami/rt3engine/pull/153#issuecomment-7363046780),
[round 5 owner decision](https://github.com/diegoami/rt3engine/pull/153#issuecomment-7363845579),
[issue #156](https://github.com/diegoami/rt3engine/issues/156).

## Round 4 findings

1. **Resolved.** I ran the full `sim_orders` test binary 32 times with
   eight test threads, then 32 times with one test thread, using a fresh
   temporary directory each time. All runs passed, as did the fixture-backed
   run. The round 4 binary also passed a fresh set of 32 parallel runs. I
   reproduced the lock lifetime directly. A stopped forked child held the
   parent's open file description, and dropping the parent's handle left
   recovery blocked until the child exited. An explicit
   unlock let recovery proceed while the child was still stopped. The
   regression now explicitly unlocks after checking that both order entry
   and recovery refuse a held lock. Its final build succeeds.
   (`crates/rt3ctl/tests/sim_orders.rs:1165`,
   `crates/rt3ctl/tests/sim_orders.rs:1186`,
   `crates/rt3ctl/src/orders_cmd.rs:850`.)
2. **Resolved.** I paused init at checkpoint publication and occupied all
   64 temporary names for its PID in the separate log directory. Round 4's
   binary still claimed a log had appeared. Round 5 reported “no free
   temporary file name,” left the log path vacant, and explained that the
   seq-0 checkpoint was usable. Exhausting the 64 permission-probe names
   likewise reported “no free probe file name.” Both partial pairs
   recovered at seq 0 and accepted their first order at seq 1. In a separate
   run paused at the log hard link, a second init with the same log was
   refused. I placed an incompatible log at the destination before resuming.
   Init reported the collision, preserved the existing bytes, and left a
   seq-0 checkpoint. Recovery rejected the incompatible log.
   (`crates/rt3ctl/src/orders_cmd.rs:363`,
   `crates/rt3ctl/src/orders_cmd.rs:697`,
   `crates/rt3ctl/src/orders_cmd.rs:733`,
   `crates/rt3ctl/src/orders_cmd.rs:755`,
   `crates/rt3ctl/src/orders_cmd.rs:1207`.)
3. **Resolved within the owner's documented limit.** On ext4 the base
   preserved both file-specific access ACLs, and the current replacement
   dropped them when the directories had no defaults. With a matching
   default on each directory, the replacement checkpoint retained the
   matching entry by inheritance, and the log's different entry
   was replaced by the inherited one. Both replacements stayed at numeric
   mode `0640`. I inspected the ACL entries through the kernel xattr API
   because the sandbox maps one UID and one GID. The documentation
   distinguishes original ACLs from inherited ACLs and identifies platform
   calls as an option for copying them. The case-sensitive basename
   collision still reproduces, and a quoted POSIX recovery command worked
   with spaces and apostrophes in the paths. The Windows alias and quoting
   cases remain tracked in #156.
   (`docs/evidence/orders-v1.md:54`,
   `crates/rt3ctl/src/orders_cmd.rs:709`,
   `crates/rt3ctl/src/orders_cmd.rs:809`,
   `crates/rt3ctl/src/orders_cmd.rs:895`.)

## Findings

No new findings.

## Verification

- I reproduced #112 on the merge base. A read-only checkpoint left one
  149-byte committed log line and a seq-0 checkpoint. Base replay showed
  seq 1 and base order retry failed after write access was restored. The
  reviewed CLI recovered the pair and applied zero orders on retry. I
  independently denied directory writes for each long decimal,
  `2.0118345022201534` and `902.3603313679029`. Each failure reported
  seq 1 committed. A second order attempt appended nothing, replay showed
  the original decimal, recovery advanced once without changing the log
  bytes, and a subsequent train purchase reached seq 2. Both base-written
  checkpoints loaded and both base-written logs replayed and recovered
  from seq 0. Running the shipped decimal test in a scratch copy with
  only `float_roundtrip` disabled reproduced the seq-1 state-hash failure
  at `2.0118345022201534`.
  (`crates/rt3ctl/src/orders_cmd.rs:406`,
  `crates/rt3ctl/src/orders_cmd.rs:620`,
  `crates/rt3ctl/tests/sim_orders.rs:1203`.)
- Separate directory `fsync` faults after log and checkpoint publication
  produced diagnostics matching the visible files. I observed log and
  log-directory sync before recovery advanced the checkpoint. I then
  failed the checkpoint-directory sync during recovery. The next
  invocation reported zero recovered and synced the log, log directory,
  checkpoint and checkpoint directory in that order. A paused recovery
  excluded another recovery, an order and an init sharing the log.
  Terminating it released the locks. A populated staging file had mode
  `0600` before permission copying, both published files retained mode
  `0600`, and re-init preserved the existing pair byte for byte.
  (`crates/rt3ctl/src/orders_cmd.rs:443`,
  `crates/rt3ctl/src/orders_cmd.rs:620`,
  `crates/rt3ctl/src/orders_cmd.rs:709`,
  `crates/rt3ctl/src/orders_cmd.rs:823`.)
- Base and head replayed the same three-order history to the same state
  digest, including Unicode, a quote and a backslash in the consist, and
  dwell `18446744073709551615`. The head exposed the original track
  length `902.3603313679029`. The base exposed `902.3603313679027`.
  Recovery applied three orders and then zero on retry. From a seq-1
  checkpoint, replay, recovery and order entry refused a changed CRLF
  prefix, a CRLF suffix, a missing final LF, an extra top-level log
  field and a wrong suffix state digest. Both files retained their bytes
  in each case. Replay still worked with read-only directories and no
  sidecars. No-op recovery worked once its sidecars had been created,
  including when the directories and sidecars were read-only.
  (`crates/rt3ctl/src/orders_cmd.rs:511`,
  `crates/rt3ctl/src/orders_cmd.rs:533`,
  `crates/rt3ctl/src/orders_cmd.rs:833`.)
- `cargo tree --offline --workspace -e features -i serde_json` showed
  that only `rt3ctl` depends on serde_json and that `float_roundtrip`
  reaches its production and test readers. I traced the locked 1.0.154
  source and compared `from_str` and `from_slice` with and without the
  feature. It changes parsing of decimals, exponents and oversized
  integers routed through the floating-point parser. Ordinary integer
  parsing and serialization are unchanged. Production reads are the log,
  the checkpoint and the observer control body. The latter uses strings
  for actions and `as_u64` for speed and ticks. The probe preserved
  integer acceptance for normal values through `u64::MAX`, and fractions,
  exponents and out-of-range integers still yielded no `as_u64`. A token
  such as `1.7976931348623158e308` now rounds to finite `f64::MAX` where
  the base rejected it. A control body can therefore reach dispatch with
  such a token in an ignored property, and `step` can reach the existing
  one-tick default when given that token as its ticks. `speed` still
  rejects it as its value, and values beyond the finite rounding range
  still fail JSON parsing. The other readers are test-side parses of CLI
  reports and order files. I found no regression in supported controls or
  writer-produced histories.
  (`crates/rt3ctl/Cargo.toml:12`,
  `crates/rt3ctl/src/orders_cmd.rs:560`,
  `crates/rt3ctl/src/orders_cmd.rs:933`,
  `crates/rt3ctl/src/observe_cmd.rs:430`.)
- The install-free workspace run passed 191 tests. The isolated
  install-backed `sim_orders` run passed all 17 tests, including the
  populated save and the checkpoint write faults. The install-backed
  workspace run passed the suites before the observer and stopped when
  three observer tests could not start a listener in this sandbox. A direct loopback bind and the same observer launch on the
  base and head each returned “Operation not permitted”. The five other
  CLI suites scheduled after the observer passed when run directly with
  the supplied fixtures. Checks that need additional saves self-skipped.
- Formatting, Clippy with warnings denied, `git diff --check`, the evidence
  skip regression, and the install-backed evidence check passed. The PR's
  CI `check` passed. Native Windows behavior was reviewed by inspection.
  I kept the installation read-only and used scratch copies for fault
  injection and fixture output. No emulator or oracle was started.
  [CI check](https://github.com/diegoami/rt3engine/actions/runs/47009125475/job/143922085308).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #153 (merge `4081e06`) on this clean round, closing #112. The
owner decided both extra rounds (PR comments of 2026-12-03): round 4 after
round 3, and round 5 after round 4. CI `check` green on the head. `make
fmt`, `make clippy` and `make test` with RT3_HOME and RT3_TRACK_SAVE set,
on a private target directory: exit 0, 191 passed and 0 failed; 32
parallel `cargo test -p rt3ctl` runs passed. #112's acceptance items, as
the PR body ticks them, are met. Left open: the stated limits in #156 (no
copy of ACLs or extended attributes on replace, case-folded lock keys,
Windows quoting), and native Windows execution, which was not run.

— Claude Opus 5.5 (claude-opus-5-5), implementer
