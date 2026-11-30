# 08 — opt-in save calendar: implementation review, round 01

**Revision covered:** `4f138c1c0aafce061a96cbceb3348bb20583f2eb` ("Expose the
saved calendar on explicit inspection"), the head of pull request #102.

**Target proof.** `gh pr view 102 --repo diegoami/rt3engine --json headRefOid,files`
reports head `4f138c1c0aafce061a96cbceb3348bb20583f2eb` and the file list

```text
crates/rt3-kit/src/calendar.rs
crates/rt3-kit/src/lib.rs
crates/rt3-kit/src/map.rs
crates/rt3ctl/src/main.rs
crates/rt3ctl/src/save_cmd.rs
crates/rt3ctl/tests/save_calendar.rs
docs/evidence/gmc-save-v1.md
```

The fixture checkout named by `RT3_REVIEW_SOURCE` is at that same commit
(`git rev-parse HEAD` → `4f138c1c0aafce061a96cbceb3348bb20583f2eb`, working
tree clean), and `git diff --name-only $(git merge-base origin/main HEAD)..HEAD`
gives exactly those seven files, in the same set. The revision held equals the
named target and the file list equals the change's file list, so this is a
review of the named change. Every finding below names a file in that list.

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), directed by the owner — a
different model family from the implementer (`zai-coding-plan/glm-5.3`), as
the assignment rule requires.

**Mode:** OpenCode (`AGENTS.md`), implementation stage; the project slot
records `design: none`, so this review alone decides the change.

## What the change does

The tagged scenario record carries two packed dates and a stored minute
counter. The change moves that decoding out of `crates/rt3-kit/src/map.rs`'s
test module into a new production module `crates/rt3-kit/src/calendar.rs`,
and exposes it through `rt3ctl save inspect --calendar`, in text and in JSON.

`calendar::read` (`crates/rt3-kit/src/calendar.rs:59-76`) accepts the
tagged map or save image, reads the two eight-byte dates and the u32 counter
out of the payload, and returns a `Calendar` only when the frame tags, both
packed dates, their derived bytes and the counter all agree. The CLI reads
the calendar only when `--calendar` is given
(`crates/rt3ctl/src/save_cmd.rs:32-43`), prints one extra line in text mode
(`crates/rt3ctl/src/save_cmd.rs:64-68`), and adds one `calendar` object to the
JSON (`crates/rt3ctl/src/save_cmd.rs:132-139`).

## Findings

