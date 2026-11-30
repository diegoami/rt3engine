# Review — Boot calendar (issue #8, PR #103), implementation review, round 01

- **Revision reviewed:** `88fea0c5c643398b4ac8b943cfcae3f5364ecc2c` — the head
  of pull request #103, branch `feat/8-boot-calendar`.
- **Target proof.** `gh pr view 103 --repo diegoami/rt3engine --json
  headRefOid,files` reports head
  `88fea0c5c643398b4ac8b943cfcae3f5364ecc2c` and this file list:

  ```text
  crates/rt3-kit/src/calendar.rs
  crates/rt3ctl/src/boot_cmd.rs
  crates/rt3ctl/src/main.rs
  crates/rt3ctl/tests/boot.rs
  docs/evidence/save-entry-v1.md
  ```

  The detached `HEAD` under review is that same commit (`git rev-parse HEAD` →
  `88fea0c5c643398b4ac8b943cfcae3f5364ecc2c`). `git merge-base origin/main
  HEAD` gave `7b11ae12c8a83707f1cb79578dc4bbe84d8baa03`, and
  `git diff --name-only 7b11ae1..88fea0c` printed exactly those five files, in
  the same set and with the same per-file line counts as the pull request's
  list (`calendar.rs` +16 −0, `boot_cmd.rs` +81 −12, `main.rs` +1 −1,
  `tests/boot.rs` +107 −0, `save-entry-v1.md` +20 −1). The revision held
  equals the named target and the file list equals the change's file list, so
  this is a review of the named change and not of a wrong tree. Every finding
  below names a file in that list.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base:
  - `crates/rt3-kit/src/calendar.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
- **Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), directed by the owner — a
  different model family from the implementer (`zai-coding-plan/glm-5.3`), as
  the assignment rule requires.
- **Mode:** OpenCode (`AGENTS.md`), implementation stage. The project slot
  records `design: none`, so this review alone decides the change.

## What the change does

`rt3ctl sim boot` gains an opt-in `--calendar` flag. When it is given, the
save's validated scenario calendar (decoded in the previous round,
`crates/rt3-kit/src/calendar.rs`) anchors the report's dates: the saved
current date labels tick 0, and every elapsed month advances that date by one
month of the game's 28-day-month calendar, preserving day and time.

- `crates/rt3-kit/src/calendar.rs:17-31` adds `Date::checked_add_months`,
  which advances by whole months on a `year*12 + (month-1)` index and refuses
  a result past year 65535.
- `crates/rt3ctl/src/boot_cmd.rs:157-172` reads the calendar only under the
  flag, refusing an invalid calendar and a horizon past the representable
  date before any output is produced.
- `crates/rt3ctl/src/boot_cmd.rs:298-315` and `:418-442` add the date labels
  to the text and JSON reports, and `missing_fields` takes the calendar into
  account for the `calendar_date` gap's cause.
- `crates/rt3ctl/tests/boot.rs:233-339` adds the focused regression.

## Findings

1. **non-blocking — the focused test does not protect the default report's
   text; the evidence gate does.**
   The new test's compatibility assertion
   (`crates/rt3ctl/tests/boot.rs:296-314`) compares the opt-in report against
   the default run's report after substituting the default's `calendar_date`
   cause, so it holds the *opt-in* report to the default but not the default
   to itself. I confirmed this by mutation: changing the default cause text
   in `crates/rt3ctl/src/boot_cmd.rs:451` ("...the run starts at month 0" →
   "...(v2)") left `boot_reports_the_saved_calendar_on_request` green, and
   the pre-existing `boot_runs_the_fixture_save_deterministically` green too,
   since it only asserts the cause is non-blank. The change of default text
   *is* caught one level up: `sh tools/evidence.sh check` with
   `RT3_HOME` and `RT3_TRACK_SAVE` set reports
   `evidence drift: docs/evidence/save-entry-v1.json` and exits 1, because
   `tools/evidence.sh:223` produces that artifact with
   `rt3ctl sim boot --save "$RT3_TRACK_SAVE" --months 24 --station 0:Bath
   --station 1:Gloucester --json` and no `--calendar`. So the default report
   is still protected, by the artifact gate that exists for exactly that
   purpose; the focused test merely does not add a second net there. This
   division is pre-existing and this change neither weakens the artifact gate
   nor hand-edits a generated file. I do not hold the merge for it.

No blocking finding remains.

## What I verified, and how

**The date projection against the elapsed-month clock.** The engine's month is
a declared 30 ticks (`crates/rt3ctl/src/boot_cmd.rs:28`), the game's calendar
month is 28 days (`crates/rt3-kit/src/calendar.rs:83`), and the two clocks are
not physically related — the project establishes no tick-to-game-minute
correspondence anywhere. The change is honest about this: it calls the saved
date "a report anchor" (pull-request scope note) and keeps the simulation on
its elapsed-month clock, so the projected dates label the report, not the
simulation's own state. The `calendar_date` gap stays in the list with the
cause "the saved date anchors the report; the simulation still starts at
elapsed month 0"
(`crates/rt3ctl/src/boot_cmd.rs:449`), which is true, and the divergences
section of `docs/evidence/save-entry-v1.md` still records that the save's own
date is not used as state. I checked that `end.month` equals `boot.months`
(the economy's month counter advances once per `ticks_per_month` ticks and is
capped at `rules.months`, `crates/engine/src/session.rs:279-284`), so the end
date is inside the horizon the guard checks.

**Year rollover.** `checked_add_months`
(`crates/rt3-kit/src/calendar.rs:22-29`) computes on a `year*12 + (month-1)`
index, so the rollover is arithmetic, not a special case. I reproduced it
outside the crate: from the fixture's 1829-02 the sequence runs
1829-03 … 1829-12, 1830-01 … 1830-02 for twelve elapsed months, and the
one-month-past-the-year-end case gives 1830-01. The CLI confirms the same on
the fixture: month 10 is `1829-12-13 03:00` and month 11 is
`1830-01-13 03:00`, and the text report shows the same boundary.

**Horizon bounds.** The guard refuses a horizon whose year exceeds 65535
(`crates/rt3ctl/src/boot_cmd.rs:162-168`). I located the exact boundary
independently: from the fixture's 1829-02, 764482 elapsed months reach
65535-12 and are accepted — the report's end date is `65535-12-13 03:00`
with 764482 monthly entries — while 764483 months are refused with exit code
1, an empty stdout and `rt3ctl: <fixture>: calendar horizon exceeds year
65535` on stderr. The boundary is exact, with no off-by-one.

**Default output compatibility.** I built the merge-base revision
`7b11ae1` and the candidate and ran both binaries against the same fixture
with `--months 12 --station 0:Bath --station 1:Gloucester`:

- text mode, no `--calendar`: byte-identical (sha256
  `e51a614d8c6c690861f6b1596e86552ca10f06fa0fd0fd5cd19ea5d21879b66f` for
  both);
- JSON mode, no `--calendar`: byte-identical (sha256
  `c7b0fd4a8bae0cf380e54e4e3f85c389414cc4f7ff5598d0524f1a646ed68a94` for
  both).

`sh tools/evidence.sh check` with the fixture variables set exits 0, so the
committed `docs/evidence/save-entry-v1.json` still matches the default
output; the change did not hand-edit a generated artifact.

**Invalid-calendar refusal.** The refusal happens at
`crates/rt3ctl/src/boot_cmd.rs:157-161`, before the map load and before any
`println!`, so "fails with no report" is true rather than merely intended. I
confirmed on the fixture with one byte of the stored minute counter flipped:
the opt-in invocation exits 1 with an empty stdout and
`invalid scenario calendar` on stderr, while the same file without
`--calendar` still succeeds.

**The regression is real, and the assertions bite.** I copied the new test
onto the merge-base revision and ran it: it fails with the unknown-option
error the pull-request body quotes, because the old CLI does not know
`--calendar`. The assertion is made to fail before it is made to pass, on the
revision the change fixes. I then mutated the candidate to see what a passing
check would have caught:

| Mutation | Caught by the new test |
|---|---|
| year rollover dropped from `checked_add_months` (`calendar.rs:26`) | yes — `1829-01-13` vs `1830-01-13` |
| horizon guard removed (`boot_cmd.rs:162-168`) | yes — exit code 0 vs 1 |
| invalid calendar silently falls back instead of refusing | yes — exit code 0 vs 1 |
| the calendar leaks into the default report's `months` value | yes — "calendar only changes report metadata" |
| the default `calendar_date` cause text changed | no — caught by `evidence.sh check` instead (finding 1) |

The opt-in path is therefore guarded on the rollover, the horizon, the
refusal and the isolation of the calendar from the default report.

**Gates on the revision.** `cargo fmt --all -- --check` → exit 0.
`cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
`cargo test --workspace` → exit 0, 152 tests passed, no failures.
The two focused checks:

```text
cargo test -p rt3-kit calendar
test calendar::tests::reads_calendar_and_rejects_invalid_frames ... ok
test map::tests::checks_calendar_in_private_saves ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 74 filtered out

bash /tmp/rt3-boot-calendar-fixture-test.sh <checkout> boot_reports_the_saved_calendar_on_request
test boot_reports_the_saved_calendar_on_request ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 80.56s
```

GitHub CI run `46456932908` on the `check` workflow is `success` on head SHA
`88fea0c5`. The full-workspace gates are tracked separately from this review.

**The documentation claims match the code.** `docs/evidence/save-entry-v1.md`
claims that the saved current date labels tick 0 and that each 30-tick month
boundary advances it by one month of the 28-day-month calendar, preserving
day and time; that the JSON gains `calendar.scenario_start`,
`calendar.saved_current` and `calendar.stored_minutes` plus a `date` on
`start`, each `monthly` entry and `end`; that an invalid calendar or a
horizon past year 65535 stops the run before it emits a report; and that the
default report and simulation digests are identical to v1. Each is what I
observed above — the fixture's tick 0 is `1829-02-13 03:00`, tick 30 is
`1829-03-13 03:00` and tick 330 is `1830-01-13 03:00`, exactly as the
document states. The doc's `## Optional report dates` section is prose beside
the generated artifact, not the artifact itself; the generated
`save-entry-v1.json` was not touched.

**Scope and conventions.** The change is confined to the five files of the
pull request's list and each is necessary to the stated aim: the month
arithmetic, the command, the usage line, the regression and the findings
document. Nothing unrelated was folded in. The `missing_fields` doc comment
was corrected from "it names what the report's `declared` block stands in
for" to "it names the original state the simulation cannot restore"
(`crates/rt3ctl/src/boot_cmd.rs:446`), which is the accurate statement now
that the saved date is read rather than declared under the flag; the ten gap
fields and their causes are otherwise unchanged, and the default cause text
is preserved exactly, which is why the default JSON is byte-identical.

English throughout; comments in the imperative. The original installation and
the fixture were read only — the fixture's digest is unchanged after the runs
and the working tree is clean — and no original game bytes appear in the
change or in this record. No absolute path from this machine is quoted in the
repository content; the fixture is referred to through the project's own
environment-variable convention. The change touches no display pipeline, so no
emulator was booted and no capture lock was needed.

The project slot records `design: none`, so the implementation review alone
decides the change. Finding 1 is non-blocking, so no blocking finding
remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #103 merged after MiniMax-M3's round-1 AGREE on
  `88fea0c5c643398b4ac8b943cfcae3f5364ecc2c`. The posted review read back
  byte for byte. The only subsequent PR commit added the signed review.
- The populated fixture's opt-in report starts at `1829-02-13 03:00`, rolls
  into `1830-01-13 03:00` at tick 330, and ends at `1830-02-13 03:00`
  after 12 months. The test checks all monthly dates against the fixture,
  and compares the rest of the report with the default run.
- The default text and JSON matched the merge base byte for byte.
  The evidence check reproduced the committed artifacts, and the existing
  test still pins all ten M8 gap fields.
- The opt-in command refused the damaged calendar and the out-of-range
  horizon with empty stdout. The regression failed on the old candidate
  with `unknown option --calendar`. A review mutation ran a million-month
  simulation after removing the horizon guard. The coordinator stopped
  that scratch process. The passing candidate's refusal is recorded in
  the fixture-backed gate.
- `make fmt clippy test` passed with all five fixture variables set.
  The Rust suites passed 152 tests and the shell evidence regression
  printed `evidence skip regression passed`. To run the focused check,
  set `RT3_HOME` and `RT3_TRACK_SAVE` as documented in
  [the fixture guide](../docs/environment.md) and run
  `cargo test -p rt3ctl --test boot boot_reports_the_saved_calendar_on_request`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46461183038)
  and GitGuardian before the merge at `1d1eeb2e0451b465e54683447849693fba0a4154`.

— Codex, completion coordinator
