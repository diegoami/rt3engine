# Review — PR #104, station trailer framing and 70-slot admission (#62), round 1

- **Revision reviewed:** `082cc710aaa74e289aa37d92b8db23e91b0216e1` — the head of
  pull request #104 (`fix/62-station-framing`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 104 --repo diegoami/rt3engine --json headRefOid,files`, matched the
  local diff from the merge base exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 104 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  082cc710aaa74e289aa37d92b8db23e91b0216e1` and exactly the three files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `082cc710aaa74e289aa37d92b8db23e91b0216e1`), and
  `git diff --name-only $(git merge-base origin/main HEAD)..HEAD` printed the
  same three files (stat: 169 insertions, 3 deletions). The revision held
  equals the named target and the file list equals the change's file list, so
  this is the right tree. Every finding below names a file from that list.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md` and `CLAUDE.md` name
  `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` directly, replacing the configured Luna reviewer
  before its verdict. The substitution is recorded here as the protocol
  requires (*Fallback*, `PRINCIPLES.md`); the assignment table in `AGENTS.md` is
  unchanged by this review, because amending a harness file is its own change
  and takes its own review. The invariant the table protects still holds: the
  implementer is `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of
  a different family.

## What the change does

The station section is a fixed-record collection whose reader previously
admitted at most 16 slots. Six shipped maps exceed that cap and were rejected.
The change raises the station reader's limit to 70 and adds a fixture-backed
check that reconstructs the station trailer framing from the executable's
reader and writer:

- `crates/rt3-kit/src/rail.rs` — `stations()`'s `max_capacity` moves from 16 to
  70; a new `check_station_trailer_framing` helper plus two tests
  (`reads_station_framing_in_shipped_maps`, `enforces_station_slot_limit`)
  verify the framing across the installed corpus and the 70/71 boundary.
- `docs/evidence/rail-v1.md` — a new "Station trailer framing" section records
  the entry layout, the four byte-size rules with their executable addresses,
  and the measured per-map table.
- `docs/evidence/gmc-save-v1.md` — the open-questions paragraph now points at
  the follow-up and narrows what remains open.

Only the admission threshold changes behaviour. `STATION_RECORD_BYTES`, the
record size, the header fields, the reader's parse logic and the trailer
exposure are untouched.

## Verification

### The framing formula is derived from the executable, and the executable's
### addresses are real

I disassembled `RT3.exe` behind `RT3_HOME` and confirmed each address the
evidence record cites, and each byte-size rule it derives from.

The collection reader at `0x481210` seeks `0x4a3a` (`0x48124c`), then loops
over the **active** record count — `0x517cf0` returns the object's `+0x18`
field, the active count, not the capacity — and calls the entry reader
`0x47d8e0` at `0x4812d6` for each. The entry reader:

- seeks `0x4e21` at `0x47d8f5`;
- reads the 32-bit count at `0x47d909` into record `+0x462`
  (`lea 0x462(%edi),%ebx` at `0x47d8fd`);
- reads the count-sized group in **6-byte** units, one iteration per count
  (`push $0x6` at `0x47d94e`, stride `add $0x6,%ecx` at `0x47d960`);
- takes `n = record[+0x30]` (`mov 0x30(%edi),%eax` at `0x47d96b`), forms a
  block of `n*5` bytes (`lea (%eax,%eax,4),%ebp` at `0x47d972`) and reads it
  **three** times (`movl $0x3,0x14(%esp)` at `0x47d978`, over the pointers at
  `+0x24`, `+0x28`, `+0x2c`) — that is `15 × n`;
- reads five groups at record `+0x590` with a 4-byte stride
  (`lea 0x590(%edi),%ebp` at `0x47d9a7`, `movl $0x5` at `0x47d9ad`,
  `add $0x4,%ebp` at `0x47d9e1`), each `8 × count` bytes
  (`lea 0x0(,%eax,8),%ebx` at `0x47d9bc`);
- reads the group at record `+0x38` in **12-byte** units
  (`mov 0x38(%edi),%ebx` at `0x47d9eb`,
  `lea (%ebx,%ebx,2),%ebx` / `shl $0x2,%ebx` at `0x47d9f2`) — that is
  `12 × n`;
- seeks the closing `0x4e24` at `0x47da2e`.

The matching writer at `0x47da40` emits the same tags, the same count from
record `+0x462` (`lea 0x462(%esi),%ebp` at `0x47da58`), the same `6`-byte
group (`push $0x6` at `0x47da8c`), the same three `n*5` groups
(`lea (%eax,%eax,4),%eax` at `0x47dac7`), the same five `8`-byte groups
(`lea 0x0(,%eax,8),%ecx` at `0x47daec`) and the same `12`-byte group
(`lea (%eax,%eax,2),%edx` / `shl $0x2,%edx` at `0x47db0a`), closing with
`0x4e24` at `0x47db24`. The collection writer calls it at `0x481365`.

The test's formula (`crates/rt3-kit/src/rail.rs:451-455`) is
`8 + 6×count + 15×record[+0x30] + 8×Σ five words at +0x590 + 12×record[+0x38]`,
which is the executable's rule exactly, group for group and multiplier for
multiplier. The `8` is the entry's own `0x4e21` tag plus its 32-bit count, and
the `+4` consumed at `:465` is the closing `0x4e24`.

### The measured station trailer counts, re-derived independently

I re-derived the whole corpus through the **production** reader from a scratch
crate outside the candidate (the candidate was not modified), not through the
test's own helper. Every number in the evidence record's table is reproduced:

```text
East Coast, USA     cap=10 active= 8 trailer= 3111 entries=8
Eastern Canada      cap=10 active= 1 trailer=  318 entries=1
Greenland Growing   cap=70 active=54 trailer=13662 entries=54
Japan Trembles       cap=30 active=23 trailer= 8487 entries=23
Poland              cap=30 active=14 trailer= 4200 entries=14
Rhodes Unfinished   cap=10 active= 1 trailer=  318 entries=1
Southern Pacific    cap=50 active=38 trailer= 9174 entries=38
Tutorial_2          cap=30 active=20 trailer= 8652 entries=20
War Effort          cap=70 active=63 trailer=24228 entries=63
```

and the aggregate claims:

```text
maps=43  empty_trailer=34  nonempty=9  total entries=222
capacity histogram: {10: 37, 30: 3, 50: 1, 70: 2}   max = 70
maps with capacity > 16: 6
```

The record's "222 entries across nine shipped maps", "the other 34 shipped
maps have empty station trailers", the nine-row table, and the "Six maps have
more than the former 16-slot cap" sentence all hold exactly. I also confirmed
that all five eight-byte-group counts (`+0x590`…`+0x5a0`) are zero in every
one of the 222 shipped records, so the record's statement that "the executable
establishes their size rule" while the fixtures do not exercise it is accurate
— and I verified that the `8 ×` multiplier for that group comes from the
executable, not from a fit to the fixtures.

For the populated save the three entry lengths are 261, 228 and 378 bytes,
ending on `0x4e24` each, with the collection's `0x4a3b` immediately after the
third. The trailer's own count word equals record `+0x462` in all three
(11, 8, 11), which is the cross-check the helper asserts at
`crates/rt3-kit/src/rail.rs:444`.

### The 70/71 boundary is tight in both directions

`enforces_station_slot_limit` (`:528-540`) builds a synthetic collection with
the correct `(capacity + 8) >> 3` mask size — the allocation the executable
performs at `0x517e66` (`add $0x8,%ecx` / `shr $0x3,%ecx`) — and asserts 70 is
admitted and 71 is refused. I mutated the cap in a scratch copy:

- `max_capacity` 70 → 71: the test **FAILS** ("assertion failed:
  `stations(&make(71)).is_none()`").
- `max_capacity` 70 → 69: the test **FAILS** ("70 station slots").

So the assertion is tight in both directions; it is not merely permissive.

### The 70 cap is observed, and the record says so

The executable imposes no ceiling on the station capacity: the generic
collection reader at `0x518680` takes the capacity from the file, and
`0x517d90` allocates the mask from it. 70 is the largest capacity in the
shipped corpus, and the record states it that way — `docs/evidence/rail-v1.md:176`
says the reader "admits up to 70 slots, the largest capacity in the 43 shipped
maps", and the pull request's body says "the observed maximum". The record
does not claim an executable-derived limit, and the executable-derived sizing
(the four byte-size rules and their addresses) is kept separate from the
observed sizing (the counts and byte totals) throughout. That is the
distinction the change's claim rests on, and it is drawn correctly.

I confirmed the "the old 16-slot limit rejected six shipped maps" claim by
running the corpus against the base revision's 16-slot reader: it rejected
exactly Greenland Growing, Japan Trembles, Poland, Southern Pacific, War
Effort and Tutorial_2 — the six maps whose capacity exceeds 16, and no
others. Nothing that parsed before stopped parsing: the other 37 maps still
parse.

### The new assertions were made to fail before they were believed

The pull request's body carries the original red and the mutated red. I
reproduced both against the exact revision.

**Original red** — I took the base revision's `rail.rs` and added only the two
new tests, leaving the old 16-slot reader in place:

```text
test rail::tests::enforces_station_slot_limit ... FAILED
test rail::tests::reads_station_framing_in_shipped_maps ... FAILED
Greenland Growing: station collection
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 76 filtered out;
finished in 18.39s
```

This matches the pull request's recorded red verbatim, including the
"Greenland Growing: station collection" line.

**Mutated red** — changing the 12-byte entry width to 11 in a scratch copy:

```text
assertion `left == right` failed: populated save: station trailer 0
  left: 5888
 right: 20004
```

This matches the pull request's recorded mutation output verbatim.

**Two further mutations I added**, to show the framing check is not merely
restating the recorded totals:

- group-2 factor `15 → 14`: `reads_station_framing_in_shipped_maps` **FAILS**
  ("East Coast, USA: station trailer 0").
- expected trailer bytes `3111 → 3112`: the same test **FAILS**, showing the
  measured table is asserted, not merely documented.

Each mutation was made in a scratch copy; the candidate was left untouched
(`git diff --quiet HEAD` is clean, `git status --porcelain` shows only the
untracked `.opencode/`).

### The save caller still sees raw trailer bytes

The change does not decode or reshape the trailer; `FixedBlobCollection.trailer`
remains the raw byte block (`crates/rt3-kit/src/fixed.rs:112-120`). I verified
this through the public API:

```text
rail::stations trailer len  = 867
save.stations.trailer len   = 867
identical bytes             = true
tag=0x4e21 count=11
trailer bytes match the source file slice = true
```

The trailer exposed to `rt3-kit::save` is byte-identical to the reader's and is
a byte-exact slice of the source file — the existing save caller still sees
raw trailer bytes, and the `save.rs:73` path is unchanged. The change's
"Scope" note in the pull request body is accurate on this point.

### Documentation

- `docs/evidence/rail-v1.md:174-223` — the new section is dated in style with
  the file's existing corrections, states the claim, gives the byte-size table,
  cites the executable addresses, and gives the reproduce commands I ran. The
  reproduce block uses `"$RT3_HOME/RT3.exe"` and `cargo test -p rt3-kit
  rail::tests`, and names `RT3_HOME` and `RT3_TRACK_SAVE` as the variables
  needed — no machine-local absolute path appears in the diff.
- The measured table matches my independent re-derivation row for row.
- The cross-reference `docs/evidence/gmc-save-v1.md:142` →
  `rail-v1.md#station-trailer-framing` resolves to the `## Station trailer
  framing` heading at `docs/evidence/rail-v1.md:174`.
- The superseded sentence in `gmc-save-v1.md` was narrowed rather than left
  contradicting the new section: the old text said "the trailer contents … remain
  open", and the new text keeps the payload semantics open while pointing at
  the measured framing. The still-open items (record field meanings, the
  trailer data groups' payload semantics, station positions and names) are
  carried in both files, consistent with the pull request's "Scope" note.
- No original game bytes, map bytes or save bytes enter the diff; the tests
  read the installation and the fixture at run time only.

### Gates run on this revision

- `cargo test -p rt3-kit rail::tests` with `RT3_HOME` and `RT3_TRACK_SAVE`
  inherited: **12 passed; 0 failed; 0 ignored; 0 measured; 66 filtered out** —
  both new tests green, the ten pre-existing rail tests unaffected.
- `cargo test --workspace` with `RT3_HOME` and `RT3_TRACK_SAVE`: **all green**
  (no failures in any test binary).
- `cargo fmt --all -- --check`: clean. `cargo clippy --workspace --all-targets
  -- -D warnings`: clean.
- `sh tools/evidence.sh check` with `RT3_HOME`: exit 0 (the three optional
  save fixtures were unset and self-skipped).
- CI on this head is green (`gh pr checks 104`: `check` pass, run
  `46478001847`).
- The full fixture-backed workspace gates are tracked separately by the
  coordinator; I did not duplicate them beyond the runs above.
- No emulator or oracle was booted, so no capture lock was needed
  (`docs/environment.md`); `RT3_HOME` was read only and never written to.

## Findings

None.

The 70-slot admission is the observed maximum in the corpus and the record
says so; the six maps the old cap rejected are exactly the six the new cap
admits. The trailer framing is reconstructed from the executable's reader and
writer at the addresses the record cites, and the four byte-size rules in the
test are the executable's rules, not a fit to the fixtures — which the record
states, including that the eight-byte group counts are zero in every fixture
and that only the executable establishes that rule. The 222 shipped entries and
the nine-map table are re-derived exactly, the 70/71 boundary is tight in both
directions, the original red and the mutated red reproduce verbatim, and the
save caller still sees the raw trailer bytes.

## Scope discipline

The change is confined to the three files in the pull request's file list. The
only behavioural change is the station reader's admission threshold; the
record size, the parse logic, the trailer exposure and every other reader are
untouched, and the shared `fixed` reader's defaults are not relaxed. The change
claims only the structural read of station collections and their trailer
framing; station positions, names, the payload semantics of the trailer data
groups and the record field meanings remain open in #62, as the pull request's
"Scope" note states and as both evidence records keep open. The pull request
references #62 without a `Closes #N`, which is correct while #62 remains open.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #104 received MiniMax-M3's round-1 AGREE on
  `082cc710aaa74e289aa37d92b8db23e91b0216e1` with no findings. The posted
  review matched the signed record byte for byte. The only later PR
  commit added that record.
- The reader and writer explain every trailer group and its size. The
  fixture check accounts for 222 entries across the 43 shipped maps and
  three in the populated save. The largest collection capacity is 70.
- The new tests failed against the old reader and pass on the candidate.
  The boundary accepts 70 slots and rejects 71. The populated-save
  check also rejects the deliberately altered 11-byte stride.
- `make fmt clippy test` passed with all five fixture variables set.
  All 154 Rust tests passed, the committed evidence reproduced, and the
  shell regression reported `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46481265266)
  and GitGuardian before the merge at `81adb13f3a376a53d965dad99de39612e6ea74a9`.

— Codex, completion coordinator