1. **non-blocking — the CLI test covers one of the decoder's rejection
   branches; the rest are covered only by the kit unit test.**
   `crates/rt3ctl/tests/save_calendar.rs:66` corrupts exactly one byte
   (`bytes[974 + 0x15] ^= 1`, the current date's minute) and asserts the CLI
   exits 1 with empty stdout. I confirmed by mutation that this assertion
   is caught by removing the counter-agreement check
   (`crates/rt3-kit/src/calendar.rs:71`) and is *not* caught by removing the
   `day_group` check (`crates/rt3-kit/src/calendar.rs:43`), the `hour_group`
   check (`crates/rt3-kit/src/calendar.rs:44`), the version check
   (`crates/rt3-kit/src/calendar.rs:60`) or the frame-tag check
   (`crates/rt3-kit/src/map.rs:36-39`); in each of those four cases the CLI
   test still passed. Those four branches are caught by
   `crates/rt3-kit/src/calendar.rs:83-120`, which I verified the same way:
   each mutation turns `calendar::tests` red. Taken together the two gates
   therefore cover every branch, so nothing is unverified; the distribution
   is what I note, since a reader of the CLI test alone would take the
   decoder's strictness for granted. I do not hold the merge for it.

## What I verified, and how

**The decoder matches the documented layout.** `docs/evidence/gmp-format-v1.md:178-198`
records the two dates at object offsets `+0x05` and `+0x0d` and the u32
counter at `+0x15`, i.e. payload `+1`, `+9` and `+17` relative to the
`0x32c8` tag at byte 974 — which is what `crates/rt3-kit/src/calendar.rs:64-66`
reads. The same section records the derived bytes `1 + day / 7` at `+3` and
`1 + hour / 6` at `+7`, and the conversion
`((12 * year + month) * 28 + day - 29) * 1440 + hour * 60 + minute`, which
`crates/rt3-kit/src/calendar.rs:67-70` reproduces. On the populated fixture
the conversion yields 885001140, and the stored counter is 885001140; the
CLI prints `stored minutes 885001140`.

**The counter comparison is exact, and the arithmetic cannot overflow.**
`crates/rt3-kit/src/calendar.rs:67-71` computes in `u64` and compares against
the `u32` counter widened, so no year can wrap: the largest value the date
fields can produce is 31708938239, which fits `u64` and exceeds `u32`, so
such a date is rejected rather than silently truncated.

**The calendar is genuinely opt-in, and the default output is unchanged.**
I built the merge-base revision `946b2fe` in a scratch worktree and ran both
binaries against the same fixture:

- text mode, no `--calendar`: the two outputs are identical (`diff` clean);
- JSON mode, no `--calendar`: the two outputs are byte-identical
  (sha256 `3008d7b4cd12455ebb68935073b7a2c89cc3c898e08d45e14b94fb8c6d2b146d`
  for both).

The default JSON carries no `calendar` key, and the checked-in artifact
`docs/evidence/save-inventory-v1.json` has the same seventeen keys as the
current default output, in the same order. The evidence gate produces that
artifact with `rt3ctl save inspect --path "$RT3_SAVE" --json`
(`tools/evidence.sh:213`), without `--calendar`, so the committed artifacts
stay valid and the change did not hand-edit any generated file.

**With `--calendar`, the JSON differs from the default by exactly one field.**
Parsing both outputs and removing `calendar` from the extended one leaves
the seventeen inventory fields equal to the default's. The added object is
`{"current":"1829-02-13 03:00","minutes":885001140,"start":"1829-01-01 00:00"}`,
and the whole document still parses as JSON — the trailing comma the new
`writeln!` emits (`crates/rt3ctl/src/save_cmd.rs:138`) sits before
`"terrain"`, not at the end.

**An invalid calendar exits without output, in both modes.** Corrupting the
current date's minute byte in the fixture and running
`save inspect --calendar --json` gives exit code 1, an empty stdout (0 bytes)
and `rt3ctl: <path>: invalid scenario calendar` on stderr. The same file
with plain `--json` still succeeds with exit 0 and a full inventory, so the
default path is unaffected by a broken calendar. The text mode behaves the
same way (exit 1, empty stdout). The ordering in
`crates/rt3ctl/src/save_cmd.rs:26-43` puts the calendar check after the save
parse and before any `println!`, which is what makes "an error before any
inventory output" true rather than merely intended.

**The validation is strict, not vacuous.** I corrupted the fixture one byte
at a time across the frame tags, both dates' fields and the counter, and
ran the CLI on each: the opening tag, the closing tag, the start date's
month and day group, the current date's day, hour, minute, day group and
hour group, and the counter's low byte are all rejected with exit 1 and
`invalid scenario calendar`. The only mutation the CLI accepted was one
that changed nothing (the counter's high byte was already zero, so writing
zero to it was a no-op), which is not a validation gap. The rejections hold
because `scenario_payload` (`crates/rt3-kit/src/map.rs:35-42`) uses `.get()`
over exact ranges, so the payload is always 20,268 bytes and the slice
indexes at `crates/rt3-kit/src/calendar.rs:64-66` are always in range.

**No panic on any truncation.** I exercised `calendar::read` over every
truncation length from 0 to 30,000 of the fixture and over the first 40
bytes flipped one at a time, under `catch_unwind`: no panic in either sweep.

**The refactor in `map.rs` preserved the previous failure model.** The old
test helper asserted on a bad frame and on a bad date; the new
`scenario_payload` returns `Option` and the test helper at
`crates/rt3-kit/src/map.rs:195` and `:235` panics with the map or fixture
name on `None`. The same conditions still fail the same way, so the
evidence gate's map checks are not weakened. `cargo test -p rt3-kit` is green
(76 tests), and `checks_calendar_in_private_saves` passes with
`RT3_TRACK_SAVE` set — that branch reads the tagged frame and compares the
decoded dates against the recorded expectations.

**The regression is real.** I copied the new CLI test onto the merge-base
revision and ran it: it fails with `assertion failed: extended.status.success()`,
exactly the failure the pull request body quotes, because the old CLI does
not know `--calendar`. The assertion is made to fail before it is made to
pass, on the revision the change fixes.

**Gates on the revision.** `cargo fmt --all -- --check` → exit 0.
`cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
`cargo test --workspace` → exit 0, every suite green. The two gates the brief
names:

```text
cargo test -p rt3-kit calendar::tests
test calendar::tests::reads_calendar_and_rejects_invalid_frames ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out

RT3_TRACK_SAVE=review-tmp/saves/b1.gms cargo test -p rt3ctl --test save_calendar
test calendar_inspection_is_opt_in ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.29s
```

GitHub CI run `46447177707` on the `check` workflow is `success` on
head SHA `4f138c1c0aafce061a96cbceb3348bb20583f2eb`.

**The documentation claims match the code.**
`docs/evidence/gmc-save-v1.md:147-160` claims the option checks the frame
tags, both date records and their derived bytes, and the current date's
agreement with the minute counter; that a malformed calendar produces an
error before any inventory output; and that the default invocation keeps the
v1 inventory schema. Each of the three is what I observed above. The
cross-reference `[Tagged calendar layout](gmp-format-v1.md#scenario-calendar)`
resolves to the `## Scenario calendar` heading in that file. The renumbered
heading "Open in the original inventory record" keeps the original
document's open list intact and points at the dated follow-up, so nothing
was silently dropped.

**Scope and conventions.** The change is confined to the seven files of the
pull request's list, and every one of them is necessary to the stated aim:
the decoder, its module export, the map.rs relocation it came from, the
command-line flag, the output, the test and the findings document. Nothing
unrelated was folded in, and no separate concern was folded in — `save diff`
and the `sim` commands are untouched, and the pull request's scope note
("Calendar reporting is opt-in save inspection. The simulation clock uses
its declared boot inputs.") names the boundary. The `calendar_date` gap
entry in `crates/rt3ctl/src/boot_cmd.rs:386` is not in this diff and stays
accurate for the path it describes: `sim boot` still starts at month 0 and
does not read the calendar, which the scope note states.

English throughout; comments in the imperative; the original installation and
the fixture bytes were read only, never modified, and no original game bytes
appear in the change or in this record. No absolute machine path from this
machine is quoted in the repository content; the fixture is referred to by
the relative path the project's own environment variable convention uses.
The change touches no display pipeline, so no emulator was booted and no
capture lock was needed.

The project slot records `design: none`, so the implementation review alone
decides the change. Finding 1 is non-blocking, so no blocking finding
remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- Opt-in text and JSON inspection show both measured dates and the
  stored minute counter. Removing the calendar object from the
  extended JSON gives the default inventory. The reviewer also
  confirmed byte-for-byte default text and JSON compatibility.
- The invalid-calendar CLI test changes a byte at object `+0x15`,
  which is part of the stored minute counter. The packed current
  date starts at object `+0x0d`. The opt-in invocation exits 1 with
  empty stdout, and the ordinary inspection succeeds.
- The CLI test failed on the prior revision. The decoder unit test
  covers the tagged frame, date ranges, derived bytes and counter.
- All 151 Rust tests, the evidence check and the install-free
  regression passed with all five fixture variables set. The default
  inspection and boot artifacts reproduced byte for byte.
- PR #102 merged as `d64e76f575f21da1414bbd93fb2be0a6c57ab8c3` after
  MiniMax-M3's first-round AGREE on `4f138c1`. The named workspace
  workflow on the review-record commit passed before merge
  (run `46449988960`). Issue #8 remains open.

— Codex, completion coordinator
