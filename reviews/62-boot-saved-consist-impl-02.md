# Review — PR #115, boot with a saved consist on request (#62), round 2

- **Revision reviewed:** `9715252c481e06af267dc11fd1ee40d0ed6d8d93` —
  "Pin saved-consist boot fares and refusal behavior (#62)", the head of pull
  request #115 (`feat/62-boot-saved-consist`, base `main`). This is the
  revision that carries round 1's fix; the round-1 record
  (`reviews/62-boot-saved-consist-impl-01.md`) covered the earlier
  `966fac881578c25e177443751e646c3019d0b2e0`.
- **Files checked** — the pull request's file list, from
  `gh pr view 115 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/engine/src/session.rs`
  - `crates/engine/tests/session.rs`
  - `crates/rt3-kit/src/typed.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/src/company_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
  - `docs/evidence/typed-formats-v1.md`
  - `reviews/62-boot-saved-consist-impl-01.md`
- **How the target was shown.** `gh pr view 115 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  9715252c481e06af267dc11fd1ee40d0ed6d8d93` and exactly the ten files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `9715252c481e06af267dc11fd1ee40d0ed6d8d93`), and `git diff --name-only
  0f7bc6775e4e88ae0015963a981df36cae54f494..HEAD` printed the same ten files
  in the same order. The revision held equals the named target and the file
  list equals the change's file list, so this is the right tree.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 2 of the implementation stage,
  re-reviewing round 1's fixes. Per `PRINCIPLES.md` (*Reviewer sessions*), a
  re-review after fixes may continue the round-1 reviewer session; this round
  ran in the same session as round 1 and re-reads the current revision.
- **Reviewer substitution (owner-directed).** Unchanged from round 1:
  `AGENTS.md:14` and `CLAUDE.md:47` name `opencode-go/gpt-6-luna#high` as the
  reviewer of each change, and the owner directed this review to MiniMax-M3.
  The substitution is recorded as the protocol requires (*Fallback*,
  `PRINCIPLES.md`); the assignment table in `AGENTS.md` is unchanged by this
  review. The invariant the table protects holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family. I took no part in the implementation and hold no context from it.

## What this round covers

The diff from round 1's revision `966fac881578c25e177443751e646c3019d0b2e0`
to this revision is three files: `crates/engine/tests/session.rs` (+41),
`crates/rt3ctl/tests/boot.rs` (+22) and round 1's own record. **The
production code is identical**: `git diff --exit-code
966fac881578c25e177443751e646c3019d0b2e0..HEAD -- 'crates/engine/src'
'crates/rt3-kit/src' 'crates/rt3ctl/src' 'docs'` exits 0, and the stat over
those paths is empty. This round is therefore purely about the change's
verification, which is exactly what round 1's blocking finding was about.

Round 1's two findings:

- **Finding 1 (blocking)** — the saved-consist run's fare was never pinned; the
  only fare-bearing assertion was a relative `assert_ne!` between the
  saved-consist run and the declared run, so mutating the fare on the saved
  path left the test green. The fix named: pin the opt-in run's end digest to
  the value the saved consist produces, keep the relative `assert_ne!`, and add
  a `crates/engine/tests/` case for `from_save_with_resolved_consist`.
- **Finding 2 (non-blocking)** — the type-key refusal ("unknown or ambiguous
  saved vehicle type") was not exercised by the change's own test.

Both are addressed by this revision, as I verified below.

## What I verified

**The two required tests**, run with the inherited `RT3_HOME` and
`RT3_TRACK_SAVE` (no capture lock is needed for plain cargo gates,
`docs/environment.md`):

- `cargo test -p rt3ctl --test boot boot_uses_the_saved_consist_on_request` →
  `ok` (1 passed, 0 failed, 9 filtered out).
- `cargo test -p engine --test session
  resolved_saved_consist_earns_fares_for_ordinary_cars` → `ok` (1 passed,
  0 failed, 9 filtered out).

The full suites are green as well: `cargo test -p engine --test session` → 10
passed, `cargo test -p rt3ctl --test boot` → 10 passed. `cargo fmt --all --
--check` is clean and `cargo clippy -p rt3ctl -p engine -p rt3-kit
--all-targets -- -D warnings` is clean.

**The absolute digest is real and it is the saved-consist digest.** I ran the
CLI on the fixture with `--saved-consist --calendar --json` and read the
report: the end digest is
`51d0cabe382bcbbbf30bf93d1291814af8db46eb37314387f0c7432343978248`, exactly
the value `crates/rt3ctl/tests/boot.rs:395` now asserts, and the declared run
still produces `f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea`.
The report's `consist` object is `{"source": "save", "locomotive": "PlanetL",
"cars": ["Flatbed", "Boxcar"], "tender_type_id": "PlanetT", "vehicle_type_ids":
["PlanetL", "PlanetT", "FlatA", "BoxA"]}`. The relative `assert_ne!` is kept
alongside the absolute one, as the fix asked.

**The engine case's numbers are the engine's own.** I recomputed the new
engine test's expectations independently, by driving
`Session::from_save_with_resolved_consist` myself and reading the company's
own counters: `start.cars = 4`, `consist.car_count() = 2`, player 3 trips with
revenue 1500, competitor 1 trip with revenue 500, end digest
`51d0cabe382bcbbbf30bf93d1291814af8db46eb37314387f0c7432343978248`. The
arithmetic is the engine's own rule, not a number typed into the test: the
fare is `fare_per_car_trip * car_count()` (`crates/engine/src/session.rs:369`),
i.e. `250.0 × 2 = 500` per trip, so 3 player trips give 1500 and the single
competitor trip gives 500 (`crates/engine/src/company.rs:35`,
`crates/engine/src/company.rs:99-114`). The engine's end digest equals the
CLI's saved-consist digest, so the two new assertions pin the same run.

**The doubled-fare-rate mutation is caught, by both new assertions.** I
rebuilt the mutation family in a separate detached worktree at this revision,
confirming each mutation took effect before trusting its result:

| mutation | engine test | CLI test |
|---|---|---|
| fare per car doubled (`fare_per_car_trip * 2.0 * car_count()`) | **red** — `3000.0 != 1500.0` at `session.rs:438` | **red** — digest `f29f3e81…` != `51d0cabe…` at `boot.rs:393` |
| saved path charges the old four-car count (`* 4.0 * car_count()`) | **red** — `6000.0 != 1500.0` at `session.rs:438` | **red** — digest `c0adfc9e…` != `51d0cabe…` at `boot.rs:393` |
| tender counted as an ordinary car (CLI resolution) | n/a | **red** — the count check refuses the start at `boot.rs:364` |

The doubled-fare case is the sharpest one and it is now caught on both sides.
Under that mutation the saved-consist run's digest moves to
`f29f3e81312fd560abf3fb07ba5fc3ff2c5e5e25472310a1454bdb0cd18e2bea` — which is
*exactly* the declared run's digest, the coincidence round 1 flagged. Round 1
noted that this made the mutated saved run indistinguishable from the old
four-car behaviour by digest alone; the absolute assertion now separates the
two, and the relative `assert_ne!` alone could not have. The engine test's
`assert_eq!(session.player.revenue, 1500.0)` catches the same mutation
independently of any digest, which is the redundancy the fix asked for.

**The CLI reaches the unknown-key refusal.** Round 1's finding 2 asked for
this; the test now damages the first car's saved type key and asserts the
type-key refusal. I checked the new byte arithmetic rather than assuming it.
The test computes `first_car_key = parsed.cars.end_offset - car_bytes + 8 +
0x36a`; I reproduced that computation against the fixture with the
repository's own parser and it lands at `0x570f59`, where the bytes are
exactly `PlanetL\0` — the type-key field of the *first* car record, which is
the lead vehicle of the chain (the decoder reads that same `0x36a` offset at
`crates/rt3-kit/src/rail.rs:216`). The test's own guard asserts the bytes are
`PlanetL\0` before overwriting them, so a mis-targeted offset fails loudly
rather than silently.

I then confirmed the refusal end to end, from the CLI itself on a copy of the
fixture with that key set to `Unknown\0`:

```
$ rt3ctl sim boot --save <copy> --path "$RT3_HOME" --months 24 \
      --station 0:Bath --station 1:Gloucester --saved-consist --json
exit=1
stdout: (0 bytes)
stderr: rt3ctl: unknown or ambiguous saved vehicle type "Unknown"
```

The default `--json` run on that same damaged save still succeeds with exit 0
and a 6299-byte report, so the refusal is specific to the opt-in path. The
message string appears at exactly one place in the source
(`crates/rt3ctl/src/boot_cmd.rs:397`), so this assertion cannot be satisfied
by the wrong refusal.

**The link restore in the new test is load-bearing, not decorative.** The new
case reuses the bytes already damaged for the link refusal, so it restores the
train link at `+0x41` before damaging the type key. I checked that this step
is necessary: with the link left zeroed and the type key damaged, the CLI
refuses with `invalid saved train consist` and never reaches the type-key
check. The restore is therefore what makes the new assertion reach the
refusal it names, and the test's refusal surface is complete rather than
asserted in name only.

**Scope discipline.** The change is confined to the pull request's file list;
production code is unchanged from round 1's revision, so no behaviour moved.
The new assertions add no runtime dependency, touch no original game bytes,
and write only into the test's own temporary copies. The installation behind
`RT3_HOME` was not modified during this review, and the fixture save is
untouched.

## Findings

No reproduced issues. Round 1's blocking finding (the unpinned fare) is fixed
by the absolute digest plus the engine's revenue assertions, and both were
shown to go red on the fare mutations; round 1's non-blocking note (the
uncovered type-key refusal) is addressed by a case that demonstrably reaches
that refusal.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #115 received MiniMax-M3's round-2 AGREE on
  `9715252c481e06af267dc11fd1ee40d0ed6d8d93`. The round-one and
  round-two comments matched their final signed reviews byte for
  byte. The only commit after the reviewed candidate recorded
  the final review.
- The populated save runs with its Planet locomotive and two ordinary cars.
  The fixture test verifies saved order, tender identity, text and JSON,
  compatibility with `--calendar`, deterministic replay, and refusal
  of a broken link or unknown vehicle key before a report.
- The round-two CLI check pins the final digest. The engine check
  measures 1500.0 revenue for three player trips and 500.0 for one
  competitor trip. A doubled saved-path fare rate passes the original
  relative assertion and fails both revised assertions. The tests-only
  correction leaves the production diff identical to round one.
- The typed catalogue check confirms that all 66 matching locomotive
  references use stored kind 2. Default boot text and JSON matched
  the merge base byte for byte.
- `make fmt clippy test` passed with all five fixture variables and
  `RUST_TEST_THREADS=1`. All 162 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46553814884)
  and GitGuardian before the merge at `ec4859ef5dda9104e06c1947c3d40c6dca50c3d4`.

— Codex, completion coordinator
