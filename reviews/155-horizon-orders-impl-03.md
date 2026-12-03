# PR #155 implementation review, round 3

Revision covered is `a2ef85bcd480db476ee8ff218f8e8208c388d43f` on
`engine/147-horizon-orders`. Both `gh pr view 155 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6241076676182287217a5be242b8f00239658e81`. The pull request
file list and `git diff --name-only 6241076676182287217a5be242b8f00239658e81..HEAD`
returned the same 15 paths.

- `crates/engine/src/economy.rs`
- `crates/engine/src/session.rs`
- `crates/engine/tests/session.rs`
- `crates/rt3ctl/src/boot_cmd.rs`
- `crates/rt3ctl/src/observe_cmd.rs`
- `crates/rt3ctl/tests/boot.rs`
- `crates/rt3ctl/tests/observe.rs`
- `docs/evidence/observer-v1.md`
- `docs/evidence/save-entry-v1.json`
- `docs/evidence/save-entry-v1.md`
- `docs/evidence/session-digest-v1.md`
- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/155-horizon-orders-impl-01.md`
- `reviews/155-horizon-orders-impl-02.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

1. **blocking. The public session clock can invalidate replay of accepted
   orders.** `Session::apply` copies the writable `Session.tick`
   into the private log. In an external test I stepped the one-month boot
   to tick 50, raised the horizon to two months, assigned `live.tick = 40`
   and successfully raised it again to three months. Replaying the
   untouched log rejected order index 1 with `Backwards` at tick 40.
   A second probe set the tick to 51 after reaching the boot cap at 50,
   then raised to two months. The live run reached tick 100 and month 2,
   while replay rejected order index 0 with `HorizonReached` at tick 50.
   Even an edit within the cap can silently diverge. Assigning tick 50
   straight after boot and then raising to two months produced a log that
   replay accepted, but at tick 100 the live economy was at month 1 and
   the replayed economy was at month 2, with different digests. Make the
   tick read-only to callers and pin that
   guarantee with a compile-fail regression. Reset can still rewind
   because it clears the log at the same time.
   (`crates/engine/src/session.rs:184`, `crates/engine/src/session.rs:435`,
   `crates/engine/src/session.rs:469`, `crates/engine/src/session.rs:484`,
   `crates/engine/src/session.rs:509`, `docs/m9-client-ui.md:595`.)

## Round 2 findings

1. **Resolved.** The original direct writes to `rules.ticks_per_month`
   and `rules.months` each fail with E0616. Assignment through `rules()`
   fails with E0594. The direct horizon and log mutations also fail with
   E0616, and the three checked-in compile-fail doctests pass. The reset
   test restores the boot horizon after running beyond it. The separate
   write path through the clock itself is finding 1 above.
   (`crates/engine/src/session.rs:149`, `crates/engine/src/session.rs:174`,
   `crates/engine/src/session.rs:435`, `crates/engine/src/session.rs:441`,
   `crates/engine/tests/session.rs:492`.)
2. **Resolved.** At the seeded last tick of a finite `u32::MAX`-month
   session, removing the cap returned `HorizonNotRaised`, and the
   canonical state was unchanged after the refusal and another step.
   Restoring the round 2 acceptance rule in a scratch copy made the
   checked-in ceiling assertion fail on `Ok(())`. The evidence specifies
   that removal must increase the effective month limit.
   (`crates/engine/src/session.rs:457`, `crates/engine/src/session.rs:469`,
   `crates/engine/tests/session.rs:292`, `docs/evidence/session-digest-v1.md:37`.)
3. **Resolved.** The evidence records the reset of both private fields and
   the backwards-order case. The reset and named-error tests passed,
   including the supplied tick-50 then tick-40 log. I also repeated the
   tick-20 raise with a tick-30 checkpoint. An empty log and a different
   legal raise both replayed to tick 30 and both changed the digest,
   matching the documented need for checkpoint comparison.
   (`docs/evidence/session-digest-v1.md:31`,
   `docs/evidence/session-digest-v1.md:45`, `crates/engine/tests/session.rs:359`,
   `crates/engine/tests/session.rs:492`.)
4. **Resolved.** The integration test now asserts that the initial
   `/api/state` response has numeric `months: 24`. I reran the HTTP test
   and it stopped at listener setup in this sandbox. In a scratch copy
   of the same request handler with in-memory I/O, a real HTTP request
   string produced `200 OK` and numeric `months: 24`, `month: 0` and
   `horizon_ticks: 720`. Substituting `session.month()` for the
   `months` field failed that assertion with 0 versus 24.
   (`crates/rt3ctl/src/observe_cmd.rs:379`, `crates/rt3ctl/tests/observe.rs:133`.)

## Verification

- With the unmodified calendar, a one-month session stops at tick 50 and
  month 1. An order at that exact cap lets both advance. A scratch probe
  replayed two raises at tick 50 in log order, ending at tick 50.
  The checked-in unit test reaches the final economy month and shows that
  a further step leaves both counters fixed. Refused finite and unbounded
  orders and a reset after extensions are covered by the session suite.
  (`crates/engine/src/session.rs:455`, `crates/engine/src/session.rs:528`,
  `crates/engine/src/session.rs:558`, `crates/engine/src/session.rs:846`,
  `crates/engine/tests/session.rs:249`, `crates/engine/tests/session.rs:277`.)
- With independent boots from the installation and populated save, raises
  at ticks 30 and 60 led to tick 103 and month 3. Replaying the prefix
  matched the live canonical text at tick 47. Replaying the suffix from
  that state and replaying the full log from a fresh boot each matched
  the final canonical text. The checked-in digest tests also distinguish
  order payloads at equal ticks and equal final horizons, and distinguish
  the same payload applied at different ticks.
  (`crates/engine/src/session.rs:495`, `crates/engine/tests/session.rs:333`,
  `crates/engine/tests/session.rs:395`, `crates/engine/tests/session.rs:473`.)
- Reversing the three declared version 3 text changes reproduced the
  version 2 synthetic golden. The install-backed acceptance golden
  passed. The save-entry report differs from the merge base on exactly
  26 lines, all `state_sha256` values. The install-backed evidence check
  reproduced the checked-in report. Native boot printed
  `stop horizon 720 ticks reached`. The format and documentation cover
  the live month horizon, order count, payloads and ticks.
  (`crates/engine/src/session.rs:635`, `crates/engine/src/session.rs:703`,
  `crates/engine/tests/session.rs:599`, `crates/rt3ctl/src/boot_cmd.rs:407`,
  `docs/evidence/session-digest-v1.md:99`.)
- PR #155 refers to #147 and has no closing issue reference. #147 is open.
  This slice provides the engine portion of section 5. G12 still blocks C3.
  The joined checkpoint and timed log on disk, transactional writes and
  named validation, client order effects, and C3's four-way perturbation
  check remain open.
  (`docs/m9-client-ui.md:582`, `docs/m9-gaps.md:338`,
  `docs/milestones.md:341`.)
  [PR #155](https://github.com/diegoami/rt3engine/pull/155),
  [#147](https://github.com/diegoami/rt3engine/issues/147)
- Across the workspace run and the remaining suites and doctests run
  separately, 192 tests passed, including all 19 session integration
  tests and all 14 boot tests. Three observer tests stopped at listener
  setup. Direct invocation reported `cannot bind 127.0.0.1:0: Operation
  not permitted (os error 1)`. Formatting, workspace Clippy with warnings
  denied, `git diff --check`, the install-backed evidence check, the
  evidence skip regression and the hosted `check` passed. I ran the
  Makefile recipes directly because Make was unavailable. The installation
  was read-only. Scratch sources and private build outputs were removed.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47001028159/job/143893395497)

Round 3 goes to the owner for a decision under the review protocol.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
