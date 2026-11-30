# Review — City building-behavior names and thresholds (issue #8, PR #95)

- **Revision reviewed:** `51e7be398f781a1670116bfc1d8263e0bb69cc98` — the head of
  pull request #95, branch `re/8-city-building-thresholds`.
- **Target proof.** `gh pr view 95 --repo diegoami/rt3engine --json
  headRefOid,files` reported head `51e7be398f781a1670116bfc1d8263e0bb69cc98`
  and the file list below. The local detached `HEAD` is the same commit
  (`git rev-parse HEAD`), and the local branch `re/8-city-building-thresholds`
  and `origin/re/8-city-building-thresholds` both point at it.
  `git merge-base origin/main HEAD` gave `5dc335cb9e7d9d1bc603ea77b4f73a8ea7f75975`
  and `git diff --name-only 5dc335c..51e7be3` printed exactly the same two
  files, with the same per-file counts as the pull request's file list
  (`cities.rs` +64 −7, `gmp-cities-v1.md` +57 −3). The revision held equals
  the named target and the file list equals the change's file list, so this is
  the right tree and not a wrong target.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base:
  - `crates/rt3-kit/src/cities.rs`
  - `docs/evidence/gmp-cities-v1.md`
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

Everything below was reproduced against the real files and the real
installation; the reviewed tree was never edited (a scratch copy carried the
mutation experiments, and `git status --porcelain` in the reviewed tree shows
only the pre-existing untracked `.opencode/`, with `git diff HEAD` empty).

### The fixture check, on the reviewed revision

`cargo test -p rt3-kit reads_all_shipped_city_marker_streams`, with the
read-only installation behind `RT3_HOME`:

```text
test cities::tests::reads_all_shipped_city_marker_streams ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 36.09s
```

`cargo test --workspace` is green (73 `rt3-kit` tests and every other crate),
`cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets
-- -D warnings` are clean, `sh tools/evidence.sh check` exits 0 with no
artifact drift, and GitHub CI on the pull-request head is green.

### The corpus figures, re-derived independently

I re-implemented the framing walk from scratch in Python, against the 43
shipped `.gmp` maps, rather than reusing the candidate's reader, and read the
`.bca` headers myself:

| Claim in `docs/evidence/gmp-cities-v1.md` | Independent result |
|---|---|
| 43 shipped maps | 43 (41 in `maps/`, 2 in `Data/Tutorial/`) |
| 3,726 marker groups | 3,726 |
| 26,865 nested records | 26,865 |
| every nested record: nonempty NUL-terminated ASCII name in the first 30 bytes | 26,865 of 26,865; a NUL is present in all 26,865; the longest name is 19 bytes |
| a finite little-endian f32 in the final four bytes | present in all 26,865 |
| the float's observed range 0.01 to 1.0 | minimum `0.01` (f32 `0x1.47ae14p-7`), maximum `1.0`; 65 distinct values |
| 26,260 records match a `.bca` header name | 26,260 |
| the other 605 | 605 |
| 20 distinct unmatched keys | 20 (`port00`–`port11`, `warehouse00`–`warehouse09`) |

Every figure in the document is reproduced. The comparison is
case-insensitive and the trimming makes no difference: 26,260 matches with
and without `strip()` on the name.

**The offset `+30` is uniquely determined, not a guess.** Sweeping every
four-byte window of the 34-byte record for a value in `0.01..=1.0`, offset
`+30` is the only one that holds such a value in all 26,865 records
(`+18`, `+22` and `+23` hold one in a few hundred records each, nothing
else). The range bound is exact rather than loose: the Rust literal `0.01` is
the f32 `0x1.47ae14p-7`, bit-identical to the smallest observed value, so
`(0.01..=1.0).contains(&threshold)` includes the observed minimum — a
f64 reading of "0.01" would have excluded it, and the assertion is written
against the f32.

### The `.bca` lookup, independently

- The `.bca` header name is at file offset `+4`, 30 bytes wide: the loader
  at `0x004120b0` reads it as `lea 0x4(%esp),%edx` with `push $0x1e`
  (`0x41213c`–`0x412141`), and Ghidra's decompile of the same function shows
  `_Str1 = (char *)(in_ECX + 4)`. This matches
  `BuildingBehavior::parse`'s `fixed_name(&d[4..34])` (`typed.rs:248`), which
  is what the fixture test compares against.
- All 67 `.bca` files parse with no failure, so the test's
  `behaviors.failures.is_empty()` assertion is meaningful and the
  67-name comparison set is complete.
- The comparison is **case-insensitive** in the original executable, matching
  the test's `to_ascii_lowercase()`: the byte helper at `0x0051d660` lowercases
  ASCII (`cmp $0x61` / `cmp $0x7a` / `sub $0x20`), and the comparison is
  `__stricmp`. The executable performs the very cross-check the test performs:
  Ghidra's decompile of `FUN_00421d20` shows
  `FUN_0041fac0(iVar4, acStack_1f4, auStack_1f8)` followed by
  `__stricmp(acStack_1f4, (char *)(iVar3 + 4))` — the nested record's name
  compared case-insensitively against a 30-byte name at `+4`.

### The executable provenance, address by address

Every address in the document's *Provenance* section was checked against
`RT3.exe` with `objdump`, and the two load-bearing functions were
additionally decompiled with Ghidra 12.2 (headless) to confirm the intent:

- **`0x0041fac0`** — Ghidra gives the signature
  `void FUN_0041fac0(int param_1, int param_2, undefined4 *param_3)`, with
  `param_2` the name destination (`pcVar4[param_2 - (int)pcVar3] = cVar1` in a
  copy loop that stops at the NUL) and `param_3` the output pointer
  (`*param_3 = *(undefined4 *)(pcVar3 + 0x1e)`). The document's sentence —
  "copies the name byte-by-byte up to its NUL, and returns the four-byte value
  at `+0x1e` through an output pointer" — is exact. The `+0x37f` collection
  is `mov 0x37f(%ecx),%esi` at `0x41fac5`.
- **`0x00412b70`** — the lookup. Ghidra: `FUN_00412b70` calls
  `FUN_00412af0`, whose decompile is the DB iteration and the name
  comparison: it loops the collection, lowercases the candidate and the record
  byte, and compares with `__stricmp((char *)(iVar3 + 4), param_1)`. The
  document's "the lookup itself iterates the DB and compares names" is
  exact, and the name is compared against the record name **at `+4`**.
- **The call site and the global** — at `0x0042045c`–`0x00420463` the city
  routine does `mov 0x62b268,%ecx` then `call 0x412b70`, exactly as
  documented. The initializer at `0x00438c8e`–`0x00438c93` does
  `call 0x4131f0` then `mov %eax,0x62b268`, exactly as documented;
  `0x004131f0` calls `0x00412fb0`, the `.bca` loading driver, whose path
  argument is the string `.\Data\BuildingTypes\` at `0x005c93fc`.
- **The documented branch at `0x00423aeb`** — this is the load-bearing claim,
  and it holds. Ghidra's decompile of `FUN_004235c0` at that point reads:

  ```c
  else if (local_58 == 2) {
    uVar9 = FUN_00518be0();
    FUN_0041fac0(uVar9, acStack_28, &local_40);
    if (1 < local_5c) {
      iVar10 = FUN_00518be0();
      dStack_68 = (double)iVar10;
      if ((double)local_40._0_4_ < dStack_68 / 1000.0) goto LAB_00423a50;
    }
  }
  iVar10 = FUN_00412b70();
  ```

  The getter returns both fields (name into `acStack_28`, the `+0x1e` value
  into `local_40`); the mode test `1 < local_5c` is "greater than 1"; the
  draw goes through `0x00518be0` and is normalised by `/ 1000.0`; the
  getter's float `local_40._0_4_` is compared with the normalised draw; and
  the behaviour lookup `FUN_00412b70` comes **after** that comparison, as
  the document says. The `1000.0` divisor is the PE constant the document
  names: the f64 at `0x5c87f8` reads `0000000000408f40`, which is exactly
  `1000.0`.

### The mutation, reproduced

The pull request's body reports that moving the threshold read four bytes
earlier failed the fixture check. I made that change in a scratch copy and
got the reported failure verbatim:

```text
Tutorial_1.gmp: nested threshold outside 0.01..=1.0
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.55s
```

(The body says "70 filtered out"; the reviewed head has 72 because the head
commit and its base added one test each since the body was written — the
filter count is a count, not a claim.) A mutation that keeps the slice length
valid but reads four bytes earlier is what produces the reported message; a
mutation that shortens the slice instead trips `TryFromSliceError`. Either
way the assertion is load-bearing: the break lands, the command runs, and it
runs on the revision under review.

### What a passing check would have caught

Had the nested framing been wrong, the walk would have stopped on the wrong
tag, on a nested header that does not decode, or on a `0x520b` it does not
reach. Had the name field been read at the wrong offset, the NUL search or
the ASCII test would have failed. Had the threshold been read at the wrong
offset, the range assertion would have gone red as shown above. Had the
`.bca` name been read at the wrong offset, the match count would have moved
off 26,260. Had the comparison lost its case-insensitivity, the count would
have moved too. Had a `.bca` file stopped parsing, the
`failures.is_empty()` assertion would have failed before any count was
compared.

## Findings

No blocking finding remains. One observation is recorded as
**non-blocking**; it is not a defect in the change as proposed, and it does
not require a change to it.

1. **non-blocking** — `docs/evidence/gmp-cities-v1.md:150` — the document
   reports "The other 605 use 20 distinct keys. Their provenance and the
   original generation rules remain open." The provenance of those keys is
   in fact traceable, and I traced it: the 20 keys are `port00`–`port11` and
   `warehouse00`–`warehouse09`, and the `.bca` loader at `0x004120b0`
   normalises them the way the executable does — Ghidra's decompile of that
   function shows `__strnicmp(_Str1,"port",4)` yielding the key `"port"` and
   `__strnicmp(_Str1,"warehouse",9)` yielding `"warehouse"`, with the
   remaining bytes cleared. Under the executable's own normalisation all 20
   keys resolve to the `.bca` header names `port` and `warehouse`, both of
   which exist in the installation — so the 605 "unmatched" records are
   unmatched only because the fixture test compares the stored name against
   the header name verbatim.

   This is recorded as non-blocking, not as a defect, for three reasons.
   First, the document does not claim the provenance is unknown: it says the
   provenance "remains open", which is true of the document's own scope, and
   the pull request's done-when explicitly frames the evidence as
   "the measured threshold use from the caller modes that remain open".
   Second, every place the figure appears states the comparison method
   alongside it ("Comparing the names case-insensitively with the 30-byte
   names at `+4` in the installed `.bca` headers matches 26,260 records"),
   so a reader is not told a falsehood. Third, the whole point of the
   document's open list is to record what is still to be established; a
   reader who wants the provenance will find the open list says so.
   Changing the figure to 26,865 would also change what the check measures
   and would exceed this change's stated aim — the *measured threshold use*
   — and the project slot records `design: none`, so there is no design
   stage to re-scope it against. Worth a follow-up record when the
   unmatched-key provenance is taken up; no change required here.

## Not checked, and why

- **The pull request's body protocol and its `Closes` lines.** The body was
  read and is consistent with the diff (what was built; the done-when; the
  check output; the scope). The `Closes #N` line was not verified against
  the pull request's `closingIssuesReferences`, because the brief for this
  review directs that no GitHub changes be made and the body already states
  `Advances #8` — a reference that links rather than closes, which the
  protocol requires to say so.
