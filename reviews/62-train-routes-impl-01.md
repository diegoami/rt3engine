# Review — PR #106, train destination decoding (#62), round 1

- **Revision reviewed:** `34ef6bfd64b52be17b7031ddbb53e05c515786f9` — the head of
  pull request #106 (`feat/62-train-routes`), base `feat/62-station-links`
  (`e91d04f473d50ea0167b010886d04ba431ea8141`).
- **Files checked** — the pull request's file list, from
  `gh pr view 106 --repo diegoami/rt3engine --json headRefOid,files`, matched the
  local diff from the base exactly:
  - `crates/rt3-kit/src/companies.rs`
  - `crates/rt3-kit/src/fixed.rs`
  - `crates/rt3-kit/src/players.rs`
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 106 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  34ef6bfd64b52be17b7031ddbb53e05c515786f9` and exactly the six files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `34ef6bfd64b52be17b7031ddbb53e05c515786f9`), and
  `git diff --name-only e91d04f473d50ea0167b010886d04ba431ea8141..HEAD` printed
  the same six files (320 insertions, 19 deletions). The revision held equals
  the named target and the file list equals the change's file list, so this is
  the right tree. Every finding below names a file from that list. The base may
  retarget to `main` when #105 merges; the head and the six-file diff are
  unchanged by that retarget.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** The project slot names
  `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  directed this review to MiniMax-M3, so I judged the change as an independent
  reviewer from a different model family than the implementer
  (`zai-coding-plan/glm-5.3`), which is the invariant the process protects. I
  did not take part in the implementation and hold no context from it.

## What I verified

### Target and shape

The revision, the six-file diff and the executable anchors were checked against
the real files, not against the change's description.

### The executable anchors

The original executable was opened read-only from `RT3_HOME` and decompiled
headlessly; its SHA-256 matches the build recorded in `docs/environment.md`.
Every anchor the new evidence section adds resolves to real code, and the
instruction-level reading confirms the wording:

- `0x4b2700` is the collection reader; `0x4b2765` is `CALL 0x004a84b0`, the
  entry reader — the address is exact. The same function reads the inner tag
  `0x5209` (`0x4b270e`), the end tag `0x520a` (`0x4b272d`) and loops over the
  active count (`0x4b2741`).
- `0x4a84b0` is the entry reader: it writes the `0x5dc1` tag (`0x4a84bd`), reads
  the destination count from object `+0x4` (`0x4a84cb`), scales it by 51 at
  `0x4a84de` (`IMUL ECX,ECX,0x33`) and writes the `0x5dc2` tag (`0x4a8523`).
  The address `0x4a84de` is exact.
- `0x4a7030` is the writer: it emits `0x5dc1` (`0x4a7038`), the same 51-byte
  stride (`0x4a704d`) and `0x5dc2` (`0x4a705a`) — the same framed bytes.
- `0x4b2bd0` is the destination lookup: it reads the index from object `+0x8`,
  returns null for a negative index and computes `base + index * 0x33`, so the
  index is zero-based.
- `0x4a83c8` loads the destination's `+0x28` byte and `0x4a83cd` (`JNS`) tests
  bit 7 of it. The bit-7-clear branch reads the little-endian u16 station slot
  at `+0x29` at `0x4a8402` and looks up the station database; the bit-7-set
  branch returns the little-endian u32 track waypoint at `+0x2b` at `0x4a83fa`.
  The station branch resolves the selected station's attached track through its
  `+0x08` field at `0x4a844a`. The record's `+0x08` word is compared against
  `-1` before use, so a negative index means no current destination.
- `0x5189b5`–`0x5189bf` is the allocation path: it loads the counter, increments
  it, stores it back and derives an identifier from it (`ADD 0xa`,
  `IMUL 0x3e8`).
- `0x518a89` is the deletion path: it decrements the active-count field, which
  is a *different* field from the counter. So the counter and the active count
  are independent, as the evidence section claims.

### The measured behaviour

The shipped maps and the populated save were re-measured with an independent
reader that parses the section bytes itself rather than through the change's
code:

- **Alternate train width.** Across the 43 shipped maps the train header width
  is 469 in exactly twelve maps and 473 in the other 31; the stored record size
  equals the header width (the 469-byte maps parse to complete records and a
  fully consumed trailer). The populated save is 473.
- **Serial word independent of the active count.** The header word at section
  `+0x20` equals the active count in 40 maps and diverges in exactly the three
  populated ones — Greenland Growing 2 against 1 active train, Tutorial_2 13
  against 12, War Effort 17 against 5 — which is what a monotonic allocation
  counter that survives deletions looks like, and it matches the executable's
  increment-on-allocation and decrement-of-the-other-field behaviour.
