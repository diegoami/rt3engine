# PR #153 implementation review, round 2

Revision covered is `c0ee68ca1be14a87360ce58522ea7e7d965a4d18` on
`engine/112-order-commit`. Both `gh pr view 153 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same five paths.

- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `docs/evidence/orders-v1.md`
- `reviews/153-order-commit-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol)), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. I read #112 and verified that PR #153 lists it as a
closing issue. Its acceptance requires recovery after a failure between writes,
agreement about whether the order committed, at-most-once application, and
continued detection of damaged or incompatible logs.
[Issue #112](https://github.com/diegoami/rt3engine/issues/112)

## Round 1 findings

1. **Resolved on Unix.** With the log and checkpoint in separate directories,
   I injected `EIO` into each directory's `fsync` in turn. The log failure
   reported that seq 1 was written but its durability was uncertain. The log
   held one line and the checkpoint remained at seq 0. The order-entry
   checkpoint failure reported that seq 2 committed and the checkpoint was
   updated but its directory sync failed. The checkpoint held seq 2. Both
   messages directed me to recovery. The shipped mode-`0300` tests passed
   under an unprivileged account. (`crates/rt3ctl/src/orders_cmd.rs:427`,
   `crates/rt3ctl/src/orders_cmd.rs:441`,
   `crates/rt3ctl/tests/sim_orders.rs:866`,
   `crates/rt3ctl/tests/sim_orders.rs:905`.)
2. **Resolved on Unix.** After a failed log directory sync, I traced recovery
   syncing the log and its directory before it synced the replacement
   checkpoint and checkpoint directory. I injected `EIO` into that last
   sync. Recovery reported an advanced checkpoint of uncertain durability.
   The next recovery returned `recovered: 0` and synced the log, log
   directory, checkpoint and checkpoint directory in that order. Windows
   recovery has a separate failure in finding 3.
   (`crates/rt3ctl/src/orders_cmd.rs:599`,
   `crates/rt3ctl/src/orders_cmd.rs:718`.)
3. **Resolved for the three round-one byte mutations.** With a lagging
   checkpoint, order entry and recovery both rejected CRLF in the committed
   prefix, CRLF in the suffix, and an unterminated suffix. The checkpoint
   bytes stayed unchanged. Prefix hashing now uses the original bytes and
   the ahead diagnostic consults the recovery verifier. Finding 1 covers
   a regression introduced by that verifier.
   (`crates/rt3ctl/src/orders_cmd.rs:398`,
   `crates/rt3ctl/src/orders_cmd.rs:527`,
   `crates/rt3ctl/tests/sim_orders.rs:939`.)
4. **Partially resolved.** Re-initializing an existing pair with the
   checkpoint directory at mode `0555` refused to replace the history and
   preserved its log. Two identical destination arguments were rejected.
   Init can still overwrite a log created after its existence check,
   as reproduced in finding 2. The checkpoint-first ordering leaves a
   recoverable seq-0 checkpoint on a log creation failure. See finding 5
   for replay after that failure.
   (`crates/rt3ctl/src/orders_cmd.rs:331`,
   `crates/rt3ctl/src/orders_cmd.rs:343`.)
5. **Resolved for the original race on the same checkpoint path.** I paused
   recovery before checkpoint rename. Both a second recovery and a new order
   were refused. After killing the holder, recovery succeeded without
   deleting the sidecar. Different checkpoint arguments can still bypass
   serialization for a shared log, as in finding 2.
   (`crates/rt3ctl/src/orders_cmd.rs:393`,
   `crates/rt3ctl/src/orders_cmd.rs:599`,
   `crates/rt3ctl/src/orders_cmd.rs:726`.)
6. **Partially resolved.** The 255-byte filename test passed. Both files
   finished at mode `0600` under umask `022`, and temporary files use
   exclusive creation. Finding 4 shows that the temporary file contains
   the data before those permissions are applied.
   (`crates/rt3ctl/src/orders_cmd.rs:661`,
   `crates/rt3ctl/src/orders_cmd.rs:682`,
   `crates/rt3ctl/tests/sim_orders.rs:1091`.)
7. **Resolved for the reported POSIX-shell case.** With spaces and an
   apostrophe in the paths, I copied the printed recovery command into
   `sh` and it recovered one order. Replay succeeded and the log still
   contained one line. The ahead diagnostic now says it appended nothing
   and tells the user to verify state before resubmitting an order whose
   result was unknown. The advice still assumes a POSIX shell.
   (`crates/rt3ctl/src/orders_cmd.rs:401`,
   `crates/rt3ctl/src/orders_cmd.rs:767`.)
8. **Resolved as documentation.** Recovery against an independently
   initialized pair's log still succeeded when the starting state matched.
   The docs now describe why compatible histories are indistinguishable
   and what the prefix and replay checks detect.
   (`docs/evidence/orders-v1.md:109`.)

## Findings

1. **blocking. Recovery and replay reject an order the CLI wrote.**
   Initialize two stations and issue `sim build-track --from 0 --to 1
   --length 902.3603313679029`. Both base and PR write that exact decimal
   and return success. With a saved seq-0 checkpoint, base replay returned
   seq 1 for both logs. PR replay and recovery returned “order line 1 is
   not in the form the order commands write” for both. I also reproduced
   #112 directly on the PR with this length. At mode `0555` the checkpoint
   directory prevents the checkpoint replacement, leaving seq 0 and one
   committed log line. After restoring permissions, the same order gives
   a mismatch and the prescribed recovery still rejects the line. The
   parsed JSON number can serialize to a different decimal, so
   parsing and serializing a generic `Value` is an unsafe test of the
   writer's output. Preserve raw-prefix and complete-line validation and
   make every valid writer-produced line recoverable, including lines
   already written by the base. Add the failing decimal to the restart
   test. In the other direction, the current check also accepted a
   compact, sorted line with an added top-level `"extra":1`; the state
   digest does not cover that field. Define what the suffix check validates
   and align the claim in the docs with that check.
   (`crates/rt3ctl/src/orders_cmd.rs:416`,
   `crates/rt3ctl/src/orders_cmd.rs:545`,
   `crates/rt3ctl/src/orders_cmd.rs:562`,
   `crates/rt3ctl/tests/sim_orders.rs:664`,
   `docs/evidence/orders-v1.md:88`.)

2. **blocking. Protect the log at publication and serialize writers that
   target it.** I paused `sim init --checkpoint A --log L` immediately
   before its log rename. While it was paused, `sim init --checkpoint B
   --log L` succeeded and an order on B/L committed seq 1. Resuming the
   first init returned success and replaced L with zero bytes. Recovery
   on B/L then rejected a zero-line log at seq 1. The sidecar only keys
   on the checkpoint, and init's existence check is separate from the
   replacing rename. Publish new files without replacing a destination
   that appeared in the interim, and serialize mutations that share a
   destination. The basename key also distinguishes `Checkpoint.json`
   from `checkpoint.json` on a case-insensitive filesystem, so those two
   spellings of the same checkpoint get different locks. The same
   case-sensitive comparison in init can miss two spellings of one new
   destination. The race was reproduced on Linux with two different
   checkpoint names. The case-alias consequences follow from inspection
   and Windows path rules. (`crates/rt3ctl/src/orders_cmd.rs:334`,
   `crates/rt3ctl/src/orders_cmd.rs:359`,
   `crates/rt3ctl/src/orders_cmd.rs:672`,
   `crates/rt3ctl/src/orders_cmd.rs:726`,
   `crates/rt3ctl/src/orders_cmd.rs:758`,
   `docs/evidence/orders-v1.md:97`.)
   [Windows case sensitivity](https://learn.microsoft.com/en-us/windows/wsl/case-sensitivity)

3. **blocking. Windows recovery opens files with insufficient access to
   sync them.** `sync_existing` opens a read-only handle and calls
   `sync_all`. Rust calls `FlushFileBuffers` on Windows, which requires
   write access. Recovery of a normal pair reaches that call on the
   existing log before checkpoint advancement. The seq-0 missing-log
   path reaches it on the checkpoint instead. This follows from the
   platform API and Rust implementation. Native Windows execution was
   unavailable. Verify both roll-forward and a no-op retry on Windows.
   The documentation should explicitly limit the Windows guarantee to
   process restart with the files still visible. The unconditional
   durability ordering claim is unsupported there because directory
   sync is skipped. The displayed recovery command also uses POSIX
   quoting for Windows paths, which `cmd.exe` does not interpret as
   quoted arguments. Give Windows users usable recovery syntax or list
   the paths separately. (`crates/rt3ctl/src/orders_cmd.rs:604`,
   `crates/rt3ctl/src/orders_cmd.rs:626`,
   `crates/rt3ctl/src/orders_cmd.rs:709`,
   `crates/rt3ctl/src/orders_cmd.rs:718`,
   `crates/rt3ctl/src/orders_cmd.rs:777`,
   `docs/evidence/orders-v1.md:54`,
   `docs/evidence/orders-v1.md:63`.)
   [Rust Windows file implementation](https://github.com/rust-lang/rust/blob/master/library/std/src/sys/fs/windows.rs#L386)
   [Rust File::open documentation](https://doc.rust-lang.org/std/fs/struct.File.html#method.open)
   [Microsoft FlushFileBuffers documentation](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers)

4. **blocking. Keep the replacement private while it is being written.**
   Under umask `022` I paused the order at the first `fchmod`. The
   replacement for the mode-`0600` log was already populated and had mode
   `0644`. Continuing set mode `0600` on the final files, which is all
   the shipped regression checks. A process stopping before the permission
   change can leave that temporary file behind. Create it with restrictive
   access before writing data, then preserve the destination's intended
   permissions on publication. (`crates/rt3ctl/src/orders_cmd.rs:665`,
   `crates/rt3ctl/src/orders_cmd.rs:682`,
   `crates/rt3ctl/tests/sim_orders.rs:1097`,
   `docs/evidence/orders-v1.md:54`.)

5. **non-blocking. Replay disagrees about a partial init.** I denied writes
   to the log directory and initialized fresh paths. After restoring
   permissions, `sim recover` returned `seq: 0, recovered: 0`, and the
   first order succeeded. Replay before that order failed with “No such
   file or directory.” Replay still uses `fs::read` directly while the
   writers use `read_log`, so the docs' missing-log and command-agreement
   claims overstate what works. Test replay in the partial-init case and
   make missing-log handling consistent. (`crates/rt3ctl/src/orders_cmd.rs:359`,
   `crates/rt3ctl/src/orders_cmd.rs:480`,
   `crates/rt3ctl/src/orders_cmd.rs:503`,
   `crates/rt3ctl/tests/sim_orders.rs:1065`,
   `docs/evidence/orders-v1.md:88`,
   `docs/evidence/orders-v1.md:104`.)

6. **non-blocking. Preserve the actionable lock error.** On a base-created
   pair with a checkpoint directory at mode `0555`, the first recovery
   failed with “cannot open the lock file: No such file or directory.”
   With a sidecar already present, the same no-op recovery succeeded
   under those permissions. The fallback read open masks the original
   permission denial when a sidecar cannot be created. Preserve the write
   error when both opens fail and explain the directory access required
   for the first invocation. The sidecar remains after exit and can be
   reused. The kernel lock itself was released after `SIGKILL`.
   (`crates/rt3ctl/src/orders_cmd.rs:735`,
   `docs/evidence/orders-v1.md:97`.)

## Verification

- `cargo test --workspace --offline`, `cargo fmt --all -- --check`, and
  `cargo clippy --offline --workspace --all-targets -- -D warnings`
  passed. Separately ran `cargo test --offline -p rt3ctl --test sim_orders
  -- --nocapture` with the supplied read-only install and save. All 15
  tests passed, including the fixture and permission cases. The evidence
  regeneration/check script was outside this run because it writes
  temporary files beside the checked-in evidence.
- The shipped write-failure tests check both pre-rename and post-rename
  outcomes, including the messages, visible bytes, restart and subsequent
  order entry. The post-rename tests verify eventual success and sequence
  counts. They would also pass if recovery omitted the syncs, since they
  restore directory access before the retry and do not observe its syncs.
  The separate `EIO` trace verified ordering and the retry syncs for this
  revision. The shipped locking test uses one checkpoint basename and
  cannot catch the shared-log race.
- Built the base and head into separate private Cargo target directories.
  In addition to the failing decimal, replayed logs from both versions
  containing a track at length `120.125`, a consist with escaped quotes,
  Unicode and a backslash in its names, and a schedule with dwell
  `18446744073709551615`. The PR replayed all three lines from seq 0
  for both logs. Top-level help lists the recovery command.
- Fault injection, test pairs and permission changes were confined to
  scratch files. I restored permissions used for the probes. Native
  Windows behavior was reviewed against platform APIs. No emulator or
  oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
