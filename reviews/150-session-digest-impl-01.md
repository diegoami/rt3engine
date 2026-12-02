# 150 — session digest covers the AI schedule: implementation review, round 01

**Revision covered:** `bc127133ad85932228a1e26468478f8271fdf008`
("Cover the AI schedule in the session digest (#147, part 1)").

**Target proof.** `gh pr view 150 --repo diegoami/rt3engine --json headRefOid,files`
returns `headRefOid = bc127133ad85932228a1e26468478f8271fdf008` and the file
list `crates/engine/src/session.rs`, `crates/engine/tests/session.rs`,
`crates/rt3ctl/tests/boot.rs`, `crates/rt3ctl/tests/observe.rs`,
`docs/evidence/README.md`, `docs/evidence/observer-v1.md`,
`docs/evidence/save-entry-v1.json`, `docs/evidence/save-entry-v1.md`,
`docs/evidence/session-digest-v1.md`, `docs/milestones.md`.
`git rev-parse HEAD` returns `bc127133ad85932228a1e26468478f8271fdf008`. The two
agree. The local diff from the merge base
(`git merge-base origin/main <sha>` = `6b524755aa5775cd13807c18c247f433bc20ceff`)
lists exactly the same ten files, so the revision and the file list match and
every finding below names a file in that list.

**Reviewer:** MiniMax-M3 (minimax/MiniMax-M3)
**Mode:** OpenCode (`AGENTS.md`), implementation stage, `design: none`.

---

## What I verified

**The digest change itself is correct and complete for the AI schedule.**
`Session::state_line` gains one line, `schedule {player_next_start}
{competitor_next_start}` (`crates/engine/src/session.rs:508-511`), and
`SESSION_VERSION` goes 1 → 2 (`crates/engine/src/session.rs:20`). Those are the
only two fields of the AI trip schedule the session holds
(`crates/engine/src/session.rs:157-158`), and both are set only in
`step_company` (`crates/engine/src/session.rs:435-441`). Nothing else of the AI
schedule is missing.

**The new test is load-bearing (red before green).** I removed only the
`schedule` line from `state_line` and re-ran
`cargo test -p engine --test session session_digest_covers_the_ai_schedule`:
it FAILED at `crates/engine/tests/session.rs:232` (base and player digests
equal). With the line restored, all 11 tests pass. The test therefore proves
what it claims, and the mutation is the only thing it needed.

**The golden changes are explained exactly, and by nothing else.** I reverted
both the `version` line (2 → 1) and the `schedule` line and re-ran
`session_digest_is_stable`: it reproduced the *old* golden
`097702ed1c0bc6808298563aa5003697d3b69662516f64de82e1177e1245947f` exactly.
So every golden change in this PR is accounted for by those two edits and by
nothing else. (Working tree restored; `git status` clean; tests green again.)

**Cross-file digest consistency holds for the same state.** Engine ↔ boot ↔
observe ↔ evidence pair up one-for-one and the pairing is preserved from the
base revision: engine `1f5c6d9a…` (save start after 720 ticks,
`crates/engine/tests/session.rs:412`) = boot `1f5c6d9a…`
(`crates/rt3ctl/tests/boot.rs:164`) = `docs/evidence/save-entry-v1.json` end
digest; engine `f249a9f1…` (`crates/engine/tests/session.rs:331`) = observe
`f249a9f1…` (`crates/rt3ctl/tests/observe.rs:183`); engine `d6d2c9e7…`
(`crates/engine/tests/session.rs:405`) = the start digest in
`docs/evidence/save-entry-v1.md:54`. No state was given a different digest in
one file than in another.

**The evidence JSON changed in digest fields only.** A structural diff of the
old and new `docs/evidence/save-entry-v1.json` finds 26 differences, every one
of them a `state_sha256` value; `start`, `end`, `monthly` months/ticks, `used`
and `missing` are untouched. The PR body's "digest lines only" is accurate.

**No historical record was rewritten.** `docs/evidence/observer-v1.md` is
8 additions and **0 deletions**: the owner's acceptance record — the 720-tick
figures and the hash `8c97f524…`, the 2026-11-28 browser observation and the
acceptance act — stands verbatim, and the version-2 hash is appended as a
separate dated note (`docs/evidence/observer-v1.md:71-77`). The digest goldens
in `docs/evidence/save-entry-v1.md` are regenerated values, not an acceptance
record. The claims file change is a legitimate claim change under
`PRINCIPLES.md` (*Milestones*): visible, dated 2026-12-02, with its reason in
the same commit, and the **check clause is untouched** — C3 still demands "a
test that changes each of economy, company, the AI's trip schedule and train
movement after the checkpoint and shows the digest differs each time", so C3 is
not marked met. The scope added to C3 is the scope it already had.

**The PR body is honest about scope.** It says `Refs #147 (part 1: …)` and
`gh pr view 150 --json closingIssuesReferences` is empty, which is correct: the
order-derived state, `at_tick` and `SetHorizon {months}` remain open, and the
body says so and points at `docs/m9-client-ui.md` section 5 and
`docs/m9-gaps.md` G12.

**No persisted format breaks.** `SESSION_VERSION` is used only in the digest
text (`crates/engine/src/session.rs:20,454`); the checkpoint's own `version`
field is the separate `ORDER_STATE_VERSION` (`crates/engine/src/orders.rs:20`,
`crates/rt3ctl/src/orders_cmd.rs:458,479`), and its `state_sha256` is
`OrderState::state_digest`, not the session digest — so existing checkpoints
and order logs are unaffected.

---

## Findings

1. **blocking** — `docs/evidence/session-digest-v1.md:20-25`: the "Not covered"
   list is incomplete, and it is incomplete in the one place a reader looks to
   find what the digest does *not* cover. `Session` holds four fields that the
   digest does not hash and that the list does not mention:
   `world`, `path`, `schedule` (the `Schedule` struct of stops) and `consist`
   (`crates/engine/src/session.rs:144-161`). I confirmed the hole is real, not
   theoretical: with a temporary test (since removed) two sessions built over
   the same rules and tick but with a different `consist`, a different `world`
   (map name and building count) and a different `schedule` (different stop
   labels) produced **identical** digests — all three scratch assertions
   passed. The first bullet's wording, "Order-derived state of the interactive
   client … does not exist in `Session` yet", is true of `OrderState`
   (`crates/engine/src/orders.rs:99-104`) but reads as a statement that no
   uncovered `Session` state exists today, which is not the case. The
   `schedule` name collision compounds it: the table's `schedule` row is the AI
   counters, while `Session.schedule` is the rail line's stops, and the doc
   never says the latter is unhashed — a reader of `session.rs` would conclude
   the rail-line schedule is covered. This document is the deliverable that
   discharges "documenting what the digest covers" (C3, `docs/milestones.md`;
   issue #147 step 3), and a coverage record whose negative half omits four
   existing fields does not discharge it. Fix: list the four fields under "Not
   covered" (one line: "the boot-declared scenario — map/world, path, rail-line
   schedule and consist — is not hashed; it is constant across the sessions C3
   compares, but two sessions differing only in it share a digest"), and
   disambiguate the `schedule` row (e.g. "the AI next-start counters").

2. **blocking** — `docs/m9-gaps.md:304-312`: G12's "Current state" now asserts
   the opposite of the code. It reads "C3 requires the session digest to cover
   the AI trip schedule (`player_next_start`, `competitor_next_start`), which
   `Session::state_line` does not yet include." After this change it does
   include them. `docs/m9-gaps.md` is a live tracker, not a historical record —
   this project updated it in four separate review rounds of PR #146 — and this
   PR updated the very same fact in `docs/milestones.md` while leaving the
   register asserting the opposite, so the repository now contradicts itself
   about the change's central claim. `PRINCIPLES.md` (the ownership map) is
   explicit that "a contradiction found between files is recorded as a defect and
   fixed in the change that found it". G12's *scope* stays open (the
   order-derived state, `at_tick`, the horizon) and the issue stays open, but
   the "Current state" sentence must be corrected in this change.

3. **non-blocking** — `docs/evidence/session-digest-v1.md:32-34`: "The golden
   digests in `crates/engine/tests/session.rs` were updated for this reason
   alone." "This reason" reads as the added `schedule` line, but the `version`
   line also changed (1 → 2) and both are needed: reverting the two together
   reproduces the old golden exactly (verified above), reverting one does not.
   The sentence also names only the engine test file, while goldens changed in
   `crates/rt3ctl/tests/boot.rs` (four digests) and
   `crates/rt3ctl/tests/observe.rs` (one) as well. Suggested wording: "Version
   2 changes the `version` line and adds the `schedule` line, and changes every
   session digest; the goldens in the engine, boot and observe tests and the
   regenerated save-entry evidence were updated for that reason."

4. **non-blocking** — pull request body: `PRINCIPLES.md` (*Pull requests*)
   requires four parts — "what was built; the done-when, ticked; the check
   output, verbatim; and what was left out". The body has the first and the
   last; the ticked done-when list and the verbatim check output are missing,
   the latter replaced by the prose "Gates: fmt, clippy, test with RT3_HOME
   set, evidence check ran." Every other recent pull request in this repository
   uses the `## Done when` / `## Check output` form with the actual gate output
   (PR #146, PR #130). The one line is not the same as the output.

---

## Checks I ran, and checks I could not run

Ran: `cargo fmt --check` (clean); `cargo clippy -p engine --all-targets`
(clean, no warnings); `cargo test -p engine --test session` (11 passed, 0
failed) at the PR head, and again with the `schedule` line removed (the new
test goes red) and with both edits reverted (the old golden is reproduced) —
the working tree was restored and is clean; `sh tools/evidence-skip-test.sh`
(passed).

**Not run, because `RT3_HOME`, `RT3_TRACK_SAVE` and `RT3_SAVE` are unset in
this environment:** the install-backed checks — `make evidence-check` /
`make evidence-regen` against `docs/evidence/save-entry-v1.json`, and the
`RT3_HOME`-dependent tests in `crates/engine/tests/session.rs`
(`private_fixture_acceptance_run_matches_the_golden`,
`save_start_reads_the_fixture_state`) and `crates/rt3ctl/tests/{boot,observe}.rs`.
Those tests **self-skip** without the fixtures, so the golden digests for the
fixture-backed states (`f249a9f1…`, `d6d2c9e7…`, `1f5c6d9a…`, `93921a1a…`,
`4631a144…`, `e857d1d1…`) are **unverified by me**: I confirmed they are
internally consistent (same state ⇒ same digest across engine, boot, observe
and the evidence files) and that the two engine goldens I could run
(`cc603756…`, and the synthetic stability golden) pass, but I did not reproduce
the fixture-backed values against the installation. The evidence JSON's
regeneration is likewise verified structurally (digest fields only), not by
re-running the producer command.

No emulator or oracle was booted and no capture lock was taken, per the
reviewer's scope. Nothing was pushed and no comment was posted.

---

## Summary

The engine change is right: both AI counters are covered, the test is
genuinely load-bearing, the golden changes are explained exactly by the two
source edits, the digests agree across every file, the evidence artifact
changed in digest fields only, no historical record was rewritten, the owner's
acceptance stands, the C3 change is dated and reasoned with its check
untouched, and the PR body does not overstate what it did.

Two blocking findings remain, both in the documentation this change is
responsible for: the new coverage document leaves four existing `Session`
fields out of its "Not covered" list and is open to being read as saying the
rail-line schedule is hashed, and the live gaps register now contradicts the
code about the very fact this change fixed. Both are small, local edits to
files already in this pull request's file list.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK
