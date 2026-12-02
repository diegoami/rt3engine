# 150 — session digest covers the AI schedule: implementation review, round 02

**Revision covered:** `9ba8b17a4ee44748c99acf1d01e23b22a8a43882`
("Correct G12 and the design's digest coverage for session version 2 (PR 150)"),
the pull request's head.

**Target proof.** `gh pr view 150 --repo diegoami/rt3engine --json headRefOid,files`
returns `headRefOid = 9ba8b17a4ee44748c99acf1d01e23b22a8a43882` and the file
list `crates/engine/src/session.rs`, `crates/engine/tests/session.rs`,
`crates/rt3ctl/tests/boot.rs`, `crates/rt3ctl/tests/observe.rs`,
`docs/evidence/README.md`, `docs/evidence/observer-v1.md`,
`docs/evidence/save-entry-v1.json`, `docs/evidence/save-entry-v1.md`,
`docs/evidence/session-digest-v1.md`, `docs/m9-client-ui.md`, `docs/m9-gaps.md`,
`docs/milestones.md`, `reviews/150-session-digest-impl-01.md`.
`git rev-parse HEAD` returns `9ba8b17a4ee44748c99acf1d01e23b22a8a43882`; the
two agree, and `git diff 9ba8b17 --stat` is empty, so the tree under review is
exactly the pull request's head. The local diff from the merge base
(`git merge-base origin/main <sha>` = `6b524755aa5775cd13807c18c247f433bc20ceff`)
lists exactly the same thirteen files, so the revision and the file list match
and every finding below names a file in that list.

**Reviewer:** MiniMax-M3 (minimax/MiniMax-M3)
**Mode:** OpenCode (`AGENTS.md`), implementation stage, `design: none`.

---

## Round 1 findings: state of each

Round 1 (`reviews/150-session-digest-impl-01.md`) covered `bc12713` and ended
BLOCK with two blocking and two non-blocking findings. The fixes are in
`1bfa86c` (findings 1, 3) and `9ba8b17` (finding 2 and the design's section 5
bullet). Finding 4 was not addressed in either commit.

**Finding 1 (blocking) — the coverage document's "Not covered" list omitted
four existing `Session` fields. RESOLVED.**
`docs/evidence/session-digest-v1.md:26-29` now carries the second "Not
covered" bullet: "The boot-declared scenario: the map/world, the path, the rail
line's schedule (`Session.schedule`, its stops) and the consist are not hashed.
They are constant across the sessions C3 compares, but two sessions that differ
only in them share a digest." The `schedule` name collision is disambiguated at
`docs/evidence/session-digest-v1.md:17`, where the table row now reads "the AI
next-start counters `player_next_start`, `competitor_next_start` (added in
version 2); not the rail line's `Session.schedule` stops, see below".

I checked the new claim against the code rather than taking it on trust.
`Session` holds exactly fifteen fields (`crates/engine/src/session.rs:144-161`)
and `state_line` (`crates/engine/src/session.rs:453-521`) writes none of
`world`, `path`, `schedule`, `consist`; `grep` over `self.world`, `self.path`,
`self.schedule`, `self.consist` in `crates/engine/src/session.rs` shows those
four are used only in the simulation (lines 334, 338-340, 403-405, 417), never
in the hashed text. `Schedule` is `{ stops: Vec<Stop> }`
(`crates/engine/src/schedule.rs:84-86`), so "the rail line's schedule (its
stops)" is the right description, and `Session.consist` is the *declared*
consist (`crates/engine/src/session.rs:136-138`, `308-309`), not an
order-bought one — so the first bullet's "does not exist in `Session` yet"
remains true of the client's bought consists and does not collide with the
second bullet.