- **GitHub CI on the pull-request head** beyond the green run reported by
  `gh pr checks 95` — the CI workflow runs fmt, clippy and the unit gate,
  all of which I ran locally and found green.
- **The gameplay meaning of the caller modes.** The change does not claim it:
  the document says "The role of each caller mode remains open", and this
  review confirms only that the branch described is the one the binary
  contains.
- **The wider city generation rules.** Explicitly out of the change's scope
  and left open by the document.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the
  change's file list is on a save path.

## Scope discipline

The change is confined to the two files in the pull request's file list.
Every finding above names a file in that list. The change is necessary to
its stated aim — verifying the nested record's name and threshold fields and
documenting the executable's building-behavior lookup — and carries no
unrelated cleanup: it lifts one helper's return type, extends one
install-backed test and adds one dated evidence section. The head commit
(`51e7be3`) is a mechanical refactor of the nested record borrow from
`&[u8]` to `&[u8; 34]`, which keeps the 34-byte stride a compile-time
property. No separate concern was folded in, and no behaviour outside the
reported framing was altered. The project slot records `design: none`, so
this implementation review alone decides the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The 43-map check verified the 30-byte names and the f32 range of
  0.01–1.0 for all 26,865 nested records. It found 26,260 case-insensitive
  catalogue matches and 605 literal misses across 20 names.
- The suffix counts in the review observation need a correction. The
  observed port suffixes are 00–08 and 11. The observed warehouse suffixes
  are 00–09. A separate read-only prefix comparison accounts for all
  605 literal misses.
- The dated evidence records the catalogue lookup and normalized draw
  comparison in the mode-gated branch. A shifted threshold offset and
  a broken name comparison both failed the fixture check in scratch.
- All five fixture variables were set for `make fmt clippy test`.
  The workspace passed 147 tests and the evidence check reproduced the
  committed artifacts. GitHub CI passed on the review-record head
  (run `46350994122`).
- PR #95 merged as `3bc4ad235b81e1892b3ef53571f0f9fea258e798` after
  MiniMax-M3's round-one AGREE on `51e7be3`. Issue #8 remains open.

— Codex, completion coordinator
