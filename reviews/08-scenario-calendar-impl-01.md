# Review — Scenario and save calendar fields (issue #8, PR #101)

- **Revision reviewed:** `7da673d0936b74dbe8693eb5a4b4cc1a8d2de992` — the head
  of pull request #101, branch `re/8-scenario-calendar`.
- **Target proof.** `gh pr view 101 --repo diegoami/rt3engine --json
  headRefOid,files` reported head
  `7da673d0936b74dbe8693eb5a4b4cc1a8d2de992` and the two files below. The
  local detached `HEAD` is that same commit (`git rev-parse HEAD` →
  `7da673d0936b74dbe8693eb5a4b4cc1a8d2de992`), and the local branch
  `re/8-scenario-calendar` and `origin/re/8-scenario-calendar` point at it.
  `git merge-base origin/main HEAD` gave
  `7cc5c897da82b2b3084017451f72b5f0417db76f`, and
  `git diff --name-only 7cc5c89..7da673d` printed exactly the same two
  files, with the same per-file line counts as the pull request's file list
  (`crates/rt3-kit/src/map.rs` +82 −7, `docs/evidence/gmp-format-v1.md` +43 −0).
  The revision held equals the named target and the file list equals the
  change's file list, so this is the right tree and not a wrong target.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base:
  - `crates/rt3-kit/src/map.rs`
  - `docs/evidence/gmp-format-v1.md`
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` through the direct MiniMax provider for this
  review, in place of the configured Luna reviewer. The substitution is
  recorded here as the protocol requires (*Fallback*, `PRINCIPLES.md`); the
  assignment table in `AGENTS.md` is unchanged by this review, because
  amending a harness file is its own change and takes its own review. The
  invariant the table protects still holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family. This is the same substitution recorded for the predecessor reviews
  of issue #8 (`reviews/08-behavior-rule-fields-impl-01.md`,
  `reviews/08-scenario-behavior-table-impl-01.md`).

## Verification

Everything below was reproduced against the real files, the real executable
and the read-only installation behind `RT3_HOME`. The reviewed tree was never
edited (a scratch copy carried the mutation experiment; `git status
--porcelain` in the reviewed tree shows only the pre-existing untracked
`.opencode/`, and `git diff 7da673d` is empty). The installation was read
only; the four save fixtures were copied read-only out of the gitignored
working area named by `RT3_REVIEW_SOURCE`, and no original byte was written
anywhere. No oracle or emulator boot was involved, so no capture lock was
taken.

### The two focused tests, on the reviewed revision

With the installation behind `RT3_HOME` (the GOG installation described in
`docs/environment.md`):

```text
$ cargo test -p rt3-kit parses_every_shipped_map
test map::tests::parses_every_shipped_map ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 74 filtered out; finished in 3.88s
```

With the four private fixtures named in `reviews/v0.9.0-milestone-01.md`
(`RT3_SAVE` = `Central west Pacific 1.gmc`, `RT3_CONTROL_SAVE` =
`rt3engine-bi-18290101-202.gms`, `RT3_CONTROL_SAVE_2` = `rt3c-bi-1829-02.gms`,
`RT3_TRACK_SAVE` = `b1.gms`), taken from the original checkout under
`RT3_REVIEW_SOURCE`:

```text
$ cargo test -p rt3-kit checks_calendar_in_private_saves
test map::tests::checks_calendar_in_private_saves ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 74 filtered out; finished in 0.00s
```

The four fixture SHA-256s are the ones the repository records —
`3c11cbbd…` (`RT3_SAVE`), `f892bc28…` (`RT3_CONTROL_SAVE`),
`225a98ff…` (`RT3_CONTROL_SAVE_2`), `2a8f6e72…` (`RT3_TRACK_SAVE`) — matching
`docs/evidence/gmc-save-v1.md:13` and `:66`, `:95` and `:132`.

`cargo fmt --all -- --check` is exit 0; `cargo clippy --workspace --all-targets
-- -D warnings` is exit 0. `cargo test --workspace` with all five fixture
variables set is **149 passed, 0 failed, 0 ignored**, and no test printed a
skipping line — the fixture-backed checks really ran. `make evidence-check` and
`make evidence-skip-test` are both exit 0. The named workspace check passed on
the exact reviewed revision: run `46438634309`, `headSha`
`7da673d0936b74dbe8693eb5a4b4cc1a8d2de992`, `conclusion: success`.

### The calendar proof, re-derived independently

I re-derived every number with my own reader — my own framing of the tagged
frame and my own copy of the conversion — not the candidate's helpers.

| Claim in `docs/evidence/gmp-format-v1.md:178-219` and `crates/rt3-kit/src/map.rs:226-288` | Independent result |
|---|---|
| 43 shipped maps (40 current + 3 legacy) | 43 |
| the stored counter equals the conversion in all 43 maps | 43 of 43, no mismatch |
| 17 maps with distinct start and current dates | 17 (the other 26 have identical dates; 17 + 26 = 43) |
| the converter reproduces the counter in all four private saves | 4 of 4 |
| one private save with distinct start and current dates | 1 — `RT3_TRACK_SAVE` only |
| the two control saves carry 1829-01-01 00:00 in both records | both: start = current = 1829-01-01 00:00, stored 884943360 = the conversion |
| the populated save carries 1829-01-01 00:00 start and 1829-02-13 03:00 current | exactly that, stored 885001140 = the conversion |
| the derived bytes are `1 + day / 7` and `1 + hour / 6` | 86 map date records + 8 save date records, 0 mismatches |

The 17 distinct-date maps are not a bare count: their dates are the
semantically expected ones — scenario start years 1830/1867/1870/1871/1941
against current dates from 1833 to 2050 (`Alternate USA` 1830→1870,
`Japan Trembles` 1830→1964, `Greenland Growing` 1870→2050, `Tutorial_1`
1871-01-01→1871-05-17, `War Effort` 1941→1939, and so on).

The derived-byte relation is confirmed at its boundaries by the corpus, not
merely on one value: the distinct `(day, day group)` pairs observed are
(1,1) (2,1) (3,1) (10,2) (17,3) (23,4) and the distinct `(hour, hour group)`
pairs are (0,1) (1,1) (2,1) (4,1) (6,2) (15,3) (20,4) — every one of them
exactly `1 + day/7` and `1 + hour/6`, with day 3→1 and day 10→2 straddling
the division-by-7 boundary and hour 4→1 and hour 6→2 straddling the
division-by-6 boundary.

### The offsets and the converter, checked against the real bytes

The document's offset table is exact. The `0x32c8` tag sits at file offset
974; the payload is the map record from 978; the `0x32c9` closing tag is at
974 + 4 + 20268 = 21246. So object `+0x05` = file 979 = payload `+1`,
object `+0x0d` = file 987 = payload `+9`, object `+0x15` = file 995 = payload
`+17` — the document's "subtract four for offsets relative to the `0x32c8`
payload" instruction is correct. Reading `British Isles.gmp` at those
offsets: start date `26 07 01 01 01 00 00 01` = year 1830, month 1, day
group 1, day 1, hour 0, minute 0, hour group 1; current date
`4e 07 01 01 01 00 00 01` = year 1870; counter at `+0x15` = 904780800 =
the conversion of 1870-01-01 00:00. The `+1` byte is the year's high byte,
which is why the document describes the year as a little-endian u16 at `+0`
and not as two separate fields.

### The executable, checked instruction by instruction

Every address the new section cites was checked against `RT3.exe` (2,330,624
bytes, SHA-256 `accb099b0…`, the executable `docs/environment.md:27-31`
records) with `objdump`.

**1 — The forward converter, `0x0051d3c0`.** The document's formula

```text
((12 * year + month) * 28 + day - 29) * 1440 + hour * 60 + minute
```

is the routine, instruction for instruction:

```text
0051d3c0:  0f b7 01           movzwl (%ecx),%eax       ; the year (u16 at +0)
0051d3c3:  0f b6 51 02        movzbl 0x2(%ecx),%edx    ; the month (+2)
0051d3c7:  8d 04 40           lea    (%eax,%eax,2),%eax ; 3 × year
0051d3ca:  8d 04 82           lea    (%edx,%eax,4),%eax ; + 4 × month  =>  12 × year + month
0051d3cd:  0f b6 51 04        movzbl 0x4(%ecx),%edx    ; the day (+4)
0051d3d1:  6b c0 1c           imul   $0x1c,%eax,%eax    ; × 28
0051d3d4:  8d 44 10 e3        lea    -0x1d(%eax,%edx,1),%eax ; − 29 + day
0051d3d8:  0f b6 51 05        movzbl 0x5(%ecx),%edx    ; the hour (+5)
0051d3dc:  0f b6 49 06        movzbl 0x6(%ecx),%ecx    ; the minute (+6)
0051d3e0:  8d 04 40           lea    (%eax,%eax,2),%eax ; 3 ×
0051d3e3:  8d 04 c2           lea    (%edx,%eax,8),%eax ; 8 × 3 = 24 ×  (hour)
0051d3e6:  6b c0 3c           imul   $0x3c,%eax,%eax    ; × 60
0051d3e9:  03 c1              add    %ecx,%eax          ; + minute
```

The document's `12 * year` is the `3 ×` then `4 ×` pair, its `28` is
`$0x1c`, its `− 29` is `-0x1d`, its `1440` is `24 × 60` built as `8 × 3`
then `× 60`, and the field offsets it names (`+2`, `+4`, `+5`, `+6`) are the
bytes the routine actually reads.

**2 — The caller at `0x0046b92e`, which the document names.** Exact:

```text
0046b92e:  8d 48 0d           lea    0xd(%eax),%ecx     ; scenario +0x0d (the current date)
0046b931:  e8 8a 1a 0b 00     call   0x51d3c0           ; the calendar conversion
```

**3 — The start-date subtraction at `0x0040741e`, newly cited here.** Exact,
and the document's sentence describes it precisely:

```text
0040741b:  8b 78 15           mov    0x15(%eax),%edi    ; the stored counter at scenario +0x15
0040741e:  8d 48 05           lea    0x5(%eax),%ecx     ; the start date at scenario +0x05
00407421:  e8 9a 5f 11 00     call   0x51d3c0           ; convert it
00407426:  2b f8              sub    %eax,%edi          ; subtract it from the stored counter
```

So the stored counter is the *current* instant and the start date is
subtracted from it to obtain elapsed time — which is what makes the
converter's output comparable to the stored counter, and it is why the
test's relation (`stored == conversion(current date)`) is the right one to
assert. `0x0051d3c0` has 64 callers in `.text`, which is consistent with the
document treating it as the game's central date primitive.

**4 — The inverse routine at `0x0051d460` and the derived bytes.** The
document's sentence — "The inverse routine at `0x0051d460` also writes the
derived bytes `1 + day / 7` at `+3` and `1 + hour / 6` at `+7`, using integer
division" — is exactly right, and I checked both the offsets and the
divisions rather than accepting them. `0x0051d550` computes the same forward
formula and calls `0x0051d460`, so `0x0051d460` is indeed the inverse
(minutes → date). In `0x0051d460` the entry `sub $0x8,%esp` followed by
`push %ebx` / `push %esi` puts the writes at these offsets of the date
record:

```text
0051d476:  66 89 54 24 00        mov    %dx,0x0(%esp)    ; the year (u16) at +0
0051d49b:  88 54 24 02           mov    %dl,0x2(%esp)    ; the month at +2
0051d4c6:  88 54 24 04           mov    %dl,0x4(%esp)    ; the day at +4
0051d519:  88 54 24 0b           mov    %dl,0xb(%esp)    ; the day group at +3
0051d531:  88 5c 24 0d           mov    %bl,0xd(%esp)    ; the hour at +5
0051d535:  88 54 24 0f           mov    %dl,0xf(%esp)    ; the hour group at +7
```

The two derived values are integer divisions, and the magic constants are
the ones for the claimed divisors: the day group is
`imul $0x92492493` + `add %ecx,%edx` + `sar $0x2` + `inc` (verified to equal
`n/7` for every n in 1..=28), and the hour group is `imul $0x2aaaaaab` with
the sign fix and no `add` (verified to equal `n/6` for every n in 0..=23).

**5 — The arithmetic.** The document's own formula reproduces the stored
counters exactly: 1829-01-01 00:00 → 884943360, 1829-02-13 03:00 →
885001140, 1840-01-01 00:00 → 890265600, and the 43 map counters likewise.

### The mutation, reproduced

The pull request's check output claims the wrong-current-offset mutation
fails in both fixture groups. I reproduced it in a scratch copy of the tree
(the reviewed tree was not touched): changing the current date to read the
start date's offset at `crates/rt3-kit/src/map.rs:247` fails both groups.

```text
map group:  Alternate USA.gmp: stored minutes disagree with the current date
            left: 904780800  right: 885427200
            test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 74 filtered out; finished in 0.16s

save group: RT3_TRACK_SAVE: stored minutes disagree with the current date
            left: 885001140  right: 884943360
            test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 74 filtered out; finished in 0.00s
```

Both fixture groups fail, so the assertion is not vacuous in either.

### What a passing check would have caught

Had the code been wrong, these checks catch it and not the other way round:
reading the start date where the current date belongs (the mutation above);
reading either date at the wrong offset (the derived bytes and the counter
relation both move); a wrong divisor in the derived-byte relation (the corpus
straddles both boundaries, day 3/10 and hour 4/6); a 29-day month or a wrong
year scale in the conversion (the counter relation fails for every file);
and a converter that agrees with itself but not with the stored counter (the
counter is read from the file, not recomputed).

## Findings

1. **non-blocking** — the corpus exercises the derived-byte relation at only
   six distinct days (1, 2, 3, 10, 17, 23) and seven distinct hours (0, 1,
   2, 4, 6, 15, 20). Days 4–9, 11–16, 18–22 and 24–28, and hours 3, 5,
   7–14, 16–19 and 21–23 never appear in the shipped maps or the four
   fixtures, so `1 + day / 7` and `1 + hour / 6` are confirmed at the
   division boundaries but not over the whole domain. The relation is
   corroborated by the executable at `0x0051d460` (the magic constants are
   exactly the ones for `/7` and `/6` over the full range), so this is a
   limit of the corpus and not a defect in the claim; it is recorded because
   the document's phrasing reads as a statement about the routine, which the
   executable does support. Worth an issue when a wider date corpus exists.
2. **non-blocking** — `RT3_SAVE` is checked for the conversion relation only:
   its entry in `crates/rt3-kit/src/map.rs:265` is `("RT3_SAVE", None)`, so
   no start or current date is asserted for it, unlike the two control saves
   and the populated save. This is the right call (the fixture's 1840-01-01
   date is not otherwise a recorded measurement in the repository) and the
   relation is asserted for it regardless, but a reader of the test alone
   could take the four fixtures for four pinned dates where only three are
   pinned. The document states the two control saves and the populated save's
   dates and does not claim a date for `RT3_SAVE`, so the document and the
   test agree.

Neither finding blocks. No blocking finding remains.

## Not checked, and why

- **The gameplay meaning of the calendar** — what a month of 28 days means to
  the simulation, how the start date is used to seed a scenario, and how the
  counter becomes an in-game clock. This change is a read-side field proof;
  the pull request's own scope note says simulation clock restoration is a
  separate contract, and this review claims nothing about it.
- **The other date-like fields** — the campaign date, the company founding
  year and the save-side date fields, none of which are in this change's
  file list.
- **Any oracle or emulator boot** — out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The full fixture-backed gate suite and the scratch reds** — tracked
  separately by the coordinator, as the task states. I re-ran the workspace
  suite, the evidence check and the install-free regression with all five
  fixture variables set, and the named GitHub workflow passed on the reviewed
  revision, but the aggregate red-tracking is the coordinator's.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The tagged-frame checks validated both dates and the current
  minute counter across all 43 shipped maps and four private saves.
  The two controls and the populated save matched their exact dates.
- Reading the start date as current failed the counter assertion in
  both fixture groups. The populated-save check also passed when it
  was the only configured fixture.
- The review's sample summary omitted day 13 and hour 3. The actual
  days are 1, 2, 3, 10, 13, 17 and 23. The actual hours are 0, 1, 2,
  3, 4, 6, 15 and 20. The inverse routine provides the arithmetic
  proof for the valid day and hour ranges.
- All 149 Rust tests, the evidence check, and the install-free
  regression passed with all five fixture variables set.
- PR #101 merged as `fd94b6d4cf0f3f2e2c80b0ef475c61eb66641cfa` after
  first-round MiniMax-M3 AGREE on `7da673d`. The named workspace
  workflow on the exact review-record commit passed before merge
  (run `46444493175`). Issue #8 remains open.

— Codex, completion coordinator
