# PR #155 implementation review, round 2

Revision covered is `629e983bfcc1cc958772cd19ccdf0fa04f722d0c` on
`engine/147-horizon-orders`. Both `gh pr view 155 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6241076676182287217a5be242b8f00239658e81`. The pull request
file list and `git diff --name-only 6241076676182287217a5be242b8f00239658e81..HEAD`
returned the same 14 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

1. **blocking. The public boot calendar still lets callers extend the clock
   without an order.** Both horizon access and the stop check now multiply
   by the live, writable `Session.rules.ticks_per_month`. In an external
   integration test I finished a one-month session at tick 50, set
   `live.rules.ticks_per_month = 100`, and advanced to tick 100, month 1,
   with an empty order log. Replay from the original boot refused at tick
   50. On the merge base the same assignment left the clock stopped at
   tick 50. Likewise, assigning `live.rules.months = 2` and resetting
   now restores a two-month horizon for a session that booted with one.
   Keep the boot calendar immutable through the session API or derive the
   stepping cadence, tick bound and reset horizon from immutable boot
   values. Add a regression for the public API guarantee.
   (`crates/engine/src/session.rs:150`, `crates/engine/src/session.rs:411`,
   `crates/engine/src/session.rs:433`, `crates/engine/src/session.rs:508`,
   `crates/engine/src/session.rs:530`, `docs/m9-client-ui.md:582`.)

2. **non-blocking. Removing a maximum finite cap succeeds without extending
   play.** At the new representational ceiling both `Some(u32::MAX)` and
   `None` impose the same effective stop. A seeded probe at the maximum
   tick accepted `SetHorizon { months: None }` and appended it, while
   `finished()` remained true and another step did nothing. The docs
   describe `None` as a legal removal of any finite cap and also promise
   that Extend horizon raises both bounds. Decide whether this is a
   refusal or an accepted change of configuration at the ceiling and
   document and test the chosen behavior.
   (`crates/engine/src/session.rs:425`, `crates/engine/src/session.rs:439`,
   `crates/engine/src/session.rs:530`, `docs/evidence/session-digest-v1.md:26`,
   `docs/m9-client-ui.md:582`.)

3. **non-blocking. Qualify two claims in the canonical digest evidence.**
   The private-state description says only `apply` changes the horizon
   and log. The code also restores the boot horizon and clears the log
   in `reset`.
   The replay description correctly lists `Backwards`, then limits
   detection of altered orders to unreachable ticks or refused orders.
   An altered tick can also make the log go backwards. The test that
   follows a tick-50 order with a tick-40 order already exercises that
   case.
   (`docs/evidence/session-digest-v1.md:31`,
   `docs/evidence/session-digest-v1.md:41`, `crates/engine/src/session.rs:411`,
   `crates/engine/src/session.rs:481`, `crates/engine/tests/session.rs:344`.)

4. **non-blocking. The observer test leaves the changed `months` field
   unchecked.** The client clock displays it as the month denominator.
   The integration test checks the initial `month` and `horizon_ticks`
   values. Returning the current month as `months`, or dropping the
   field, would leave those assertions green. Assert the
   numeric boot horizon through `/api/state`.
   (`crates/rt3ctl/src/observe_cmd.rs:60`,
   `crates/rt3ctl/src/observe_cmd.rs:379`,
   `crates/rt3ctl/tests/observe.rs:132`.)

## Round 1 findings

1. **Direct writes resolved. The underlying bypass remains.** The original
   horizon assignment and order-payload edit both failed to compile with
   E0616. The accessors return an option by value and a shared slice.
   The public calendar still exposes the effective clock limit and reset
   behavior described in finding 1 above.
   (`crates/engine/src/session.rs:161`, `crates/engine/src/session.rs:415`.)
2. **Resolved.** Independently serializing the boot horizon on the
   `tick` line failed `the_tick_line_carries_the_horizon_in_force`.
   Substituting a constant order payload failed that test and
   `the_digest_tells_apart_histories_that_end_alike` (same ticks and
   final state, first raise to 2 versus 3). Serializing an order tick as
   zero failed `session_digest_covers_the_applied_orders`. The unmodified
   session suite passed.
   (`crates/engine/src/session.rs:621`, `crates/engine/src/session.rs:675`,
   `crates/engine/tests/session.rs:381`, `crates/engine/tests/session.rs:434`,
   `crates/engine/tests/session.rs:459`.)
3. **Resolved.** I repeated the tick-20 raise and tick-30 checkpoint probe.
   Both an empty log and a different legal raise replayed to tick 30 and
   yielded a digest different from the live one. The evidence now assigns
   that case to the checkpoint digest comparison. Section 5 puts the old
   dual bounds in the past and leaves default-unbounded launch to the
   client.
   (`docs/evidence/session-digest-v1.md:41`, `docs/m9-client-ui.md:570`.)
4. **Resolved.** The reset regression extends twice, plays beyond the
   boot bound and compares the reset state with a fresh boot. Removing
   either new reset line, or both, failed that test.
   (`crates/engine/src/session.rs:411`, `crates/engine/tests/session.rs:478`.)
5. **Resolved.** The unit test reaches the final economy month and proves
   that the next step leaves both counters fixed. Restoring the round 1
   stop condition failed its `finished()` assertion. Restoring the old
   economy guard as well and letting the final step execute reproduced the
   original overflow at `self.month += 1`.
   (`crates/engine/src/session.rs:530`, `crates/engine/src/session.rs:876`,
   `crates/engine/src/economy.rs:160`.)

## Verification

- Using the original boot calendar, bounded clock and economy use the same
  month limit. The `u64` multiplication produced
  `18_446_744_065_119_617_025` for two `u32::MAX` inputs. The last
  permitted tick completes its month. Reinstating the old economy cap
  failed the boundary test. Refusing orders at a finished tick failed
  the boundary and replay tests. Equal and lower finite requests, a
  second removal and a finite request after removal leave canonical
  state unchanged. A scratch probe applied two raises at tick 50 and
  replay reproduced both in order when its end tick was also 50.
  (`crates/engine/src/session.rs:433`, `crates/engine/src/session.rs:439`,
  `crates/engine/src/session.rs:500`, `crates/engine/tests/session.rs:249`,
  `crates/engine/tests/session.rs:277`.)
- With independent boots from the installation and populated save, raises
  at ticks 30 and 60 led to tick 103 / month 3. Replaying only the prefix
  matched the live canonical text at tick 47 / month 1. Replaying the
  suffix from that state, and replaying the full log from a fresh boot,
  each matched the uninterrupted run's canonical text at tick 103.
  The checked-in test also covers continuation after the final order,
  and the error tests distinguish refusal, unreachable ticks and
  backwards ticks.
  (`crates/engine/src/session.rs:463`, `crates/engine/tests/session.rs:319`,
  `crates/engine/tests/session.rs:335`.)
- Version 3 covers the live horizon, applied order count, payloads and
  ticks. I reversed only the version, tick-bound representation and
  trailing order lines in a scratch copy. That reproduced the version 2
  synthetic and install-backed acceptance hashes and the entire version 2
  save-entry report byte for byte. The current report matched the checked-in
  version 3 artifact, with 26 digest fields as the only changes from the
  merge base. The version bump and the revised goldens are justified.
  (`crates/engine/src/session.rs:607`, `crates/engine/src/session.rs:675`,
  `docs/evidence/session-digest-v1.md:94`,
  `docs/evidence/save-entry-v1.md:53`.)
- Native boot text printed `stop horizon 720 ticks reached`. The observer
  constructs a bounded session and serializes both horizon accessors as
  numbers for that session. State reads and control replies still expose
  the session digest. The engine fixture independently checked the
  observer's acceptance hash.
  (`crates/rt3ctl/src/boot_cmd.rs:407`,
  `crates/rt3ctl/src/observe_cmd.rs:247`,
  `crates/rt3ctl/src/observe_cmd.rs:379`,
  `crates/rt3ctl/src/observe_cmd.rs:404`,
  `crates/rt3ctl/tests/observe.rs:132`,
  `crates/rt3ctl/tests/observe.rs:176`.)
- PR #155 refers to #147 and has no closing issue reference. #147 is open.
  This engine slice supplies the timed horizon order and in-memory replay
  from section 5. G12 still blocks C3. The joined on-disk checkpoint and
  log, their transactional writes and named validation errors, the client
  build, buy and dispatch effects, and C3's four-way perturbation check
  remain open.
  (`docs/m9-client-ui.md:582`, `docs/m9-gaps.md:338`,
  `docs/milestones.md:341`.)
  [PR #155](https://github.com/diegoami/rt3engine/pull/155),
  [#147](https://github.com/diegoami/rt3engine/issues/147)
- Across the workspace run and the suites run separately after the
  observer failure, 189 tests passed, including all 19 session
  integration tests and all 14 boot tests. Three observer tests stopped
  at listener setup. The direct invocation reported
  `cannot bind 127.0.0.1:0: Operation not permitted (os error 1)`.
  Formatting, workspace Clippy with warnings denied, install-backed
  evidence verification and the evidence skip regression passed. Make
  was unavailable, so I ran the recipes directly. The installation was
  read-only. Scratch sources and private build outputs were removed.
  No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