- **Finite trailer consumption.** Every populated map's trailer walks as one
  `0x5dc1` / count × 51 bytes / `0x5dc2` frame per active train in record
  order, with zero bytes left over in all six maps. The decoder's
  `trailer.is_empty()` check enforces that, and the fixture table (trailer
  bytes 440, 161, 440, 534, 1,422, 40; destinations 8, 3, 8, 10, 26, 0) is
  reproduced exactly.
- **Typed target kinds and current index.** All 55 shipped-map destination
  slots are of the station kind and resolve to station records; the populated
  save holds station slots 1 and 2 with current index 1, and War Effort's five
  trains have empty routes with index `-1`. The decoder's bit-7 test on `+0x28`
  and its signed index at `+0x08` reproduce all of this.

### The tests

`cargo test -p rt3-kit decodes_train` passed (2 tests) and
`cargo test -p rt3-kit reads_all_track_sections_from_the_populated_fixture`
passed (1 test), with `RT3_HOME` and `RT3_TRACK_SAVE` inherited; the whole
`rt3-kit` suite passed (81 tests). Each new assertion was shown able to fail:
against a copy of the tree, restoring the old `== active` header check, dropping
the alternate width, dropping the complete-consumption check, inverting the
destination-kind bit and dropping the index bound each turned the new tests
red. The copy was discarded and the reviewed tree is unmodified.

The base reader required a 473-byte width and a header word equal to the active
count, so it rejected every 469-byte map and every map whose counter had
outlived a deletion. This change fixes a real defect rather than restating a
working one.

## Findings

1. **blocking** — `docs/evidence/rail-v1.md:276`: the new sentence reads "The
   collection writer stores the database object's `+0x1c` word there
   (`0x517df1`)", where "there" is the section `+0x20` word that the section
   calls the serial counter. The address points one header word early.

   The collection writer emits eight header words in order, and the section it
   writes starts at the inner tag: `0x517d9d` writes the first word (`+0x4`,
   the inner tag `0x5209`), then `+0x8`, `+0xc`, `+0x10`, `+0x14`, `+0x18`,
   `+0x1c` and `+0x20`. The write scoped at the cited address, `0x517df1`
   (`LEA EDX,[EBX + 0x1c]`, `CALL 0x00531030` at `0x517df8`), is the **seventh**
   word, so it lands in section `+0x1c` — the **active count**. The eighth
   word, the one that reaches the section `+0x20` slot the reader treats as the
   counter, is the immediately following write: `LEA EDI,[EBX + 0x20]` at
   `0x517e05` with its `CALL 0x00531030` at `0x517e10`.

   The layout is fixed by the data and by the writer together: the section is
   `0x32cd` (written separately at `0x445444`), then these eight words, then
   the level table at section `+0x36`, which is where the reader and the
   writer's own level-table region agree. Word seven is therefore the active
   count and word eight the counter — the same order the loader and the
   deletion path use, where the active count and the counter are two distinct
   fields four bytes apart.

   The substance of the sentence is right, and the section's central claim
   holds: the word at section `+0x20` is a serial counter, it is independent
   of the active count, and the reader is right not to require it to equal the
   active count. What is wrong is the address a reader would follow. `0x517df1`
   is the write of the active count, one word before the counter's own write.
   Fixing the address (or naming the field the address writes) is required for
   the correctness of the claim the change adds, and it is a one-line change in
   this file; it is not a separate concern.

2. **non-blocking** — `docs/evidence/rail-v1.md:315`: "All 57 destination slots
   resolve to station records" follows the sentence about the 37 shipped maps
   with empty train collections, and reads as a shipped-map total. The shipped
   maps hold **55** destination slots; 57 counts the populated save's two as
   well, which the next sentence discusses separately. All 57 do resolve to
   station records, so no claim is false, but the paragraph would be clearer
   if the count named the two sets.

3. **non-blocking** — `docs/evidence/rail-v1.md:288`: "The executable treats
   negative indices as absent" generalises the executable's own test, which
   compares the `+0x08` word against `-1` specifically. The decoder accepts any
   negative value, which is a safe superset of the original behaviour, and the
   next sentence records that the fixtures use `-1`. Worth wording as the
   executable has it.

## Scope discipline

The change is confined to the six files in the pull request's file list. The
behavioural change is the train reader's record width, the header word's
interpretation and the new route decoder; `companies.rs` and `players.rs` only
move from `Option<u32>` to the `HeaderWord` enum with identical semantics, and
the shared reader's other defaults are untouched. The change claims the
structural read of train destinations, their kinds and the current index;
route execution, loading settings and the meaning of the remaining record
fields stay open in #62, as the evidence records themselves keep open. The
pull request references #62 without a `Closes #N`, which is right while #62
remains open.

The five-fixture workspace gates are the coordinator's; I ran only the
`rt3-kit` tests named in the brief and the wider `rt3-kit` suite, so the
workspace gate is neither duplicated nor pre-empted.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK
