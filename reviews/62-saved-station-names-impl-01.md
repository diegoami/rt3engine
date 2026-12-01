# Review — PR #116, decode and inspect saved station names (#62), round 1

- **Revision reviewed:** `96e5344438e05b8388218232df5ff2248a05eb3e` —
  "Decode and inspect saved station names (#62)", the head of pull request
  #116 (`feat/62-saved-station-names`, base `main`).
- **Files checked** — the pull request's file list, from
  `gh pr view 116 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/src/save_cmd.rs`
  - `crates/rt3ctl/tests/save_consist.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 116 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  96e5344438e05b8388218232df5ff2248a05eb3e` and exactly the six files above
  (253 additions, 12 deletions). The detached worktree's `HEAD` is that same
  sha (`git rev-parse HEAD`), and `git diff --name-only
  bcccca5a7a72a5b04017900c197636c2addfeade..HEAD` printed the same six files.
  `git merge-base origin/main 96e5344438e05b8388218232df5ff2248a05eb3e` is
  `bcccca5a7a72a5b04017900c197636c2addfeade`, an ancestor of the head, and
  the range holds exactly one commit, `96e5344`. The revision held equals the
  named target and the file list equals the change's file list, so this is the
  right tree.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  directed this review to MiniMax-M3. The substitution is recorded here as the
  protocol requires (*Fallback*, `PRINCIPLES.md`); the assignment table in
  `AGENTS.md` is unchanged by this review, because amending a harness file is
  its own change and takes its own review. The invariant the table protects
  still holds: the implementer is `zai-coding-plan/glm-5.3` (GLM family) and
  this reviewer is of a different family. I took no part in the implementation
  and hold no context from it.
- **Prior stopped attempt.** A review session for this same candidate was
  launched with `opencode-go/gpt-6-luna#high` and stopped by the owner before
  any verdict, so it is no review and not a round (`PRINCIPLES.md`, *Rounds*).
  The review coordinator posted the stop notice on pull request #116 —
  "Review attempt stopped before a verdict. The launcher overrode the
  owner-directed `minimax/MiniMax-M3` reviewer with
  `opencode-go/gpt-6-luna#high`. This is a stop notice, with no review round
  counted. The same candidate is being sent to MiniMax-M3." This repository
  has a remote, so that notice is the record of the stop; this file is round 1
  of the implementation stage.

## What the change does

A bounded decoder for the saved station name and an opt-in view of it:

- `crates/rt3-kit/src/rail.rs` — `StationName<'a>` (slot plus borrowed name
  bytes) and `station_name()`; a shared `station_slot()` helper that
  `station_links()` now also uses; a new unit test
  `reads_station_name_bytes_within_the_record_boundary`; and the shipped-map
  test extended to read every station name.
- `crates/rt3ctl/src/main.rs` — a `--station-names` flag on `save inspect`,
  parsed alongside `--calendar`, `--consist` and `--json`, and named in the
  usage line.
- `crates/rt3ctl/src/save_cmd.rs` — the `station_names` field on
  `SaveInspect`; the decode and its refusal; the text block; the
  `station_names` array in the JSON render; and the two unit-test call sites
  updated for the new `render_json` parameter.
- `crates/rt3ctl/tests/save_consist.rs` — the existing empty-save test
  extended with the flag, and a new `station_names_combine_with_consist_output`
  test covering the exact name/slot pairs, composition with `--calendar` and
  `--consist`, and the refusal on a name with no terminator.
- `docs/evidence/gmc-save-v1.md` and `docs/evidence/rail-v1.md` — prose only.

## What I verified

**The name offset `0x46b`, against the executable.** I disassembled the
original binary at the three anchors the change cites, with
`objdump -d --no-show-raw-insn` over `$RT3_HOME/RT3.exe`, and all three
confirm record offset `0x46b` independently:

- `0x480238: mov %bl,0x46b(%esi)` — the constructor clears the first byte of
  the name field. This is the store the evidence section names.
- `0x481100: lea 0x46b(%ebx),%edx` — the naming routine's copy destination is
  `%ebx + 0x46b`, and the loop at `0x481106`–`0x48110e` copies bytes until a
  NUL (`test %cl,%cl; jne`), so the field is NUL-terminated.
- `0x481110: lea 0x46b(%ebx),%eax` — the walk starts at the same offset, and
  the trailing-space trim follows at `0x481130`–`0x481144`
  (`cmp %cl,0x46a(%ebx,%eax,1)` against `0x20`).

The evidence section's address ranges are exact: the copy is `0x481100`–
`0x48110e`, the walk `0x481110`–`0x481125`, the trim `0x481130`–`0x481144`.