I also reproduced the hole itself, with a temporary probe test (since
removed): two sessions built over the same rules and tick but with a
different `world` (map name and building count), a different rail-line
`schedule` (different stop labels) and a different `consist` produced
**identical** digests — all three assertions passed. The new bullet states
that claim and it is true. The bullet also states the honest limit ("two
sessions that differ only in them share a digest") rather than implying the
gap is closed, and G12 repeats it in the register. Resolved.

**Finding 2 (blocking) — G12's "Current state" asserted the opposite of the
code. RESOLVED.**
`docs/m9-gaps.md:304-314` now reads "as of session version 2 (PR #150) the
digest covers the AI trip schedule (`player_next_start`,
`competitor_next_start`); what it covers, field by field, is in
[session-digest-v1.md](evidence/session-digest-v1.md)." The summary row at
`docs/m9-gaps.md:40` matches ("order-derived state, order ticks, one horizon
(AI schedule done, PR #150)"), and "How to obtain" at
`docs/m9-gaps.md:315-322` drops the AI counters from the work list while
keeping order-derived state, `at_tick` and the single `SetHorizon {months}`
horizon. `docs/m9-client-ui.md:547-557` is aligned in the same commit: the AI
next-start counters move from the "still to come" list into the clause on what
`Session::state_line` "covers today (session version 2)", and the requirement
on the player's track paths, bought consists, chain bindings and running
schedules is unchanged, so the design's proposal is not weakened by the edit.

I checked for the contradiction the finding named and for any second copy of
it: `grep -rn "does not yet include\|not yet include\|AI schedule\|AI trip
schedule\|AI counters\|next_start" docs/ crates/` finds no remaining
repository statement that the digest omits the AI counters. `docs/m9-gaps.md`
is a live register, so this is the file the finding required to change, and it
changed in the change that makes it true. Resolved.

**Finding 3 (non-blocking) — the version-history sentence named only the
`schedule` line and only the engine test file. RESOLVED.**
`docs/evidence/session-digest-v1.md:36-41` now reads "Version 2 changes the
`version` line and adds the `schedule` line, and changes every session
digest. The goldens in the engine, boot and observe tests and the regenerated
save-entry evidence were updated for that reason alone (reverting both edits
reproduces the old golden)." That is the wording round 1 asked for, and the
parenthetical is true: I reverted both edits in `crates/engine/src/session.rs`
(the `schedule` line removed and `SESSION_VERSION` 2 → 1) and
`session_digest_is_stable` failed with `left: "097702ed1c0bc6808298563aa5003697d3b69662516f64de82e1177e1245947f"` — the base revision's golden exactly.
Working tree restored afterwards. Resolved.

**Finding 4 (non-blocking) — the pull request body lacked the ticked done-when
list and the verbatim check output. NOT RESOLVED, and now staler than when
round 1 saw it.**
See finding 1 of this round, below.

---

## What I verified on the current revision

**The engine change is right and unchanged.** `Session::state_line` gains one
line, `schedule {player_next_start} {competitor_next_start}`
(`crates/engine/src/session.rs:508-511`), and `SESSION_VERSION` goes 1 → 2
(`crates/engine/src/session.rs:20`). Those two counters are the whole of the
AI trip schedule the session holds (`crates/engine/src/session.rs:157-158`),
and they are written only in `step_company`
(`crates/engine/src/session.rs:435-441`); nothing else of the AI schedule is
missing.

**The new test is load-bearing.** With only the `schedule` line removed from
`state_line`, `cargo test -p engine --test session
session_digest_covers_the_ai_schedule` FAILS at
`crates/engine/tests/session.rs:232` (base and player digests equal), and with
the line restored all 11 tests in that file pass. The assertion is red before
it is green, and the mutation is the only thing it needed.

**The golden changes are explained exactly.** The base↔head digest mapping is
one-for-one and position-preserving: engine `097702ed…` → `cc603756…`
(`crates/engine/tests/session.rs:219`), `8c97f524…` → `f249a9f1…`
(`crates/engine/tests/session.rs:331`), `ccaa6a2a…` → `d6d2c9e7…`
(`crates/engine/tests/session.rs:405`), `f29f3e81…` → `1f5c6d9a…`
(`crates/engine/tests/session.rs:412`); boot `f29f3e81…` → `1f5c6d9a…`
(`crates/rt3ctl/tests/boot.rs:164`), `51d0cabe…` → `93921a1a…`
(`crates/rt3ctl/tests/boot.rs:395`), `defbb608…` → `4631a144…`
(`crates/rt3ctl/tests/boot.rs:484`), `9bcd9d46…` → `e857d1d1…`
(`crates/rt3ctl/tests/boot.rs:488`); observe `8c97f524…` → `f249a9f1…`
(`crates/rt3ctl/tests/observe.rs:183`). The same digest value appears in the
engine test, the boot test, the observe test and the evidence files for each
state (`f249a9f1…` in `crates/engine/tests/session.rs`,
`crates/rt3ctl/tests/observe.rs` and `docs/evidence/observer-v1.md`;
`d6d2c9e7…` in the engine test, `docs/evidence/save-entry-v1.md` and
`docs/evidence/save-entry-v1.json`; `1f5c6d9a…` in the engine test, the boot
test and both save-entry evidence files). No state was given one digest in
one file and another in another.

**The fixture-backed goldens, unverified in round 1, are now verified against
the installation.** With `RT3_HOME` set to the installation and
`RT3_TRACK_SAVE` set to the absolute fixture path,
`sh tools/evidence.sh check` exits 0 and — the point of the exercise — does
**not** print `RT3_TRACK_SAVE unset; skipping optional save-entry-check`: the
save-entry check ran, not skipped. It compares the producer's regenerated
report against the committed `docs/evidence/save-entry-v1.json` and reports no
drift. `cargo test -p engine --test session` runs all 11 tests with no skip
(`private_fixture_acceptance_run_matches_the_golden` and
`save_start_reads_the_fixture_state` both pass), and the boot and observe
fixture tests pass in `cargo test --workspace`. So the values round 1 could
only check for internal consistency are now reproduced from the installation
itself.

**The evidence JSON changed in digest fields only.** A structural diff of the
old and new `docs/evidence/save-entry-v1.json` finds 26 changed lines, every
one of them a `state_sha256` value; `start`, `end`, the `monthly` months and
ticks, `used` and `missing` are untouched. The PR body's "digest lines only"
is accurate.

**No historical record was rewritten.** `docs/evidence/observer-v1.md` is 8
additions and 0 deletions: the owner's acceptance record — the 720-tick
figures, the hash `8c97f524…`, the 2026-11-28 browser observation and the
acceptance act — stands verbatim at `docs/evidence/observer-v1.md:55-69`, and
the version-2 hash is appended as a separate dated note
(`docs/evidence/observer-v1.md:71-77`) that says the acceptance "stands for
session version 1 and the hash recorded with it". The digest goldens in
`docs/evidence/save-entry-v1.md` are regenerated values, not an acceptance
record.

**C3 is a dated claim change with its check clause untouched.**
`docs/milestones.md:344-348` now says the digest "covers the AI schedule …
as of session version 2 (changed 2026-12-02: the digest previously omitted it,
so a changed AI trip schedule could not be told apart; coverage is documented
in [session-digest-v1.md](evidence/session-digest-v1.md))" — visible, dated,
with its reason, as `PRINCIPLES.md` (*Milestones*) requires. C3's check
clause (`docs/milestones.md:352-356`) is unchanged: it still demands "a test
that changes each of economy, company, the AI's trip schedule and train
movement after the checkpoint and shows the digest differs each time". C3 is
not marked met, and milestone 9's gate (C1–C5) is untouched.

**No persisted format breaks.** `SESSION_VERSION` is used only in the digest
text (`crates/engine/src/session.rs:20,454`). The checkpoint's own `version`
field is the separate `ORDER_STATE_VERSION` (`crates/engine/src/orders.rs:20`,
`crates/rt3ctl/src/orders_cmd.rs:458,479`), whose `state_sha256` is
`OrderState::state_digest`, not the session digest, so existing checkpoints and
order logs are unaffected. `docs/evidence/orders-v1.md` describes that other
value, and the coverage doc says so explicitly
(`docs/evidence/session-digest-v1.md:31-32`).

**The scope is stated honestly and nothing was closed.** The body says
`Refs #147` and `gh pr view 150 --json closingIssuesReferences` is empty, which
is correct: the order-derived state, `at_tick` and `SetHorizon {months}`
remain open under #147, and the body, G12 and the design all say so.

**The gates are green at this revision.** `cargo fmt --all -- --check` clean;
`cargo clippy --workspace --all-targets -- -D warnings` clean (no warnings);
`cargo test --workspace` exit 0 with every test file reporting 0 failed;
`sh tools/evidence.sh check` exit 0 with the save-entry check actually run;
`sh tools/evidence-skip-test.sh` printed "evidence skip regression passed".
(`make` is not installed in this environment, so I ran the Makefile's own
recipes directly: `cargo test --workspace`, `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets -- -D warnings`,
`RT3_HOME=… RT3_TRACK_SAVE=… sh tools/evidence.sh check`, and
`sh tools/evidence-skip-test.sh`.)

---

## Findings

1. **non-blocking** — pull request body: `PRINCIPLES.md` (*Pull requests*)
   requires four parts — "what was built; the done-when, ticked; the check
   output, verbatim; and what was left out" — and this body still has the
   prose summary instead of the verbatim output, the same defect round 1
   raised as finding 4, which no commit in this round addressed. It is now
   also *stale*: the body still shows `- [ ] docs/m9-gaps.md G12 'Current
   state' corrected (file owned by the parallel session; see comment)` as
   unticked, but `9ba8b17` did exactly that, so the list understates what has
   landed. The check output line reads "`make fmt`, `make clippy`, `make test`
   with RT3_HOME and RT3_TRACK_SAVE set: all green, exit 0, evidence check ran
   (not skipped), evidence skip regression passed." — a paraphrase, not the
   output; PR #146's body uses the `## Check output` code-block form with the
   real gate output. This is not material to the change's behaviour and does
   not block it, but the body should carry the ticked done-when (including the
   G12 item, now done) and the gate output verbatim before the merge, since
   the body is the durable record the protocol points at.

2. **non-blocking** — `docs/m9-client-ui.md:553`: the reflow left one line at
   87 characters where the rest of the file wraps at 77 or fewer (the base
   file's longest line was 77). Purely cosmetic, but the file is a design
   document a builder reads, and the overlong line breaks the wrapping of the
   whole bullet. Wrapping it to the file's width is enough.

---

## Checks I ran, and checks I could not run

Ran at `9ba8b17` with `RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad
Tycoon 3"` and `RT3_TRACK_SAVE="$PWD/review-tmp/saves/b1.gms"`:
`cargo fmt --all -- --check` (clean); `cargo clippy --workspace --all-targets
-- -D warnings` (clean, no warnings); `cargo test --workspace` (exit 0, every
test binary 0 failed); `cargo test -p engine --test session` (11 passed, 0
failed, none skipped); `sh tools/evidence.sh check` (exit 0, the save-entry
check ran — it printed the three unrelated optional skips but **not** the
save-entry skip); `sh tools/evidence-skip-test.sh` (passed). Mutations, each
reverted immediately and the tree confirmed clean afterwards: removing only
the `schedule` line from `state_line` (the new test goes red at
`crates/engine/tests/session.rs:232`); reverting both the `schedule` line and
`SESSION_VERSION` (the old golden `097702ed…` is reproduced exactly); a
temporary probe test asserting that a different `world`, a different
rail-line `schedule` and a different `consist` share a digest (passes — the
"Not covered" claim is true).

**Not run:** nothing was skipped for lack of fixtures — unlike round 1, every
install-backed check ran here. The emulator and the oracle were not booted and
no capture lock was taken, per the reviewer's scope. Nothing was pushed, no
comment was posted, and no issue was created or edited.

---

## Summary

The two blocking findings from round 1 are resolved, and I confirmed each
against the code rather than against the fix's own description: the coverage
document now lists the four unhashed `Session` fields and disambiguates the
`schedule` collision, and a probe reproduces the claim that they share a
digest; G12's "Current state", its summary row, its "How to obtain" list and
the design's section 5 bullet now agree with the code and with each other,
and no statement anywhere in the repository still says the digest omits the
AI counters. The non-blocking finding 3 is resolved, and its parenthetical
claim ("reverting both edits reproduces the old golden") is true — I
reproduced it.

The engine change itself remains correct and minimal: both AI counters are
covered, the test is genuinely load-bearing, every golden change is explained
exactly by the two source edits, the digests agree one-for-one across the
engine, boot, observe and evidence files, the evidence artifact changed in
digest fields only, the owner's acceptance record stands, C3's change is
dated and reasoned with its check clause untouched, and no persisted format
breaks. The gates are green at this revision, and the fixture-backed goldens
that round 1 could only check for internal consistency are now reproduced
from the installation by the evidence check itself.

Two non-blocking findings remain, both in the pull request body and in one
wrapped line of the design document; neither affects the change's behaviour.
I also checked what the fixes introduced and found no regression: the
design's edit aligns the coverage list without weakening the requirement on
order-derived state, and the G12 edit narrows the gap's scope to exactly the
work that remains under #147.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE
