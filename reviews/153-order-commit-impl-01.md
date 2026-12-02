# PR #153 implementation review, round 1

Revision covered is `f07af88a18ba0eed26983773d47ec5a688d853a6` on
`engine/112-order-commit`. Both `gh pr view 153 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same four paths.

- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `docs/evidence/orders-v1.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. PR #153 lists #112 as a closing issue. Its acceptance
requires restart and recovery after a failure between writes, agreement on
whether the order committed, at-most-once application, and continued
detection of damaged or unrelated logs.
[Issue #112](https://github.com/diegoami/rt3engine/issues/112)

## Findings

1. **blocking. Account for a successful rename followed by failed directory
   sync.** The helper returns the same error before and after rename. With the
   log and checkpoint in separate directories, I set the log directory to
   mode `0300` as a non-root user. The log replacement succeeded and opening
   the directory for sync failed. The exit-1 message said “the order was not
   committed”, but the log contained seq 1 and recovery applied it. Making the
   checkpoint directory `0300` instead produced “the checkpoint was not
   updated” even though it held seq 1 and recovery reported `recovered: 0`.
   Directly injecting `EIO` at each directory `fsync` reproduced both
   outcomes. Distinguish failures before replacement from a visible replacement
   whose durability is uncertain, give retry guidance for each, and correct
   the helper comment and the guarantees in the evidence.
   (`crates/rt3ctl/src/orders_cmd.rs:397`,
   `crates/rt3ctl/src/orders_cmd.rs:403`,
   `crates/rt3ctl/src/orders_cmd.rs:558`,
   `crates/rt3ctl/src/orders_cmd.rs:576`,
   `docs/evidence/orders-v1.md:53`.)

2. **blocking. Make recovery enforce the same durability order as order
   entry.** After I injected a failed log directory sync, recovery synced
   only the new checkpoint and its directory. The same gap exists after a
   process stops between log rename and directory sync. On separate
   filesystems, the checkpoint can become durable while the earlier log
   rename is still vulnerable to power loss. Also, after I injected a
   checkpoint directory sync failure during recovery, a second recovery
   returned success with `recovered: 0` and performed no sync at all. The
   successful retry leaves that earlier sync failure unresolved. Establish
   log durability before advancing the checkpoint and make a successful
   retry establish checkpoint durability even when the visible files
   already agree. The missing syncs were observed at runtime. Power-loss
   consequences follow from the order of those operations.
   (`crates/rt3ctl/src/orders_cmd.rs:533`,
   `crates/rt3ctl/src/orders_cmd.rs:543`,
   `crates/rt3ctl/src/orders_cmd.rs:580`,
   `docs/evidence/orders-v1.md:64`,
   `docs/evidence/orders-v1.md:73`.)

3. **blocking. Verify the raw log prefix and use the same validation for
   recovery and the ahead diagnostic.** Starting at a seq-1 checkpoint
   with a valid seq-2 log, I changed the first line terminator from LF to
   CRLF. Recovery accepted the changed committed prefix because
   `str::lines()` strips the CR and the verifier reconstructs LF before
   hashing. Recovery then hashed the original bytes into the checkpoint.
   The second recovery failed with “prefix does not match”. Changing only
   the suffix terminator to CRLF also yielded a successful first recovery
   and a rejected second one. Removing the suffix's final LF yielded
   “those orders are committed” and a recovery instruction from order
   entry, then “does not end with a complete line” from recovery. Hash
   the original prefix bytes and make the ahead diagnostic share the
   recovery validation. Every accepted log should pass the same checks
   when immediately recovered again.
   (`crates/rt3ctl/src/orders_cmd.rs:363`,
   `crates/rt3ctl/src/orders_cmd.rs:470`,
   `crates/rt3ctl/src/orders_cmd.rs:477`,
   `crates/rt3ctl/src/orders_cmd.rs:537`,
   `crates/rt3ctl/src/orders_cmd.rs:544`.)

4. **blocking. Prevent failed initialization from erasing an existing order
   history.** I initialized a pair, committed seq 1, removed write
   permission from the checkpoint directory, and ran `sim init` again
   with the same paths. It durably replaced the log with an empty file
   before failing to replace the checkpoint. Recovery then refused the
   seq-1 checkpoint with a zero-line log. This destructive ordering also
   existed on the base, and the new write protocol leaves it in place.
   With fresh paths a partial init is retryable, but a failed re-init
   destroys the only order history. Protect existing histories during
   initialization. Also reject identical destinations before writing.
   Passing the same path for both arguments returned success and immediately
   produced an unusable pair.
   (`crates/rt3ctl/src/orders_cmd.rs:329`,
   `crates/rt3ctl/src/orders_cmd.rs:331`,
   `docs/evidence/orders-v1.md:10`.)

5. **blocking. Prevent recovery from replacing a newer checkpoint.** I
   paused recovery immediately after it wrote its temporary seq-1
   checkpoint and before rename. A second recovery completed, then
   `buy-train` successfully committed seq 2. Resuming the paused recovery
   replaced the seq-2 checkpoint with seq 1, returned success, and left the
   next order requiring recovery again. The new mutating command needs to
   serialize with other writers or otherwise reject a stale replacement.
   With serialized calls and a valid LF log, replay starts after the
   checkpoint sequence and the successful second recovery applies zero
   lines.
   (`crates/rt3ctl/src/orders_cmd.rs:357`,
   `crates/rt3ctl/src/orders_cmd.rs:533`,
   `crates/rt3ctl/src/orders_cmd.rs:543`,
   `crates/rt3ctl/src/orders_cmd.rs:580`.)

6. **blocking. Preserve file permissions when replacing existing files.**
   Under umask `022`, a successful order changed both files from `0600` to
   `0644`. The same test on the base preserved `0600`. Use a new,
   exclusively created temporary file and preserve the intended restrictions
   when replacing a file. The temporary filename also expands the entire
   destination basename. A valid 255-byte log name worked on the base and
   failed at init with `ENAMETOOLONG` on the PR.
   (`crates/rt3ctl/src/orders_cmd.rs:571`,
   `crates/rt3ctl/src/orders_cmd.rs:577`,
   `crates/rt3ctl/src/orders_cmd.rs:580`.)

7. **blocking. Keep the recovery instruction usable and distinguish the
   refused invocation from earlier committed orders.** The suggested
   command is split by a shell when either path contains spaces, as in my
   permission repro under a temporary directory with spaces. The ahead
   diagnostic also tells the user to “then retry”. If the invocation was
   itself a retry of the order whose result was lost, following that
   advice after recovery records the same logical order again. I reproduced
   this with a failed checkpoint write and two identical track orders at
   seq 1 and seq 2. Say that
   this invocation appended nothing and tell the user to check the
   recovered state before resubmitting an order whose result was unknown.
   Render the arguments with appropriate quoting or show the actual paths
   separately from a command template.
   (`crates/rt3ctl/src/orders_cmd.rs:369`,
   `crates/rt3ctl/src/orders_cmd.rs:403`.)

8. **non-blocking. State the limit of unrelated-log detection.** I created
   two independent pairs with identical stations, committed a track to the
   second pair and recovered the first checkpoint against the second log.
   It accepted the order. The v1 format binds the checkpoint to a history
   by the prefix hash and replayable state. Independent histories with an
   identical starting state and prefix have no distinguishing identity in
   this format. Recovery detects incompatible histories and damaged
   content subject to the checks above. If #112 requires origin identity
   even for otherwise compatible histories, v1 lacks the necessary pair
   identifier.
   (`crates/rt3ctl/src/orders_cmd.rs:329`,
   `crates/rt3ctl/src/orders_cmd.rs:477`,
   `crates/rt3ctl/src/orders_cmd.rs:498`,
   `docs/evidence/orders-v1.md:64`.)

## Verification

- Exported the base and reviewed revision into separate temporary trees,
  copied the PR's test file to the base, and built with separate Cargo
  target directories. With the supplied install and fixture, ran
  `cargo test --offline -p rt3ctl --test sim_orders -- --nocapture` on the
  base first. Seven passed and three failed. The two permission tests
  reached their failure assertions. Directory write denial blocks creation
  of the replacement temporary file on the PR, while the base can still
  write to an existing writable file. The damaged-log test failed because
  the base lacks `sim recover`. Independently confirmed the original
  defect on the base by making the checkpoint file itself read-only. The
  first order failed, the log held 149 bytes, and retry after restoring
  permissions reported a mismatch. All 10 tests passed on the PR,
  including the fixture test, without the permission-test skips.
- The shipped fault cases exercise temporary-file creation failure before
  either rename. They verify the unchanged bytes on that side, and the
  checkpoint case verifies restart, a second recovery at the same sequence,
  replay from seq 0, and a subsequent order. A pre-rename create, write,
  file sync or rename failure leaves the destination in place when the
  temporary path refers to a separate file. Stopping after a durable log
  rename and before checkpoint rename leaves a recoverable lag. Stopping
  after checkpoint rename can leave either checkpoint version before its
  directory sync, with recovery from the older version safe once log
  durability is established. Add post-rename fault coverage so the suite
  can catch the reporting and ordering failures above.
- Top-level `rt3ctl --help` shows the correct recovery syntax.
  `sim recover --help` prints that syntax as part of the existing
  unknown-option handling and exits with an error.
- Rust documents that `std::fs::rename` can replace an existing regular
  file on Windows, subject to filesystem support and permissions. An
  existing destination alone is no reason for the next order to fail.
  Native Windows execution was unverified. The Windows branch skips the
  directory sync, so the docs should explicitly limit the Windows
  guarantee to process restart with the files still visible and explain
  that the implementation establishes no durable ordering across power
  loss. [Rust rename documentation](https://doc.rust-lang.org/stable/std/fs/fn.rename.html)
  [Microsoft MoveFileExW documentation](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw)
- Workspace formatting and Clippy passed. Runtime tests were limited to
  the order integration suite and the targeted CLI reproductions. All
  scratch files and fault injection were outside the checkout. No emulator
  or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
