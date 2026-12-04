# PR #161 implementation review, round 5

Revision covered is `c25934d07e010aa97fc0460ac3c883bddf2f8eaa` on
`cli/160-session-checkpoint`. Both `gh pr view 161 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `fd7c8e701a3248150c9f680dda34ac76d8d581bb`. The pull request
file list and `git diff --name-only fd7c8e701a3248150c9f680dda34ac76d8d581bb..HEAD`
returned the same 16 paths.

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
- `reviews/161-session-checkpoint-impl-04.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through OpenCode as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. I read the builder's replies to rounds 1–4 and the
owner's two decisions (after round 3: fix all, round 4; after round 4:
refuse data-path links, record the log's place, check the station slot
range; round 5), and reviewed the fix commit `c25934d` and the whole change
against #160, milestone 9 claim C3, section 5 of the client design and
#112's recovery contract. PR #161 lists #160 as its closing issue; #147
stays open with the CLI slice recorded. The two decisions are comments from
the shared account without the owner's signature line; by the protocol
their evidence is the owner's merge of this change, which is pending and
not a finding.
[PR #161](https://github.com/diegoami/rt3engine/pull/161),
[issue #160](https://github.com/diegoami/rt3engine/issues/160),
[issue #112](https://github.com/diegoami/rt3engine/issues/112),
[owner decision, round 3](https://github.com/diegoami/rt3engine/pull/161#issuecomment-7380069070),
[owner decision, round 4](https://github.com/diegoami/rt3engine/pull/161#issuecomment-7391764575),
[round 4 fixes](https://github.com/diegoami/rt3engine/pull/161#issuecomment-7392410685).

## Findings

1. **Non-blocking. The suite does not pin the directory half of the log's
   place.** In a scratch copy I made `check_log_binding` compare only the
   log's file name; all 14 tests still passed. The stale copy in the
   stranded-order test is `stale.jsonl` beside the real `orders.jsonl`, and
   the byte-identical copy in the malformed-pair test is `copy.jsonl`: each
   differs from the recorded place by name alone, and the other session's
   log in another directory is already refused by its header. With that
   mutant I reopened round 4's finding 2 through a copy that keeps its
   name. After a committed four-month order whose checkpoint write failed,
   a three-month retry with `backup/orders.jsonl` exited 0, wrote its own
   sequence 1 there and advanced the original checkpoint; `recover` and
   `resume` on the original pair then refused with `LogMismatch` on the
   prefix hash. The reviewed binary refuses that retry, so the behaviour is
   right and the test is weaker than it reads. Dropping the check from
   `recover` alone also passes the suite; that is harmless, because every
   writer enforces it and a foreign log is stopped there by the header,
   the prefix hash and the line's binding. Add a same-named copy of the
   log in another directory to the retry loop.
   (`crates/rt3ctl/src/session_cmd.rs:354`,
   `crates/rt3ctl/src/session_cmd.rs:1288`,
   `crates/rt3ctl/tests/sim_session.rs:1040`,
   `crates/rt3ctl/tests/sim_session.rs:1235`,
   `crates/rt3ctl/tests/sim_session.rs:1254`,
   `docs/evidence/session-checkpoint-v1.md:328`.)

2. **Non-blocking. A log in a directory that does not exist is a plain
   error, not `LogMismatch`.** `resume` on a good checkpoint with
   `--log <absent-directory>/orders.jsonl` exits 1 with
   `rt3ctl: <path>: No such file or directory (os error 2)`. The place
   check canonicalizes the log's directory before it can compare anything,
   and a failure there becomes an unnamed error; at the previous head this
   case reached `read_log`, which names it `LogMismatch`. The table puts a
   log at another place than the checkpoint records under `LogMismatch`.
   The writing commands fail earlier at their lock file, as before, and
   nothing is written either way. Two doc points go with it: the Resume
   steps do not list the place check that precedes reading the log (the
   `log` row and the table do), and the link refusal is a plain error too,
   though the list of plain errors does not name it.
   (`crates/rt3ctl/src/session_cmd.rs:327`,
   `crates/rt3ctl/src/session_cmd.rs:352`,
   `docs/evidence/session-checkpoint-v1.md:94`,
   `docs/evidence/session-checkpoint-v1.md:182`,
   `docs/evidence/session-checkpoint-v1.md:191`.)

3. **Non-blocking. The pull request body lacks two of its four parts.**
   `PRINCIPLES.md` (*Pull requests*) asks for what was built, the done-when
   ticked, the check output verbatim, and what was left out. The body has
   prose under *What changes* and *Checks*, the one summary line “264
   passed, 0 failed”, and *Not in this slice*. The five done-when items of
   #160 are not ticked and no check output is quoted; the completion note
   is to transcribe those items later. An edit to the description changes
   no revision.
   (`docs/evidence/session-checkpoint-v1.md:199`,
   [issue #160](https://github.com/diegoami/rt3engine/issues/160).)

4. **Non-blocking, a separate concern. A session can be written inside the
   installation root.** With a scratch root holding links to the
   installation's read-only `Data` and `maps`,
   `init --checkpoint <root>/session.json --log <root>/orders.jsonl --path
   <root>` exited 0 and wrote both files and two lock sidecars into the
   root, and `step` wrote there too. `init` never compares its paths with
   the root, and the merged order commands behave the same (`sim init`
   wrote a pair there), while `map terrain --png` refuses that root
   (`crates/rt3ctl/src/map_cmd.rs:251`, outside this diff). The design's
   Save bullet says saves go never into `RT3_HOME`. The paths are the
   user's explicit arguments, so this is not a defect of this change; it
   belongs in a record of its own, linked here, for both command families.
   (`crates/rt3ctl/src/session_cmd.rs:1072`,
   `crates/rt3ctl/src/session_cmd.rs:1115`,
   `crates/rt3ctl/src/session_cmd.rs:1133`.)

## Round 4 findings

1. **Resolved.** On this head the scenario stops at entry. With the log's
   directory at mode `0300`, a raise to four months reported sequence 1 as
   written but not durable and left the checkpoint byte-identical;
   `recover` through a symlink to the log was refused as a symbolic link
   (exit 1) with the checkpoint still unchanged, and `recover` through the
   real path then reported `recovered: 1`. A directory on the way may
   still be a link, and there the file read, the lock, the synced directory
   and the replaced entry agree: a pair initialized through a directory
   symlink resumed through the real path and through the link alike.
   (`crates/rt3ctl/src/session_cmd.rs:262`,
   `crates/rt3ctl/src/session_cmd.rs:282`.)

2. **Resolved.** The checkpoint records `log`, and `resume`, `step`,
   `set-horizon` and `recover` compare the given `--log` with it before
   reading. A copy of the header-only log at another path, under another
   name or under the same name in another directory, is `LogMismatch` and
   neither file changes; a log renamed or moved alone is refused by all
   four commands; relative spellings and a pair moved together resume. The
   checked-in test covers the renamed copy and the moved pair; finding 1
   concerns the copy that keeps its name.
   (`crates/rt3ctl/src/session_cmd.rs:409`,
   `crates/rt3ctl/src/session_cmd.rs:1013`,
   `crates/rt3ctl/src/session_cmd.rs:1288`,
   `crates/rt3ctl/tests/sim_session.rs:1288`.)

3. **Resolved.** A log path that links to the checkpoint's absent lock
   sidecar is refused before any lock is taken, so the sidecar is never
   created. The new test also covers a link to the real log and a linked
   checkpoint, on `step`, `set-horizon`, `recover` and `resume`, and fails
   when the refusal is skipped. `init` with a dangling link as its log path
   is refused with nothing created.
   (`crates/rt3ctl/src/session_cmd.rs:262`,
   `crates/rt3ctl/tests/sim_session.rs:1379`.)

4. **Resolved.** A station on slot 2 is `CheckpointCorrupt` before any
   boot; removing the range check makes the malformed-pair test fail with
   `BootFailed`. The reader now accepts exactly the stations `init` can
   record: slots 0 and 1, each once, with a label, none with the saved
   route.
   (`crates/rt3ctl/src/session_cmd.rs:558`,
   `crates/rt3ctl/src/boot_cmd.rs:576`,
   `crates/rt3ctl/tests/sim_session.rs:1012`.)

With these, what rounds 1–3 had left partly resolved is closed on this
head: a foreign suffix, a lock reached through a link, a data path on a
lock path, an order bound to a checkpoint not yet durable, recovery
without a durable log, a checkpoint that bound no log at zero orders, and
a retry on another log.

## Verification

- Compared the moved and extracted code item by item with the merge base.
  Twelve moved functions and the write-failure enum are byte-equal after
  visibility, `lock_file` differs only by its lock match, which is
  `take_lock` verbatim, and the lock key's digest renders the same
  lower-case hex. The order commands' recovery command renders the same
  `rt3ctl sim recover --checkpoint … --log …` text through `pair_command`;
  the two unit tests moved unchanged and `sim_orders.rs` differs by one doc
  comment. In `sim boot` the parser and the start-up checks keep their
  order and diagnostics. I also built the merge base and the head and ran
  47 invocations on fresh scratch pairs: seven success paths of `sim boot`
  (JSON and text, declared stations, calendar, saved consist, saved route,
  both), twenty-one of its refusals (the slot-range diagnostic from the
  extracted start-up included), and the legacy order flow with its
  read-only-directory failures and its recovery advice for a path that
  needs quoting. Exit status, stdout (by hash) and the first diagnostic line
  were identical throughout, so a changed message, exit code or report in
  the extracted paths would have shown.
  (`crates/rt3ctl/src/durable.rs:21`,
  `crates/rt3ctl/src/durable.rs:36`,
  `crates/rt3ctl/src/durable.rs:50`,
  `crates/rt3ctl/src/durable.rs:62`,
  `crates/rt3ctl/src/durable.rs:86`,
  `crates/rt3ctl/src/durable.rs:108`,
  `crates/rt3ctl/src/durable.rs:130`,
  `crates/rt3ctl/src/durable.rs:138`,
  `crates/rt3ctl/src/durable.rs:148`,
  `crates/rt3ctl/src/durable.rs:162`,
  `crates/rt3ctl/src/durable.rs:176`,
  `crates/rt3ctl/src/durable.rs:270`,
  `crates/rt3ctl/src/durable.rs:291`,
  `crates/rt3ctl/src/durable.rs:308`,
  `crates/rt3ctl/src/durable.rs:328`,
  `crates/rt3ctl/src/durable.rs:338`,
  `crates/rt3ctl/src/orders_cmd.rs:25`,
  `crates/rt3ctl/src/boot_cmd.rs:54`,
  `crates/rt3ctl/src/boot_cmd.rs:161`,
  `crates/rt3ctl/src/boot_cmd.rs:381`.)
- A checkpoint is read only as rt3ctl's own rendering: the parsed value
  must serialize back to the file's bytes before the versions are read, so
  a member given twice, a reordered or a reformatted file is
  `CheckpointCorrupt` (no crate in the workspace enables `preserve_order`,
  so keys sort). The reader accepts only what `init` can record: the boot
  inputs as `init` parses them, stations on slots 0 and 1 (the same two
  `declared_stops` enforces), an absolute save path, a relative `log`. A
  log must open with the byte-exact header of the checkpoint's
  `session_id`, and each line must serialize back to itself. The prefix
  hash then proves the covered lines are the bytes the checkpoint covered;
  the save hash, that it is the same save; each covered line's replay, that
  the recorded history reproduces; the final digest with month, horizon
  and finished flag, that the checkpoint's state is the one its inputs
  produce (the digest covers the order list, so `orders` is checked with
  it). A line after the checkpoint is rolled forward only if it names the
  checkpoint file's own SHA-256 at its tick and replays to its digest. The
  new place check proves that the `--log` given resolves to the directory
  entry `init` recorded; both sides come from canonical directories, so a
  directory symlink or another spelling is not a mismatch.
  (`crates/rt3ctl/src/session_cmd.rs:494`,
  `crates/rt3ctl/src/session_cmd.rs:588`,
  `crates/rt3ctl/src/session_cmd.rs:695`,
  `crates/rt3ctl/src/session_cmd.rs:785`,
  `crates/rt3ctl/src/session_cmd.rs:832`,
  `crates/engine/src/session.rs:782`.)
- Traced each failure point in the code, and ran the suite's fault
  injections together with the directory-sync case of round 4 item 1.
  `init` publishes the log (file and directory synced) before the
  checkpoint and refuses any existing path. `set-horizon` syncs the
  checkpoint it loaded, then replaces and syncs the log, then the
  checkpoint; a failure before the log's rename commits nothing, a
  failure after it leaves one line bound to that checkpoint file, and
  `recover` syncs the log before it advances, leaving the checkpoint alone
  when that sync fails. `step` writes the checkpoint alone; `recover` with
  nothing to roll forward makes the checkpoint durable, so a retry
  completes an interrupted recovery. Every refusal precedes its command's
  first write, so a refused command leaves both files byte-identical and
  only lock sidecars may appear; the link refusal comes before even those.
  With the log's lock held by another process, `step`, `set-horizon`,
  `recover` and an `init` sharing that log refused; with the checkpoint's
  lock held, the first three refused; the lock-free `resume` ran both
  times. The two new checks add no write and no lock: both are reads
  before any lock, and each of their failures is a refusal (named as in
  finding 2). `refuse_links` is a check at entry, not a guard against a
  concurrent process swapping the entry afterwards; no command here
  creates links, and I did not exercise that.
  (`crates/rt3ctl/src/session_cmd.rs:1011`,
  `crates/rt3ctl/src/session_cmd.rs:1033`,
  `crates/rt3ctl/src/session_cmd.rs:1072`,
  `crates/rt3ctl/src/session_cmd.rs:1154`,
  `crates/rt3ctl/src/session_cmd.rs:1180`,
  `crates/rt3ctl/src/session_cmd.rs:1285`,
  `crates/rt3ctl/src/durable.rs:191`.)
- With the installation and the track save supplied, on a private target
  directory, `cargo test --workspace` exited 0 with 264 passed, 0 failed
  and nothing skipped (the permission faults ran as an unprivileged user):
  the session suite 14 of 14, the 17 order tests, the 14 boot tests and
  the 16 `rt3ctl` unit tests among them. Formatting, workspace Clippy with
  warnings denied, the whitespace check, the install-backed evidence check
  and its skip regression passed; the evidence check self-skips without
  `RT3_HOME`. Make was unavailable, so I ran the Makefile recipes directly.
  In a scratch copy, removing the place check from the shared resume path
  fails the stranded-order and malformed-pair tests; skipping the link
  refusal fails the link test; dropping the slot range, or accepting any
  recorded `log`, fails the malformed-pair test; recording the log path as
  given fails the resumed-versus-uninterrupted test. The two mutations
  that survive are in finding 1. The evidence doc's other claims match the
  code and the tests as written.
  (`crates/rt3ctl/tests/sim_session.rs:306`,
  `crates/rt3ctl/tests/sim_session.rs:509`,
  `crates/rt3ctl/tests/sim_session.rs:600`,
  `crates/rt3ctl/tests/sim_session.rs:694`,
  `crates/rt3ctl/tests/sim_session.rs:947`,
  `docs/evidence/session-checkpoint-v1.md:304`.)
- #160's done-when and C3's CLI check are each met: a session checkpointed
  across an old bound and resumed in later processes has the uninterrupted
  run's tick, month and digest, checked against `sim boot`, a second
  command sequence and an in-memory session; one engine unit test changes a
  cargo price, the player's cash, the competitor's next start and a train's
  distance one at a time after a checkpoint and each changes the digest
  (the engine change is test-only, so no digest or evidence artifact
  moves); the fault injections and each named refusal have a test that
  also checks the pair's bytes. The client's orders and screens stay out of
  the slice.
  (`crates/rt3ctl/tests/sim_session.rs:306`,
  `crates/engine/src/session.rs:964`,
  `crates/engine/src/economy.rs:142`.)
- The hosted `check` passed on the reviewed SHA. The installation was
  read-only: finding 4 used a scratch root of links to it. Scratch
  sources, probes and private build outputs were removed. No emulator or
  oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47203924672/job/144602764752)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking findings remain.

## Completion

Merged as PR #161 (merge `dbdc331`) on this clean round, at head `9e37ad7`
(c25934d plus this review), closing #160. #147 stays open for the client's
build, buy and dispatch orders as session orders (C5). Rounds 4 and 5 were the
owner's decisions after rounds 3 and 4 (PR comments, 2026-12-03). Round 5 ran
through OpenCode after a codex run of the same model was stopped by the
provider's content filter before writing anything. CI `check` passed on
the head. `make fmt`, `make clippy` and `make test` with RT3_HOME and
RT3_TRACK_SAVE set, on a private target directory, at c25934d: exit 0, 264
passed and 0 failed. The PR body ticks #160's done-when and quotes the
test output (finding 3). Findings 1 and 2 are #162; finding 4 is #163.

— Claude Opus 5.5 (claude-opus-5-5), implementer
