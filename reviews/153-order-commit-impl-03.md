# PR #153 implementation review, round 3

Revision covered is `7c95c0d4b19fe207cb4c0648d7d45183da5e2132` on
`engine/112-order-commit`. Both
`gh pr view 153 --repo diegoami/rt3engine --json headRefOid,files` and
`git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same six paths.

- `crates/rt3ctl/src/main.rs`
- `crates/rt3ctl/src/orders_cmd.rs`
- `crates/rt3ctl/tests/sim_orders.rs`
- `docs/evidence/orders-v1.md`
- `reviews/153-order-commit-impl-01.md`
- `reviews/153-order-commit-impl-02.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. I read #112. Its acceptance requires recovery after
a failure between writes, agreement about whether the order committed,
at-most-once application, and continued detection of damaged or unrelated
logs. The separate GitHub query for closing references failed to connect.
[Issue #112](https://github.com/diegoami/rt3engine/issues/112)

## Round 2 findings

1. **Partially resolved.** The previous canonical JSON comparison is gone.
   At `902.3603313679029` recovery succeeded after the checkpoint write
   failed and replay succeeded from seq 0. I also generated the line with
   the base. Round 2 rejected that log and this revision replayed it.
   An extra top-level field is refused. Finding 1 reproduces a valid
   decimal that still prevents recovery because parsing changes the
   replayed state. (`crates/rt3ctl/src/orders_cmd.rs:545`,
   `crates/rt3ctl/src/orders_cmd.rs:574`,
   `crates/rt3ctl/tests/sim_orders.rs:1195`.)
2. **Resolved for the reproduced shared-log race and ordinary case
   variants.** I paused init for A/L at final log publication. Init for B/L
   was refused on the shared log lock. I created L independently while
   the first init was stopped. The resumed hard link failed with
   `EEXIST` and preserved L byte for byte. Paused recovery also excluded
   a second recovery, a new order and init with a different checkpoint
   on that log. The lock key lowercases the basename and init compares
   lowercased names within canonical parents. Finding 4 covers the
   limits of that naming rule.
   (`crates/rt3ctl/src/orders_cmd.rs:334`,
   `crates/rt3ctl/src/orders_cmd.rs:687`,
   `crates/rt3ctl/src/orders_cmd.rs:803`,
   `crates/rt3ctl/src/orders_cmd.rs:817`.)
3. **Resolved in the file-open code and the documented restart guarantee.
   Native Windows execution remains unverified.** Both the existing-log
   sync before roll-forward and the existing-checkpoint sync on a no-op
   retry use the helper that requests write access on Windows. The docs
   explicitly scope Windows to restart with the files still visible and
   the printed command now double-quotes paths for ordinary Windows
   pathnames with spaces. Finding 5 covers shell expansion of some
   valid pathnames. The Rust sysroot in this environment lacks
   `rust-src` and local HTML docs. I checked the current branches of
   the helper against the platform requirement recorded in round 2.
   (`crates/rt3ctl/src/orders_cmd.rs:616`,
   `crates/rt3ctl/src/orders_cmd.rs:639`,
   `crates/rt3ctl/src/orders_cmd.rs:779`,
   `crates/rt3ctl/src/orders_cmd.rs:789`,
   `docs/evidence/orders-v1.md:67`.)
4. **Resolved for temporary-file creation and ordinary Unix modes.**
   Under umask `022`, I stopped the order at the first `fchmod`. The
   populated temporary log was already mode `0600`. After resuming,
   both final files kept mode `0600`. The creation unit test and the
   long-basename and mode integration test passed. Finding 2 covers
   effective permissions on publication for existing ACLs.
   (`crates/rt3ctl/src/orders_cmd.rs:699`,
   `crates/rt3ctl/src/orders_cmd.rs:723`,
   `crates/rt3ctl/src/orders_cmd.rs:1201`,
   `crates/rt3ctl/tests/sim_orders.rs:1137`.)
5. **Resolved.** Init with a pre-existing sidecar and a log directory
   denied writes left only the seq-0 checkpoint. The integration test
   verified replay and recovery at seq 0 and the first order at seq 1
   after restoring access. With no sidecar in that directory, init
   refused before publishing either member of the pair. Replay now uses
   the common missing-log reader.
   (`crates/rt3ctl/src/orders_cmd.rs:484`,
   `crates/rt3ctl/src/orders_cmd.rs:507`,
   `crates/rt3ctl/tests/sim_orders.rs:1083`.)
6. **Resolved.** On a base-created pair with no sidecars, recovery with
   the log directory at `0555` printed the original permission denial
   and explained the first-use directory access requirement. Replay
   succeeded while the directory was read-only. With existing sidecars
   at `0444` and both directories at `0555`, Unix no-op recovery
   succeeded. Killing a stopped recovery released both locks, and the
   next recovery advanced the checkpoint with the same sidecars still
   in place. (`crates/rt3ctl/src/orders_cmd.rs:827`,
   `docs/evidence/orders-v1.md:113`.)

## Findings

1. **blocking. A valid track length can still leave a committed order
   unrecoverable.** Initialize two stations, deny writes to the
   checkpoint directory after init, then run `sim build-track --from 0
   --to 1 --length 2.0118345022201534`. The command exits 1 and reports
   that seq 1 was committed. After restoring directory access the
   checkpoint is still at seq 0, the log holds the original number,
   `sim recover` and `sim replay` both report a replayed state hash
   mismatch, and another order is refused. The CLI parses the argument
   as an `f64`, while the default JSON parser moves this decimal up one
   `f64` step across the `f32` geometry rounding boundary. The canonical
   state distance changes from `2.011834` to `2.011835`. The underlying
   parse issue predates the PR. I reproduced it in base replay and in
   this revision's loading of a normally completed base checkpoint. It
   directly prevents the recovery required by #112 after the same
   between-writes fault. In a scratch build with serde_json's
   `float_roundtrip` enabled, the existing failed pair replayed,
   recovered one order, recovered zero on retry, and accepted the next
   order at seq 2. That build also read the existing base checkpoint.
   The shipped decimal test catches reserialization comparisons, but
   its geometry stays on the same side of the rounding boundary.
   (`crates/rt3ctl/src/orders_cmd.rs:141`,
   `crates/rt3ctl/src/orders_cmd.rs:418`,
   `crates/rt3ctl/src/orders_cmd.rs:551`,
   `crates/rt3ctl/src/orders_cmd.rs:579`,
   `crates/rt3ctl/src/orders_cmd.rs:926`,
   `crates/rt3ctl/tests/sim_orders.rs:1195`,
   `docs/evidence/orders-v1.md:98`.)
2. **blocking. Replacing a file can broaden its effective permissions.**
   On Linux I set a POSIX access ACL on both files with mode `0640`,
   a readable named-user entry, a group mask of read, and zero access
   for the owning group. The base preserved the ACLs when committing
   a track order. This revision removed both ACLs, leaving plain
   `0640` with read access for the owning group. The identical
   numeric mode masks the change. The new private temporary file
   protects contents while writing, then `set_permissions` copies
   mode bits and the replacement inode loses the original access ACL.
   Publication needs to preserve effective access restrictions or
   refuse the order before publishing the log if either destination’s
   restrictions cannot be preserved.
   (`crates/rt3ctl/src/orders_cmd.rs:674`,
   `crates/rt3ctl/src/orders_cmd.rs:699`,
   `crates/rt3ctl/tests/sim_orders.rs:1137`,
   `docs/evidence/orders-v1.md:54`.)
3. **non-blocking. Init can report a usable pair when its log exists and
   is incompatible.** In the late-appearance probe in round 2 finding
   2 above, init preserved the existing log but printed “The pair is
   usable as it is”. Recovery refused that log. Distinguish an occupied
   destination from the missing-log case. With regular CLI writers,
   the shared lock already prevents the reported race.
   (`crates/rt3ctl/src/orders_cmd.rs:363`,
   `crates/rt3ctl/src/orders_cmd.rs:687`.)
4. **non-blocking. The lock key is a basename convention.** On ext4,
   init refused distinct destinations `data` and `DATA`. The base
   initialized them and this revision could replay the resulting pair.
   A different basename works around the false conflict. Lowercasing
   also leaves aliases other than simple case differences outside
   the documented serialization proof, such as a Windows short name
   for a long name. Those Windows alias cases were not exercised.
   (`crates/rt3ctl/src/orders_cmd.rs:803`,
   `crates/rt3ctl/src/orders_cmd.rs:860`,
   `docs/evidence/orders-v1.md:113`.)
5. **non-blocking. Windows double quotes handle spaces, with shell
   expansion still possible.** The Windows formatter inserts a path
   inside double quotes without escaping it. PowerShell can expand
   `$` expressions and cmd.exe can expand `%VAR%` in valid pathnames.
   A user can still invoke the documented command with each path
   supplied literally. The POSIX command copied into `sh` worked in
   my probe with spaces and an apostrophe in the paths.
   (`crates/rt3ctl/src/orders_cmd.rs:889`,
   `docs/evidence/orders-v1.md:67`.)

## Verification

- Built base, round 2 and round 3 into separate private Cargo target
  directories under the worktree's ignored `target/`. On base I reproduced
  #112 with a read-only checkpoint file. The failed order added 149 log
  bytes, replay returned seq 1, and retry after restoring permissions
  hit the checkpoint mismatch. On this revision the shipped pre-rename
  tests established the outcome on each side of the commit point. The
  checkpoint-write test verified recovery, a no-op retry, and successful
  subsequent order entry.
- Independently injected directory `fsync` errors. A failed log directory
  sync left the updated log visible and the checkpoint at seq 0, with
  the uncertainty reported. During recovery the trace showed log file
  and directory synced before the temporary checkpoint and its
  directory. I failed the last sync and confirmed the visible advanced
  checkpoint and retry message. The next recovery returned
  `recovered: 0` and synced log, log directory, checkpoint and
  checkpoint directory in that order. A checkpoint directory sync
  failure in order entry separately reported the committed order and
  visible checkpoint update. The shipped post-rename tests check the
  outcomes and messages, while the independent trace checks the
  durability order. I also reproduced the original re-init fault
  setup with the checkpoint directory at `0555` and verified both
  files stayed byte-identical. Identical destinations were refused
  before publication.
- With a seq-1 snapshot, recovery and order entry rejected a CRLF
  committed prefix, a CRLF suffix and a suffix missing its final LF.
  The damaged-log suite also checks replay and confirms the
  checkpoint stays unchanged. From seq 0 I replayed a complete
  base-written log with all three order types, the round-2 decimal,
  a consist with a quote, Unicode and a backslash, and a schedule with
  dwell `18446744073709551615`. This revision and base produced
  identical replay output. Recovery rolled forward three lines and
  then zero on retry. Changing the first suffix terminator to CRLF
  or stripping the final LF left the base replay successful and
  made this revision refuse the edited log. Complete lines from both
  writers use literal LF and the same three top-level fields. The
  stricter check works on the format emitted by the older writer,
  subject to the rounding failure in finding 1. Suffix validation
  checks decoded top-level keys, sequence and state effect. It does
  not authenticate the original bytes beyond the checkpoint prefix.
- `cargo test --workspace --offline` passed without the install
  environment. The separate install-backed `sim_orders` run passed
  all 17 tests, including the fixture and permission fault cases.
  The install-backed workspace run stopped at three observer
  failures while opening the loopback listener. A separate local
  socket bind returned “Operation not permitted”, and the same
  observer startup returned that bind error with both binaries. Formatting,
  Clippy with warnings denied, `git diff --check`, and the evidence
  skip regression passed. The full evidence regeneration check was
  outside this run because it writes temporary files beside the
  checked-in evidence.
- The documented hard-link requirement limits init on filesystems
  without hard links. Native Windows publish, lock and recovery
  behavior was unverified. The installation was read-only.
  No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
