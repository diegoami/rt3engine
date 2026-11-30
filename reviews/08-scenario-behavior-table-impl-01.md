# Review — Tagged scenario behavior table (issue #8, PR #98)

- **Revision reviewed:** `2e728407c4aa4c90de9f7bd95ee167bbd7384ff8` — the head of
  pull request #98, branch `re/8-scenario-behavior-table`.
- **Target proof.** `gh pr view 98 --repo diegoami/rt3engine --json
  headRefOid,files` reported head `2e728407c4aa4c90de9f7bd95ee167bbd7384ff8`
  and the file list below. The local detached `HEAD` is that same commit
  (`git rev-parse HEAD` → `2e728407c4aa4c90de9f7bd95ee167bbd7384ff8`), and
  the local branch `re/8-scenario-behavior-table` points at it.
  `git merge-base origin/main HEAD` gave
  `5e9f88a81b341542db83e95769cab5fa816873f8`, and
  `git diff --name-only 5e9f88a..2e72840` printed exactly the same two files
  (`crates/rt3-kit/src/map.rs` +52 −2, `docs/evidence/gmp-format-v1.md` +46 −0
  — the pull request's file list). The revision held equals the named target
  and the file list equals the change's file list, so this is the right tree
  and not a wrong target.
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
  family.

## Verification

Everything below was reproduced against the real files, the real executable and
the read-only installation behind `RT3_HOME`. The reviewed tree was never
edited (a scratch copy carried the mutation experiments; `git status
--porcelain` in the reviewed tree shows only the pre-existing untracked
`.opencode/`, and `git diff 2e72840` is empty). The installation was read only.

### The focused test, on the reviewed revision

`cargo test -p rt3-kit parses_every_shipped_map`, with the installation behind
`RT3_HOME` (the GOG installation described in `docs/environment.md`):

```text
test map::tests::parses_every_shipped_map ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 9.66s
```

`cargo test --workspace` is green (73 `rt3-kit` tests and every other crate),
`cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets
-- -D warnings` are clean, and the `check` CI job on the pull-request head is
green (run `46384329328`). No oracle or emulator boot was involved, so no
capture lock was taken.

### The corpus figures, re-derived independently

I re-measured the frame and the slot table from the installed `.gmp` files with
my own reader — my own copy of the framing rules, not the candidate's helper —
against the 43 shipped maps:

| Claim in `docs/evidence/gmp-format-v1.md` | Independent result |
|---|---|
| opening u32 `0x32c8` at byte 974, in all 43 maps | 43/43 |
| payload begins at byte 978, in all 43 maps | 43/43 (payload start 978 for every map) |
| payload is 20,268 bytes | 20,268 (`0x4f2c`) |
| closing u32 `0x32c9` at byte 21,246 | 43/43 |
| the frame holds in the three legacy maps | Pacific Coastal (9610), Tutorial_1 and Tutorial_2 (9609) — all three carry both tags |
| the table starts at payload `+0x0fe3` = file byte 5045 | 978 + `0x0fe3` = 5045 ✓ |
| 12 slots of 1,249 bytes (`0x4e1`) | table end `0x0fe3` + 12 × `0x4e1` = `0x4a6f` = 19,055, inside the 20,268-byte payload ✓ |
| 516 slots checked | 516 |
| histogram over rule counts 0–5 = `[340, 30, 17, 20, 52, 57]` | `[340, 30, 17, 20, 52, 57]` (sums to 516) |
| 617 selected rule records | 617 (0·340 + 1·30 + 2·17 + 3·20 + 4·52 + 5·57) |
| the word at slot `+1005` observed as f32 from 3.0 to 50.0 | observed min 3.0, max 50.0, all 516 inside the range |
| the label field is a nonempty, NUL-terminated ASCII name | 516/516: all NUL-terminated, all zero-padded after the terminator, all ASCII, lengths 1–17 inside the 61-byte field |

The slot layout arithmetic closes exactly, with no slack: label 61 bytes → count
u32 at 61 → five 188-byte rule positions from 65 (`65 + 5 × 188 = 1005`) → the
four-byte word at 1005 → 240 remaining bytes (`0x4e1 − 1009`). That is the
document's slot table, field for field.

### The loader pointer and the offset bases, in `RT3.exe`

Every address in the document's new *Tagged scenario record* section was
checked against the executable with `objdump`.

**1 — The caller and the loader pointer.** `0x00445b30` is
`mov 0x6cec78,%ecx` followed by `call 0x443a50` at `0x00445b44`: the caller
passes the object at `[0x006cec78]` to `0x00443a50`, exactly as documented.
The global is a real pointer, not a constant: it is written by
`mov %ecx,0x6cec78` at `0x00482ff9` and `mov %eax,0x6cec78` at `0x004830c5`,
and read at many sites including the generator.

**2 — The loader seeks the tags and copies the payload.** In `0x00443a50`:
`mov %ecx,%ebx` at `0x00443a6a` makes the passed object the base register,
and the payload lands at `lea 0x4(%ebx),%edx` (`0x00443dde`). The tag and copy
sequence is `mov $0x32c8,%edx` / `call 0x531360` (`0x00443dc9`, the opening
tag), `push $0x4f2c` / `call 0x531150` (`0x00443de3`, the copy into object
`+4`), and `mov $0x32c9,%edx` / `call 0x531360` (`0x00443dec`, the closing
tag). The copied length `0x4f2c` is 20,268 — the same `MAP_RECORD_LEN` the
reader uses — so the loader's payload length and the reader's record length
agree.

**3 — The writer writes the matching frame.** At `0x00444dd0`'s frame:
`mov $0x32c8,%edx` / `call 0x531340` (`0x00444f83`), `push $0x4f2c` /
`lea 0x4(%ebx),%edx` / `call 0x531030` (`0x00444f9b`), and
`mov $0x32c9,%edx` / `call 0x531340` (`0x00444fa0`). The document's
`0x00444f83..0x00444fa0` range is exact.

**4 — The generator reads the same object, at the documented offsets.**
`0x00412d70` iterates the slots: `add $0x4e1,%esi` (`0x00412f6f`) and
`cmp $0x3a8c,%esi` (`0x00412f76`) — the stride is `0x4e1` and
`0x3a8c / 0x4e1` is exactly 12. The rule count is read at
`mov 0x1024(%esi,%ecx,1),%eax` (`0x00412ec1`) with the index taken from
`mov 0x6cec78,%ecx` (`0x00412ebb`) — the same loader object — and the records
are copied from `add $0x1028,%esi` (`0x00412ee9`), at the stride
`imul $0xbc,%eax,%eax` (`0x00412ecb`), i.e. 188 bytes per record, matching
the document. The word is read at `mov 0x13d4(%esi,%edx,1),%eax`
(`0x00412f31`).

**5 — The three offset bases reconcile exactly.** The document's bases are
payload `+0x0fe3`, object `+0x0fe7` and file byte 5045. Object `+0xfe7`
equals payload `+0xfe3` plus the 4-byte tag — the loader's object base, as the
loader itself shows (`lea 0x4(%ebx)`). File byte 5045 equals payload start 978
plus `0x0fe3`. And the generator's three offsets fall exactly on the slot-0
fields of the table: `0x1024 − 0x0fe7 = 61` (the count), `0x1028 − 0x0fe7 = 65`
(the first rule position), `0x13d4 − 0x0fe7 = 1005` (the word). The three
bases the document states are one consistent set, and each is anchored in the
binary rather than asserted.

The document's "for byte positions inside the payload, object offsets equal
file offsets measured from the opening tag" holds in the sense that matters
here: the object base sits 4 bytes below the payload base and the payload sits
4 bytes below the opening tag, so the same +4 correction applies on both
sides, and the table's own fields land on the slot offsets the document
tabulates.

### The mutations, reproduced

The pull-request body claims that "using `0x0fe7` in place of payload offset
`0x0fe3` in scratch" fails. I made that change in a scratch copy and got the
intended failure:

```text
thread 'map::tests::parses_every_shipped_map' panicked at crates/rt3-kit/src/map.rs:208:13:
Alternate USA.gmp: slot 0 word outside the observed range
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.15s
```

The message and the map named match the pull-request body exactly. Reading the
table from the wrong base independently shows why: from payload `+0x0fe3` the
twelve labels read `Grain WH`, `Corn WH`, `Corn & Grain WH`, `Cattle`, `Dairy`,
`# 6` … `# 12`, while from payload `+0x0fe7` they read `n WH`, ` WH`,
` & Grain WH`, `le`, `y` and six labels that are not terminated at all. The
offset base is therefore load-bearing, not decorative.

I also mutated the expected histogram alone, to `340, 30, 17, 20, 52, 58`, and
the new assertion failed on its own:

```text
assertion `left == right` failed: tagged-frame rule counts 0..=5 across all shipped maps
  left: [340, 30, 17, 20, 52, 57]
 right: [340, 30, 17, 20, 52, 58]
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 72 filtered out; finished in 2.93s
```

So the histogram equality is independently load-bearing, and the measured value
is exactly the recorded one.

### What a passing check would have caught

Had the opening or closing tag been read from the wrong place, the frame
assertions would have failed as the scratch run above failed. Had the payload
length been taken as anything other than 20,268, the closing tag at byte
21,246 would not have been found in 43/43 maps, and the loader's `0x4f2c` would
not have agreed with `MAP_RECORD_LEN`. Had the table base been the object base
rather than the payload base, the scratch mutation would have failed. Had the
slot stride been other than `0x4e1`, or the slot count other than 12, the
labels would not have fallen where they do and the histogram would not have
summed to 516. Had any of the three generator offsets been misread, the count,
the record stride or the word would not have landed on slot `+61`, `+65` and
`+1005`. Had the label, count or word ranges been wrong, the per-slot
assertions would have failed. Had the histogram been wrong in any one of its
six bins, the equality would have failed as shown.

## Findings

No blocking finding remains, and no non-blocking finding is recorded either.
The change does what it claims, its claims are backed by the binary and by the
installation, and its check is discriminating.

Two points of scope are noted for the record rather than as findings:

- The document's dated correction is correctly scoped. The earlier
  "Corrected claims" text about file `0x3008` / record `0x3008` is retained
  verbatim and marked historical by the note at the head of the document
  (`docs/evidence/gmp-format-v1.md:10-12`), and the new section is a dated
  correction rather than a rewrite of the older one — which is what the
  record-keeping rule requires of a correction found after the fact.
- The document's internal anchor (`#tagged-scenario-record`) and its cross-link
  to `gmp-cities-v1.md#numbered-behavior-names` both resolve to existing
  headings; I checked both.

The document keeps the open questions open — "the rule fields, label use,
meaning of the float and activation of slots in gameplay remain open" — and the
pull request's scope paragraph says the same. This review confirms the framing
and the offsets; it claims nothing about the gameplay meaning, and the open
list still carries it.

## Not checked, and why

- **The pull request's body protocol.** The body was read and is consistent
  with the diff (what was built; the done-when; the check output; the scope).
  `closingIssuesReferences` is empty, which is consistent with the body's
  `Advances #8` — a link rather than a close, as the protocol requires.
- **The full fixture-backed gate with every fixture variable set.** The brief
  for this review directs that the full gates are tracked separately by the
  coordinator and need not be repeated here; I ran the unit gate, fmt, clippy
  and the evidence check locally and found them green, and the `check` CI job
  on the head is green.
- **`tools/evidence.sh`'s handling of the optional fixture variables.** With
  `RT3_TRACK_SAVE` unset the script aborts under `set -u` at line 221
  (`RT3_TRACK_SAVE: parameter not set`). I confirmed the script is byte-for-byte
  the same on the merge-base tree and is not in this change's file list, so the
  abort is pre-existing and not introduced by this change; it is recorded here
  only so it is not mistaken for a gate failure of this pull request.
- **The gameplay meaning of the slots, the label semantics and the rule
  fields.** Out of the change's scope and left open by the document.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the change's
  file list is on a save path.

## Scope discipline

The change is confined to the two files in the pull request's file list.
Every finding above names a file in that list. The change is necessary to its
stated aim — pinning the tagged frame and the 12-slot generator input table in
the existing install-backed map check, and recording the loader pointer and the
three offset bases in the dated evidence — and carries no unrelated cleanup:
it adds one helper and one histogram assertion to an existing install-backed
test, and one dated evidence section plus a two-line historical note. No
separate concern was folded in. The project slot records `design: none`, so
this implementation review alone decides the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The fixture checked every opening and closing tag and all 516 slots
  across 43 installed maps. The histogram accounts for 617 selected
  rule records.
- A scratch run using object offset `0x0fe7` as the payload-relative
  offset failed on the first map. The dated evidence records the
  loader, generator, and three offset bases.
- The combined gate passed with all five fixture variables set. It ran
  147 Rust tests, the full evidence check, and the absent-fixture
  regression.
- PR #98 merged as `427880132fc25d5364b997246e067d7a0b6b4f83` after
  first-round MiniMax-M3 AGREE on `2e72840`, which passed workspace CI
  in run `46384329328`. The merge watcher returned before the workspace
  check had registered on the review-record commit. The workspace check
  on that head passed after merge in run `46386323203`. Issue #8 remains
  open.

— Codex, completion coordinator
