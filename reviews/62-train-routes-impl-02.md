# Review — PR #106, train destination decoding (#62), round 2

- **Revision reviewed:** `a86f27aac01e008e3d8304cda7df1420ceab88af` — head of
  pull request #106 (`feat/62-train-routes`), base `feat/62-station-links`
  (`e91d04f473d50ea0167b010886d04ba431ea8141`).
- **Files checked** — from `gh pr view 106 --repo diegoami/rt3engine --json
  headRefOid,files`, matched the local diff from the base exactly:
  `crates/rt3-kit/src/companies.rs`, `crates/rt3-kit/src/fixed.rs`,
  `crates/rt3-kit/src/players.rs`, `crates/rt3-kit/src/rail.rs`,
  `docs/evidence/gmc-save-v1.md`, `docs/evidence/rail-v1.md`,
  `reviews/62-train-routes-impl-01.md`.
- **How the target was shown.** That command reported `headRefOid =
  a86f27aac01e008e3d8304cda7df1420ceab88af`; the detached worktree's `HEAD` is
  that sha (`git rev-parse HEAD`), and `git diff --name-only
  e91d04f473d50ea0167b010886d04ba431ea8141..HEAD` printed the same seven files.
  The revision held equals the named target and the file list equals the
  change's file list, so this is the right tree.
- **Round-one revision:** `34ef6bfd64b52be17b7031ddbb53e05c515786f9`.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**. **Tool:** OpenCode (this session).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 2 of the implementation stage.
- **Reviewer substitution (owner-directed).** The slot names
  `opencode-go/gpt-6-luna#high` as reviewer of each change; the owner directed
  this review to MiniMax-M3. I judged the change as an independent reviewer
  from a different model family than the implementer (`zai-coding-plan/glm-5.3`),
  the invariant the process protects. I took no part in the implementation and
  hold no context from it.

## What changed since round 1

`git diff --name-only 34ef6bf HEAD -- crates` is **empty**: no Rust source,
test or fixture changed, so the round-one and coordinator runs still cover the
identical code and assertions with all fixtures. The only product delta is
`docs/evidence/rail-v1.md`; the other file is the round-one record itself. The
reviewed tree is unmodified.

## What I verified

The original executable was opened read-only from `RT3_HOME` and disassembled
headlessly; its SHA-256 matches the build recorded in `docs/environment.md`.

**The wrapper calls the tag writer before the generic header writer.** At
`0x4b27a0..0x4b27c8`: `mov $0x5209,%edx` at `0x4b27a9`, `call 0x531340` at
`0x4b27b0` (inner tag), then `call 0x517d90` at `0x4b27bd` (generic writer).
Both addresses in the new sentence are exact.

**Counting the generic writes after that inner tag.** At
`0x517d90..0x517e15` there are **eight** calls to the word writer `0x531030`,
each taking a four-byte object field: `0x517da4` `+0x04`, `0x517db2` `+0x08`,
`0x517dc0` `+0x0c`, `0x517dce` `+0x10`, `0x517ddc` `+0x14`, `0x517dea`
`+0x18`, `0x517df8` `+0x1c`, `0x517e10` `+0x20`. The inner tag occupies the
section word at `+0x04` (the outer tag is `+0x00`), so the eight generic writes
occupy `+0x08` through `+0x24`: **seven** are header words at `+0x08` through
`+0x20`, and the **eighth** is the first level-table word at `+0x24`. The new
sentence says exactly this, and both counts are right.

**The amended offsets, independently.** `0x517dea` writes object `+0x18` and
`0x517df8` writes object `+0x1c`, so by the counting above they land at
section `+0x1c` and `+0x20`. Which object field is which is fixed by two
other paths: the allocation path at `0x5189b5` loads, increments and stores
back **object `+0x1c`**, and the deletion path at `0x518a89` decrements
**object `+0x18`** — two distinct fields four bytes apart. The active count is
therefore the object `+0x18` word and the serial counter the object `+0x1c`
word, so the new sentence's two mappings are correct. After the write at
`0x517e10` the writer emits the level triple at `0x517e21` (`ebx+0x48` →
section `+0x28`) and `0x517e2e` (`ebx+0x58` → section `+0x2c`), so the triple
starts at `+0x24`, matching the reader's level-table position.

