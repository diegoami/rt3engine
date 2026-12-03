# PR #155 implementation review, round 4

Revision covered is `2f7ae750aec689c807f9da6325e3297761139f4b` on
`engine/147-horizon-orders`. Both `gh pr view 155 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6241076676182287217a5be242b8f00239658e81`. The pull request
file list and `git diff --name-only 6241076676182287217a5be242b8f00239658e81..HEAD`
returned the same 16 paths.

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
- `reviews/155-horizon-orders-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`. This round follows the owner's 2026-12-03
decision to make all session state private and require a clean round 4.
[PR owner decision](https://github.com/diegoami/rt3engine/pull/155#issuecomment-7363845024)

## Findings

None.

## Round 3 finding

1. **Resolved.** On the previous head, all three external probes reproduced
   the finding. Rewinding from tick 50 to 40 between raises gave
   `Backwards` for order index 1. Jumping from 50 to 51 before the first
   raise gave `HorizonReached` for order index 0 at tick 50. Assigning
   tick 50 directly after boot gave a live run at tick 100 and month 1
   while replay reached tick 100 and month 2 with a different digest.
   On this head, each of those three assignments independently failed with
   E0616. Making `tick` public in a scratch copy caused its compile-fail
   doctest to fail because the assignment compiled.
   (`crates/engine/src/session.rs:168`, `crates/engine/src/session.rs:203`,
   `crates/engine/src/session.rs:515`, `crates/engine/src/session.rs:548`.)

   External probes rejected writes to all 15 fields and 12 nested writes
   through the shared accessors, including to the economy, both trains,
   cargo, companies and the order list. The accessor types have no
   interior mutability. The public methods that mutate a live session
   are `step`, `step_ticks`, `apply` and `reset`. Replay takes an owned
   session and uses the same step and apply methods. Cloning or replacing
   a whole session carries its state and its log together. Reset restores
   the boot state and clears the log.
   (`crates/engine/src/session.rs:185`, `crates/engine/src/session.rs:436`,
   `crates/engine/src/session.rs:459`, `crates/engine/src/session.rs:529`,
   `crates/engine/src/session.rs:574`, `crates/engine/src/session.rs:607`,
   `crates/engine/src/session.rs:646`.)

## Verification

- A one-month run reached tick 50 and month 1. Two raises at tick 50
  replayed in order, and a later removal of the bound replayed to tick
  135 and month 2. A full replay and a suffix replay from a checkpoint
  had identical canonical text to the live run. Reset reproduced the
  fresh boot. In a separate install-backed probe, two raises at ticks
  30 and 60 took the saved scenario to tick 103 and month 3. Replay to
  the checkpoint at tick 47, suffix replay from it and full replay
  each matched the corresponding live canonical text. The checked-in
  tests cover named refusals, omitted and altered orders, and the final
  economy month at the unbounded ceiling.
  (`crates/engine/src/session.rs:534`, `crates/engine/src/session.rs:588`,
  `crates/engine/src/session.rs:939`, `crates/engine/tests/session.rs:235`,
  `crates/engine/tests/session.rs:335`, `crates/engine/tests/session.rs:381`,
  `crates/engine/tests/session.rs:478`.)
- Reversing the three declared version 3 text changes reproduced the
  version 2 synthetic golden. The relocated AI schedule test passed on
  this revision and failed in scratch when either counter was omitted
  from the digest. The install-backed acceptance golden passed. The
  save-entry report changed exactly 26 digest lines, and the
  install-backed evidence check reproduced the checked-in report.
  (`crates/engine/src/session.rs:713`, `crates/engine/src/session.rs:769`,
  `crates/engine/src/session.rs:925`, `crates/engine/tests/session.rs:585`,
  `docs/evidence/session-digest-v1.md:104`.)
- In an in-memory copy of the HTTP handler, `GET /api/state` returned
  `200 OK`, numeric `months: 24` and `horizon_ticks: 720` at boot.
  After extending the run it reported 25 and 750, with tick 721 and
  month 24. Removing the cap yielded null for both limits. Company and
  train fields and the session digest were also exercised through the
  read-only accessors.
  (`crates/rt3ctl/src/observe_cmd.rs:379`,
  `crates/rt3ctl/tests/observe.rs:133`.)
- PR #155 refers to #147 and has no closing issue reference. #147 is open.
  This slice delivers section 5's one horizon, timed engine orders and
  engine replay. G12 still blocks C3. The client's build, buy and
  dispatch orders, the joined checkpoint and timed order log on disk
  with transactional writes, and C3's four-way perturbation check remain
  open.
  (`docs/m9-client-ui.md:570`, `docs/m9-client-ui.md:595`,
  `docs/m9-gaps.md:338`, `docs/milestones.md:341`.)
  [PR #155](https://github.com/diegoami/rt3engine/pull/155),
  [Issue #147](https://github.com/diegoami/rt3engine/issues/147)
- The install-backed workspace run passed 195 tests, including all 18
  session integration tests, all six compile-fail doctests and all 14
  boot tests. Three observer tests stopped at listener setup. Direct
  invocation reported `cannot bind 127.0.0.1:0: Operation not permitted
  (os error 1)`. Formatting, workspace Clippy with warnings denied,
  `git diff --check`, the evidence check and its skip regression passed.
  I ran the Makefile recipes directly because Make was unavailable. The
  hosted `check` passed on the reviewed SHA. The installation was
  read-only. Scratch sources and private build outputs were removed.
  No emulator or oracle was started.
  [GitHub Actions check](https://github.com/diegoami/rt3engine/actions/runs/47010838533/job/143927955650)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking findings remain.

## Completion

Merged as PR #155 (merge `4f20794`) on this clean round. It refers to #147 and
leaves it open: the client's build, buy and dispatch orders join the hashed
order list when they become session orders (C2, C5), and the CLI's joined
checkpoint and log carry `at_tick` on disk (C3). Round 4 was the owner's
decision after round 3 (PR comment, 2026-12-03). CI `check` green on the
head. `make fmt`, `make clippy` and `make test` with RT3_HOME and
RT3_TRACK_SAVE set, on a private target directory: exit 0, 198 passed and
0 failed. The method items the PR body ticks are met.

— Claude Opus 5.5 (claude-opus-5-5), implementer