**The bound `0x4a8`, against the executable and the save.** The coordinate
field is the pair of float32s at record offset `+0x4a8`/`+0x4ac`: the
executable stores them at `0x4804c8: fstps 0x4a8(%esi)` and
`0x4804d8: fstps 0x4ac(%esi)` and reads the first back at
`0x48050c: flds 0x4a8(%esi)`. Reading the populated fixture's records
directly, the bytes at `+0x4a8` are `0d122c42 a752b441` for the first
station, which decode as the float32 pair (43.0176, 22.5404) — plausible
tile coordinates, and the field the decoder stops before. The decoder's
window is therefore `[0x46b, 0x4a8)`, 61 bytes, ending exactly at the
coordinate pair and excluding it.

**The offset and the bound, against the fixture.** Reading the populated
save's raw bytes at the records' own offsets: the first record's name is
`b"Bath"` at `0x46b` with its terminator at `0x46f`, the second is
`b"Gloucester"` with its terminator at `0x475`, the third is
`b"Bath Service Tower"` with its terminator at `0x47d`, and each field is
NUL-padded to the bound. The decoder's terminator search therefore matches
the bytes the executable wrote.

**The bound's edge, exercised directly.** A name with no NUL inside the
window is refused — I set the field to `x` bytes and left a NUL exactly at
`+0x4a8`: `station_name` returns `None`, so the coordinate byte can never be
read as a terminator. A terminator at `+0x4a7`, the last byte of the window,
is accepted and yields 60 bytes. An empty name, a zero slot, the `u32::MAX`
absent sentinel and a wrong-length record each return `None`. The length
check runs before the slice, so the `[0x46b, 0x4a8)` slice cannot panic on a
short record; `record.data.len() != STATION_RECORD_BYTES` (1549) rejects
first.

**Slot identity is corroborated by two independent sources.** The station
slot is the record's word at `+0x00`, and the change did not take that on
trust: `check_station_links` derives the active slot list from the
collection's own active mask (`rail.rs:962-973`) and asserts it equals the
record-order slot list, and the track piece's reverse link is checked against
the same slot (`rail.rs:991-994`). The map test's new
`assert_eq!(decoded.station_slot, link.station_slot)` therefore compares the
name decoder's slot against a mask-derived value, not against itself. In the
populated save the library reports slots 1, 2 and 3 with names "Bath",
"Gloucester" and "Bath Service Tower", and the slot order equals the active
record order in every fixture — "Greenland Growing" holds 54 records over
slots 1..56, so the sequence is ascending but not contiguous, and the
mask-derived list still matches it exactly.

**The opt-in behavior and the unchanged default.** The flag is a plain
boolean in the parser (`main.rs:205`, `main.rs:217`), so it is off unless
asked for; without it the JSON has no `station_names` key at all and the text
has no name block. An unknown option is still refused — `--station-name`
exits 2 with "unknown option --station-name" — so the new flag does not
loosen the parser. I built the merge base `bcccca5` in a separate worktree
and compared its `rt3ctl save inspect` output against the candidate's on both
fixtures, for the flag sets `""`, `--json`, `--calendar`, `--calendar --json`,
`--consist` and `--consist --json`: all twelve outputs hash identically. The
default text and JSON therefore still match the merge base byte for byte.
With the flag, the JSON gains a `station_names` array placed with the other
opt-in keys, and the text gains the name block after the consist block.

**The refusal, rebuilt by hand.** I made my own scratch fixtures rather than
reusing the test's, and confirmed all three refusal cases: a name field with
no terminator, an empty name (NUL at the first byte) and a zeroed slot word
each exit 1 with **empty stdout** and "invalid station name or slot" on
stderr, in both text and JSON mode. Ordinary inspection of those same files
still exits 0, so the refusal is scoped to the opt-in view. The decode sits
at `save_cmd.rs:59-76`, ahead of the text print at `save_cmd.rs:77` and the
JSON render, so the refusal happens before any inventory is printed.

**The empty collection.** The control save holds no active stations: the text
mode prints "no station names" and exits 0, and the JSON emits
`"station_names": []`. Both are as `gmc-save-v1.md` states.

**Composition.** `--station-names --consist --calendar --json` carries all
three views in one run, and the same in text mode. The name view reads only
the save.

**The encoding.** The decoder returns the raw bytes; the CLI renders them
with `String::from_utf8_lossy`. I put invalid UTF-8 (`A`, `0xe9`, `0xff`) in
a fixture's name field: both text and JSON show U+FFFD replacement
characters, and the JSON still parses. That is what the evidence section
claims.

**The evidence prose matches the program.** Every claim in the new
"Optional station name inspection" section — the `station_slot`/`name` pairs,
the active record order, the calendar and consist composition, the
replacement characters, the empty array, the exit-1 refusal for invalid
slots, empty names and missing terminators before any inventory output, and
the unchanged v1 default schema — is what the binary does. The section's
link `rail-v1.md#saved-station-names` resolves to the "Saved station names"
heading in that file.