**The measurements, re-taken.** The shipped maps were re-measured with a
reader that parses the section bytes itself, not through the change's code: 43
shipped maps, **6 with populated train collections and 37 empty**; **12 maps
at width 469 and 31 at 473**; **55 destination slots in the shipped maps, all
55 of station kind** (bit 7 clear); and per-map destinations 8, 3, 8, 10, 26, 0
with trailer bytes 440, 161, 440, 534, 1,422, 40 — every row of the fixture
table reproduced exactly. The header word at section `+0x1c` equals the active
count in all 43 maps, and the word at `+0x20` diverges in exactly the three
populated maps with deletions (Greenland Growing 1 against 2, Tutorial_2 12
against 13, War Effort 5 against 17) — a monotonic allocation counter that
outlives deletions, as the section now says.

**The revised destination count.** The round-one non-blocking finding — "All
57 destination slots", which mixed the shipped maps with the populated save —
is corrected: the section now says "All 55 destinations in the shipped maps
and both destinations in the populated save resolve to station records". I
measured 55 in the shipped maps, all station-kind. I also located and
measured the populated save itself — the British Isles fixture whose SHA-256
`2a8f6e72…` is the one `docs/evidence/gmc-save-v1.md` records — and it holds
**one** train at width 473, destination count **2**, both of station kind, in
the order station slots **1 and 2**, with the signed `+0x08` index at **+1**
and a **110-byte** trailer between the `0x520a` and `0x520b` end tags. Its
`+0x20` word is 1, equal to its active count, which is the coincidence the
section's independence claim predicts when no deletion has occurred. That
reproduces the fixture table's populated-save row and every sentence the
section makes about the save. The two sets are now named separately, and no
claim is false.

**The signed index test.** At `0x4b2bd0..0x4b2be2`: `mov 0x8(%ecx),%eax` loads
the index, `test %eax,%eax` at `0x4b2bd3`, and `jl 0x4b2bdf` at `0x4b2bd5` is a
**signed** branch whose target `xor %eax,%eax` returns no destination. The
new sentence — "The indexed lookup at `0x4b2bd0` returns no destination when
its signed test branches at `0x4b2bd5`" — names the test and its branch
address exactly, and no longer claims the executable compares against `-1`
specifically. This closes the round-one non-blocking finding.

## Findings

None. The round-one blocking finding — the address `0x517df1`, one word early
for the serial counter — is fixed: the section now identifies the wrapper's
inner tag at `0x4b27b0`, the generic writer call at `0x4b27bd`, the seven
header words at `+0x08` through `+0x20`, the active count's write at
`0x517dea` and the serial counter's write at `0x517df8`, each with the object
and section field it moves. Every address in the amended text resolves to the
code it names, and every count in it was reproduced independently.

## Scope discipline

The change is confined to the pull request's file list. This round touches only
`docs/evidence/rail-v1.md`; the decoder, the reader and the tests are
unchanged from the revision the round-one and coordinator runs covered. The
section's central claims — the `+0x20` word is a serial counter independent of
the active count, and the reader is right not to require it to equal the
active count — hold and are now anchored to addresses a reader can follow.
Route execution and loading settings stay open in #62, as the evidence keeps
open. The pull request references #62 without a `Closes #N`, which is right
while #62 remains open.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #106 received MiniMax-M3's round-2 AGREE on
  `a86f27aac01e008e3d8304cda7df1420ceab88af` after the evidence correction
  clarified the wrapper and generic writer sequence. The round-one and
  round-two reviews both matched their posted comments byte for byte.
  Retargeting to `main` preserved the initial train candidate's head and
  six-file diff. The round-two record labels the original feature branch
  as the base. GitHub reported `main` as the base in that round, with
  `e91d04f` as the actual merge base for the reviewed diff. The correction
  changed the evidence prose only. Before exiting, the reviewer added the
  populated-save remeasurement. The coordinator synchronized the existing
  comment with that final signed text and reran checks on the record-only
  update.
- The executable establishes the 51-byte trailer entries, the kind flag,
  the destination index and the serial counter's distinct role. The
  corpus checks both record widths, all 57 destination station slots,
  and the populated save's exact destination order.
- Wrong width, serial-count and destination-kind rules failed the synthetic
  regression. The verified candidate passed the same checks, including
  a synthetic track waypoint and malformed trailer refusals.
- The workspace gates passed with all five fixture variables and
  `RUST_TEST_THREADS=2` after the initial run hit fixture memory pressure.
  All 157 Rust tests passed, the committed default evidence reproduced,
  and the shell regression printed `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46501677965)
  and GitGuardian before the merge at `5982f36735d169ca7e8fe7fe4d5f71cefd63efe4`.

— Codex, completion coordinator
