# PR #155 implementation review, round 1

Revision covered is `25730bc61340db891349f06098dd34067e31a57e` on
`engine/147-horizon-orders`. Both `gh pr view 155 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6241076676182287217a5be242b8f00239658e81`. The pull request
file list and `git diff --name-only 6241076676182287217a5be242b8f00239658e81..HEAD`
returned the same 12 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

1. **blocking. The public fields let callers bypass the order and refusal
   rules.** Section 5 says the horizon in force changes only through logged
   orders. A scratch integration test advanced a one-month session to
   tick 50, assigned `live.horizon_months = Some(2)` and reached tick 100,
   month 2, with an empty log. Replaying that log stopped at tick 50.
   The same test changed an accepted order's payload via `live.orders[0]`.
   Replay succeeded but reconstructed a different horizon and digest.
   Expose the horizon and applied orders through read-only accessors and
   keep mutation inside the session.
   (`crates/engine/src/session.rs:161`, `crates/engine/src/session.rs:422`,
   `crates/engine/src/session.rs:450`, `docs/m9-client-ui.md:581`.)

2. **blocking. The digest tests miss two independent omissions in version
   3.** All fixture-free session assertions passed when I independently
   replaced the active horizon on the `tick` line with the boot horizon
   and when I replaced every canonical order payload with the constant
   `set-horizon`. The existing altered-payload case changes the final
   horizon too. The before/after cases likewise change both the horizon
   and the log. Add independent checks for these fields. In scratch tests,
   checking the `tick` line after raising and removing the cap killed the
   first mutation. Comparing histories that reach the same tick, month
   and horizon with orders at the same ticks, `2 → 4` versus `3 → 4`,
   killed the second. Both probes pass on the reviewed code. Removing
   `at_tick` already fails the checked-in digest test.
   (`crates/engine/src/session.rs:605`, `crates/engine/src/session.rs:659`,
   `crates/engine/tests/session.rs:381`, `crates/engine/tests/session.rs:403`,
   `docs/evidence/session-digest-v1.md:88`.)

3. **non-blocking. Qualify what replay detects and update section 5's
   implementation description.** The evidence says a dropped raise makes
   replay fail. That holds when the missing raise makes a requested tick
   unreachable. In a scratch probe I applied a raise at tick 20 and stopped
   at tick 30. Both the empty log and a different legal raise replayed
   successfully to tick 30, and each produced a different digest. This case
   needs the checkpoint digest comparison. Section 5 also still describes
   the engine's two former bounds in the present tense. Record the single
   implemented month horizon and leave default-unbounded client launch and
   checkpoint I/O as client work.
   (`crates/engine/src/session.rs:450`, `crates/engine/src/session.rs:464`,
   `docs/evidence/session-digest-v1.md:38`, `docs/m9-client-ui.md:570`.)

4. **non-blocking. Exercise reset after an order.** Deleting the two new
   reset lines left the fixture-free suite green. The checked-in reset test
   only resets an order-free session. A scratch test extended twice, ran
   past the boot bound and reset. The result matched the fresh boot's
   canonical state on this revision and failed with the mutation.
   (`crates/engine/src/session.rs:391`, `crates/engine/src/session.rs:410`,
   `crates/engine/tests/session.rs:153`.)

5. **non-blocking. Unbounded play can overflow the economy month.**
   `None` lets the clock continue beyond the economy's `u32` range.
   Seeding the session at the legitimate last bounded state with one tick
   per month and both counters at `u32::MAX`, then removing the cap and
   stepping once, panicked in a debug build at the economy increment.
   The normal 24-month fixture and finite horizons fit the counter.
   (`crates/engine/src/session.rs:425`, `crates/engine/src/session.rs:488`,
   `crates/engine/src/session.rs:495`, `crates/engine/src/economy.rs:155`.)

## Verification

- Both sides of the finite horizon use the same month count. The product
  widens both operands before multiplication and computes
  `18_446_744_065_119_617_025` for two `u32::MAX` inputs. The last
  allowed tick still steps its month. Reinstating the old economy cap
  failed the boundary test. Refusing a raise at the exact cap failed the
  boundary and replay tests. Equal and lower finite requests, a second
  removal and a finite request after removal are refused without changing
  the canonical state. Two raises on the same tick replay in log order,
  even when replay ends at that tick.
  (`crates/engine/src/session.rs:414`, `crates/engine/src/session.rs:425`,
  `crates/engine/src/session.rs:483`, `crates/engine/tests/session.rs:248`.)
- In a scratch test I booted independently from the original save, raised
  the cap at ticks 30 and 60, and stopped at tick 103 / month 3. Replaying
  the prefix to tick 47 / month 1 matched the live digest there. Both
  replaying the suffix from that state and replaying the full log from a
  fresh boot matched the uninterrupted run's canonical text at tick 103.
  The checked-in tests also cover the three named replay errors and the
  order-free stretch after the last order.
  (`crates/engine/tests/session.rs:306`, `crates/engine/tests/session.rs:334`.)
- Version 3 hashes the active horizon and the applied order count, payloads
  and ticks. Restoring the version line, multiplying the serialized month
  horizon by ticks per month and stripping the order lines reproduced the
  version 2 synthetic and install-backed acceptance hashes. The same
  conversion reproduced the entire version 2 save-entry report byte for
  byte. The regenerated version 3 report matched the checked-in artifact.
  Its 26 digest fields were the only report differences from the base.
  (`crates/engine/src/session.rs:590`, `docs/evidence/session-digest-v1.md:80`,
  `docs/evidence/save-entry-v1.md:53`.)
- The native boot text printed `stop horizon 720 ticks reached`. The
  observer still boots bounded and takes both horizon values from the
  session, so bounded JSON retains numeric `months` and `horizon_ticks`.
  The observer exposes the session digest on state reads and control
  replies. The code review and install-backed engine golden support the
  observer's new hash.
  (`crates/rt3ctl/src/boot_cmd.rs:400`, `crates/rt3ctl/src/observe_cmd.rs:248`,
  `crates/rt3ctl/src/observe_cmd.rs:258`, `crates/rt3ctl/src/observe_cmd.rs:379`,
  `crates/rt3ctl/tests/observe.rs:176`.)
- PR #155 references #147, which remains open. GitHub returned an empty
  closing-issue list. This slice provides the engine mechanism in section
  5. G12 still blocks C3. The joined checkpoint and timed log on disk,
  transactional writes, named checkpoint and log validation, client order
  effects and C3's four-way perturbation check remain open.
  (`docs/m9-gaps.md:338`, `docs/milestones.md:341`.)
  [PR #155](https://github.com/diegoami/rt3engine/pull/155),
  [#147](https://github.com/diegoami/rt3engine/issues/147)
- On a private Cargo target, all 16 session and all 14 boot tests passed
  with the installation and populated save configured. One observer test
  passed and three failed before serving HTTP. Running the observer
  directly reported `cannot bind 127.0.0.1:0: Operation not permitted
  (os error 1)`. Formatting, workspace Clippy with warnings denied,
  `git diff --check` and the hosted `check` passed. Scratch sources and
  private build outputs were removed. The installation was read-only.
  No emulator or oracle was started.
  [GitHub Actions run](https://github.com/diegoami/rt3engine/actions/runs/46991255798)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