**The rail-v1.md prose matches the executable and the corpus.** I checked
each claim. The executable addresses and the `0x46b` offset, as above. The
coordinate field at `0x4a8`, as above. The count and length claims, by
reading every station name in every populated shipped map through the
library myself: **222** names across **9** populated maps, all printable
ASCII, longest **48** bytes, and no name with a leading or trailing space.
The three populated-save names and slots are as stated. The section's
statement that "the native name array's exact width and the encoding outside
the ASCII fixtures remain open" is right, and I confirmed why: the copy at
`0x481100` is an unbounded NUL-terminated copy into `0x46b(%ebx)`, and the
native read at `0x440032` copies into a stack buffer at `0x168(%esp)` without
a field-width compare, so the width is genuinely not established by the
executable.

**The tests.** `cargo test -p rt3-kit
reads_station_name_bytes_within_the_record_boundary` passes. `cargo test -p
rt3ctl --test save_consist` passes all three tests — `consist_inspection_
handles_a_save_without_trains`, `consist_inspection_is_opt_in` and
`station_names_combine_with_consist_output` (3 passed, 0 failed). The
shipped-map test `rail::tests::reads_station_framing_in_shipped_maps`, with
the new name assertions, passes. All three fixture variables — `RT3_HOME`,
`RT3_TRACK_SAVE` and `RT3_CONTROL_SAVE` — are set in this environment, so no
test skipped for want of a fixture.

**The negative control holds.** I copied the new test onto the merge-base
tree and ran it there: two of the three tests fail against the old CLI,
which reports "unknown option --station-names". The assertion therefore
distinguishes the candidate from the base.

**The refactor is behaviour-preserving.** `station_links()` now takes its
slot through the shared `station_slot()` helper. The old code checked
`bytes.len() != STATION_RECORD_BYTES` and then read the slot at offset 0;
the new code does the same check and the same decode, only in a different
order, with the same `None` outcome. I ran both trees' libraries over the
populated fixture: the `StationLinks` values are identical
(station 1/building 511/track 3, station 2/building 512/track 8, station
3/building 513/track 23) and a short record yields `None` on both.

**The gates.** `cargo fmt --all -- --check` is clean; `cargo clippy
--workspace --all-targets -- -D warnings` is clean; the full workspace suite
passes on this revision with `RUST_TEST_THREADS=1` (163 tests, 0 failed);
`tools/evidence.sh check` exits 0; and `tools/evidence-skip-test.sh` prints
"evidence skip regression passed". The change touches no generated artifact
under `docs/evidence/` — the two files it edits are prose findings, which
`docs/evidence/README.md` places beside the artifacts, not among them — so
the evidence gate has no drift to detect. Two optional evidence fixtures,
`RT3_SAVE` and `RT3_CONTROL_SAVE_2`, are unset in this environment, so those
two optional artifact checks self-skip; the artifacts they cover are
unchanged by this diff.

## Findings

None. The name offset and the bound are established by the executable and
confirmed in the fixture, the slot identity is corroborated by the
collection's active mask rather than assumed, the view is opt-in with the
default inventory byte-identical to the merge base, and every refusal the
change documents happens before any inventory is printed and is scoped to
the opt-in view.

Two observations, neither blocking and neither a defect:

1. **The native trailing-space trim is not reproduced by the decoder.**
   `rail-v1.md:379-380` records that the native routine trims trailing
   spaces at `0x481130`–`0x481144`; `station_name` returns the bytes up to
   the first NUL and does not trim. The two paragraphs of the new section
   describe the native routine and the decoder separately, so the prose is
   accurate, and no fixture name carries a leading or trailing space, so
   the difference is unobservable on every corpus value. The decoder's
   contract is explicit that it returns the raw bytes, and the pull request
   body says the same.
2. **`0x480238` is an instruction address, not a record offset.**
   `rail-v1.md:377` reads "The constructor clears the first byte at
   `0x480238`"; the store at that address writes to record offset `0x46b`.
   The sentence before it establishes "The station name starts at record
   offset `0x46b`", and the same file already uses this shorthand for
   executable addresses elsewhere (`rail-v1.md:236`, "The constructor writes
   the station and building slots at `0x480227` and `0x480221`"), so the
   convention is the file's own.

## Scope discipline

The change is confined to the pull request's file list. It adds no runtime
dependency, reads the save only, touches no original game bytes, and adds
no file outside the repository. The default inventory is unchanged byte for
byte against the merge base.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #116 received MiniMax-M3's round-1 AGREE on
  `96e5344438e05b8388218232df5ff2248a05eb3e`. The posted comment
  matched the final signed review byte for byte. The only later
  PR commit added the review record. The initial mistaken model
  invocation stopped before any verdict and counted as no round.
- The corpus check validates all 222 map station names within the
  bound. The private fixture and CLI test pin the exact three
  name and slot pairs. The CLI test also verifies combined flags,
  an empty control save and refusal before inventory on an
  unterminated name.
- The CLI regression failed on the old command, and reading one
  byte past the station-name bound failed the synthetic test.
  The default text and JSON matched the merge base byte for byte.
- `make fmt clippy test` passed with all five fixture variables and
  `RUST_TEST_THREADS=1`. All 164 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46565321420)
  and GitGuardian before the merge at `c5f21419963b6b156a7375d6d21c355841f7f2cb`.

— Codex, completion coordinator
