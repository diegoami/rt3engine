# Review — Cargo availability cutoffs and rule bounds (issue #8, PR #100)

- **Revision reviewed:** `ac4c984530703178f81da80ef6c49e4fc2b8900f` — the head
  of pull request #100, branch `re/8-cargo-availability-bounds`.
- **Target proof.** `gh pr view 100 --repo diegoami/rt3engine --json
  headRefOid,files` reported head
  `ac4c984530703178f81da80ef6c49e4fc2b8900f` and four files. The local
  detached `HEAD` is that same commit (`git rev-parse HEAD` →
  `ac4c984530703178f81da80ef6c49e4fc2b8900f`). `git merge-base HEAD
  origin/main` gave `b37dadaa0e41731c09f4c8d1781e280688f0b9a0`, and
  `git diff --name-only b37dada..ac4c984` printed exactly those same four
  files, in the same order as the pull request's file list. The revision
  held equals the named target and the file list equals the change's file
  list, so this is the right tree and not a wrong target.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base (`+28/−3`, `+26/−2`, `+28/−2`, `+28/−0`):
  - `crates/rt3-kit/src/map.rs`
  - `crates/rt3-kit/src/typed.rs`
  - `docs/evidence/gmp-format-v1.md`
  - `docs/evidence/typed-formats-v1.md`
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` for this review through the direct MiniMax
  provider, in place of the configured Luna reviewer. The substitution is
  recorded here as the protocol requires (*Fallback*, `PRINCIPLES.md`); the
  assignment table in `AGENTS.md` is unchanged by this review, because
  amending a harness file is its own change and takes its own review. The
  invariant the table protects still holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family. This is the same substitution recorded for the predecessor review
  of issue #8 (`reviews/08-behavior-rule-fields-impl-01.md`).

## Verification

Everything below was reproduced against the real files, the real executable
and the read-only installation behind `RT3_HOME`. The reviewed tree was never
edited (a scratch copy carried the mutation experiments; `git status
--porcelain` in the reviewed tree shows only the pre-existing untracked
`.opencode/`, and `git diff ac4c984` is empty). The installation was read only.

### The two focused installed tests, on the reviewed revision

With the installation behind `RT3_HOME` (the GOG installation described in
`docs/environment.md`):

```text
$ cargo test -p rt3-kit parses_every_shipped_typed_file
test typed::tests::parses_every_shipped_typed_file ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 73 filtered out; finished in 2.25s

$ cargo test -p rt3-kit checks_behavior_rules_in_maps_and_catalogue
test map::tests::checks_behavior_rules_in_maps_and_catalogue ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.39s
```

`cargo build --workspace`, `cargo clippy --workspace --all-targets` and
`cargo test --workspace` are green (74 `rt3-kit` tests and every other
crate). `make evidence-check` is green as well; the optional save fixtures
are unset here and self-skip, as `docs/environment.md:19-20` describes, and
the change touches no generated evidence artifact. No oracle or emulator
boot was involved, so no capture lock was taken.

The reviewed executable is the documented one: `RT3.exe` is 2,330,624 bytes
with SHA-256 `accb099b0d8ebac8b50c539a1cc91a863bc9ae399ae70da382ff1c22301e38a2`,
matching `docs/environment.md:27-31`.

### The cargo cutoff distribution, re-derived independently

I re-measured the 41 installed `.cty` files with my own reader — my own
framing, not the candidate's `CargoType::parse` — reading the u32 at file
`+33` directly:

| Claim in `docs/evidence/typed-formats-v1.md` and `crates/rt3-kit/src/typed.rs:695-716` | Independent result |
|---|---|
| 41 installed cargo files | 41 |
| the cutoff histogram: 1800×22, 1848×3, 1856×1, 1860×1, 1880×3, 1890×1, 1900×3, 1905×2, 1910×2, 1935×1, 1950×1, 1990×1 | identical, all twelve pairs |
| observed range **1800–1990** | 1800–1990 |
| 12 distinct cutoffs | 12 |
| every `.cty` record is 62 bytes with version 1002 | 62 bytes, version 1002, in all 41 |

The asserted histogram in `crates/rt3-kit/src/typed.rs:695-716` is therefore
exactly the installed distribution — not a restatement of a subset.

A note on the correction this change makes. The pre-existing summary line
`docs/evidence/typed-formats-v1.md:28` reported "icon 0x708..0x776", and the
layout block at `:22` declared the field `u32 icon`. The *same* u32 at file
`+33` is what this change measures: `0x708` = 1800 and `0x7c6` = 1990 are
the same bytes read in hex and in decimal. The old line's upper bound
`0x776` = 1910 was genuinely wrong — 3 of the 41 cargo files exceed it
(`0x78f`, `0x79e`, `0x7c6`). So the new section at
`docs/evidence/typed-formats-v1.md:30-36` corrects both the label and the
upper bound, exactly as it claims.

### The rule bounds, re-derived independently

I re-measured both rule corpora with my own reader — my own copy of the
framing rules, not the candidate's helpers — against the installed assets:

| Claim in `docs/evidence/gmp-format-v1.md` | Independent result |
|---|---|
| 617 selected scenario rules | 617 |
| all scenario rules hold the pair **1800–9999** | 617 of 617, no other pair present |
| 99 standalone `.bca` rules | 99 |
| 12 distinct standalone pairs | 12 |
| 85 standalone rules use 1800–9999 | 85 |
| standalone lower bounds span 1800–1950 | 1800–1950 |
| standalone upper bounds span 1876–9999 | 1876–9999 |
| the exact pair histogram: (1800,1876)×3, (1800,1910)×2, (1800,1950)×1, (1800,1955)×1, (1800,9999)×85, (1856,1928)×1, (1856,1935)×1, (1905,9999)×1, (1910,9999)×1, (1935,9999)×1, (1945,9999)×1, (1950,9999)×1 | identical |
| 43 maps, 67 `.bca` files | 43, 67 |
| the bounds live at rule `+32/+34` (`0x20/0x22`) | confirmed in the executable, below |

The asserted histogram at `crates/rt3-kit/src/map.rs:423-440` is exactly the
installed distribution, and the scenario assertion at
`crates/rt3-kit/src/map.rs:390` is exact for all 617 rules, not a sample.

### The `RT3.exe` offset chain, checked in the binary

Every address and every offset in the two new evidence sections was checked
against the executable with `objdump`.

**1 — The scenario bounds predicate.** The document's range
`0x00412585..0x00412597` is exact, and it brackets precisely the documented
comparison:

```text
00412585:  0f b7 42 0d        movzwl 0xd(%edx),%eax   ; scenario word at object +0x0d
00412589:  0f bf 79 20        movswl 0x20(%ecx),%edi  ; lower bound at +0x20 (= +32)
0041258d:  3b c7              cmp    %edi,%eax
0041258f:  7c 29              jl     0x125ba           ; reject below the lower bound
00412591:  0f bf 79 22        movswl 0x22(%ecx),%edi  ; upper bound at +0x22 (= +34)
00412595:  3b c7              cmp    %edi,%eax
00412597:  7f 21              jg     0x125ba           ; reject above the upper bound
```

The document's four claims all hold: the scenario word is at object `+0x0d`;
the bounds are little-endian i16 at rule `+32/+34` (`0x20/0x22`);
values below the lower bound and above the upper bound are rejected; and
**the endpoints are inclusive** — the rejections are `jl` and `jg`, not
`jle`/`jge`. The candidate's reader uses `i16::from_le_bytes` at
`crates/rt3-kit/src/map.rs:342-343`, matching `movswl` exactly.

**2 — The standalone loader raises the lower bound.** The document's
`0x0041222f` (output branch) and `0x0041228c` (input loop) are exact, and
both read the cargo object at `+0x21` and raise the lower bound:

```text
0041222f:  8b 40 21           mov    0x21(%eax),%eax   ; cargo object +0x21 (the cutoff)
00412232:  8d 54 0b 20        lea    0x20(%ebx,%ecx,1),%edx   ; lower-bound field +0x20
00412236:  0f bf 0a           movswl (%edx),%ecx
00412239:  3b c8              cmp    %eax,%ecx
0041223b:  7e 02              jle    0x1223f           ; keep the larger
0041223d:  8b c1              mov    %ecx,%eax
0041223f:  66 89 02           mov    %ax,(%edx)         ; store the raised lower bound

0041228c:  8b 40 21           mov    0x21(%eax),%eax   ; cargo object +0x21 again
00412287:  0f bf 54 0b 20     movswl 0x20(%ebx,%ecx,1),%edx
00412291:  8d 4c 0b 20        lea    0x20(%ebx,%ecx,1),%ecx
00412295:  7e 02              jle    0x12299
00412297:  8b c2              mov    %edx,%eax
00412299:  66 89 01           mov    %ax,(%ecx)
```

Both sites take `max(existing lower bound, cargo cutoff)` and write it back
to the lower-bound field at `+0x20`, which is the behaviour the document
describes as "raises the lower bound when a named cargo's availability
cutoff is greater". This is also why the document states the measurements
are "of the file fields before runtime adjustment" — the file holds
1800–9999 for every scenario rule, but the loader raises the lower bound at
runtime to the named cargo's cutoff.

**3 — The cutoff predicate.** `0x0041e220` is exact, and the flag selection
is as documented:

```text
0041e220:  8b 41 56           mov    0x56(%ecx),%eax
0041e22c:  8b 90 38 6c 04 00  mov    0x46c38(%eax),%edx   ; the flag at scenario +0x46c38
0041e232:  85 d2              test   %edx,%edx
0041e234:  74 0c              je     0x1e242
0041e236:  0f b7 40 05        movzwl 0x5(%eax),%eax    ; scenario +0x05 (flag set)
0041e23a:  3b 41 21           cmp    0x21(%ecx),%eax    ; against cargo object +0x21
0041e23d:  7d 0f              jge    0x1e24e            ; accept
0041e23f:  33 c0              xor    %eax,%eax          ; else reject
0041e242:  0f b7 50 0d        movzwl 0xd(%eax),%edx    ; scenario +0x0d (flag clear)
0041e246:  3b 51 21           cmp    0x21(%ecx),%edx    ; against cargo object +0x21
0041e249:  7d 03              jge    0x1e24e            ; accept
```

The comparison is against cargo object `+0x21`, the scenario word is `+0x05`
or `+0x0d` as selected by the flag at scenario `+0x46c38`, and the rejection
is `jge` to the accept path — so **values below the cutoff are rejected**,
as the document states.

**4 — The caller and the calendar conversion.** `0x0046b92e` is exact:

```text
0046b92e:  8d 48 0d           lea    0xd(%eax),%ecx     ; scenario +0x0d
0046b931:  e8 8a 1a 0b 00     call   0x11d3c0           ; the calendar conversion
```

and `0x0051d3c0` multiplies the first u16 by 12 before incorporating the
month, exactly as documented:

```text
0051d3c0:  0f b7 01           movzwl (%ecx),%eax       ; the first u16 (the year)
0051d3c3:  0f b6 51 02        movzbl 0x2(%ecx),%edx    ; the month
0051d3c7:  8d 04 40           lea    (%eax,%eax,2),%eax ; eax = 3 × year
0051d3ca:  8d 04 82           lea    (%edx,%eax,4),%eax ; eax = 3 × year + 4 × month
0051d3cd:  0f b6 51 04        movzbl 0x4(%ecx),%edx    ; the day
0051d3d1:  6b c0 1c           imul   $0x1c,%eax,%eax    ; × 28
```

The year is scaled by 3 × 4 = **12** before the month is folded in, which is
the multiplication the document claims.

**5 — "Both scenario words contain 1829 in the two control saves."** I
checked this against the two control fixtures the repository records
(`docs/evidence/gmc-save-v1.md:55-68`, `docs/evidence/controlled-save-diff-v1.md:11-18`).
At the scenario object base both saves carry the same bytes:

```text
rt3engine-bi-18290101-202.gms:  base+0x05 u16 = 1829   base+0x0d u16 = 1829
rt3c-bi-1829-02.gms:            base+0x05 u16 = 1829   base+0x0d u16 = 1829
```

with the surrounding bytes identical in both files
(`c8 32 00 00 cd 25 07 01 01 01 00 00 01 25 07 01 01 01 00 00`), i.e. year
1829, month 1, day 1 at both words. The claim holds in both control saves.

**6 — The cargo-database chain.** The document's
`0x005c9980` → `0x00518900` insertion slot is confirmed in the file: the
table at VA `0x5c9980` (`.rdata`, file offset `0x1c9980`) begins with the
u32 `0x00518900`, followed by `0x00518a30`, then the cargo names
`"Clothing"`, `"Cheese"`, `"Meat"` — so `0x518900` is the vtable entry the
insertion slot resolves to, and the names that follow are the cargo
catalogue this database holds. The `.cty` loader's read and pass are also
exact: at `0x0041f08a` the loader reads a 4-byte word
(`lea 0x69(%esp),%ecx` with `push 4` immediately before the read call at
`0x0041f091`), and at `0x0041f15b..0x0041f162` it prepares the record
(`lea 0x3c(%esp),%eax`) and passes it to the virtual insertion
(`call *0x4(%edx)` at `0x0041f162`).

The one link I did not close to the byte is the intermediate copy: the
document says "The copy at `0x00518961` carries the word to cargo object
`+0x21`", and `0x518961` is indeed a `rep movsl` block copy inside the
collection insertion, but the `+0x21` write into the cargo object is not a
separate 16-bit store anywhere in `.text` — I searched for every `mov %ax,
[reg+0x21]` encoding and found none, which is consistent with the value
arriving as part of a copied record rather than an individual field store.
The *consumers* of `+0x21` are nevertheless directly confirmed above, at
`0x0041e220` and at `0x0041222f`/`0x0041228c`, and the value those
consumers compare is exactly the cutoff word measured from the files. I
therefore treat this one sentence as corroborated by its endpoints rather
than independently proven in its middle step, and note it below as a
non-blocking observation.

### The mutations, reproduced

The pull-request body claims that "shifting the cargo read to byte 34" and
"shifting the lower rule bound to the upper-bound field" each fail their
check. I made both changes in a scratch copy and got the intended failures:

```text
# cargo read shifted to byte 34
thread 'typed::tests::parses_every_shipped_typed_file' panicked at crates/rt3-kit/src/typed.rs:699:9:
assertion `left == right` failed: cargo availability cutoffs
  left: {1090519047: 1, 1107296263: 10, ...}
 right: {1800: 22, 1848: 3, 1856: 1, 1860: 1, 1880: 3, 1890: 1, 1900: 3, 1905: 2, 1910: 2, 1935: 1, 1950: 1, 1990: 1}
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.20s

# lower rule bound shifted to the upper-bound field
thread 'map::tests::checks_behavior_rules_in_maps_and_catalogue' panicked at crates/rt3-kit/src/map.rs:390:25:
assertion `left == right` failed: Alternate USA.gmp: scenario rule bounds
  left: (9999, 9999)
 right: (1800, 9999)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.16s
```

Both messages and both counts match the pull-request body's quoted output.
The scratch copy was removed afterwards.

### What a passing check would have caught

Had the cutoff been read from any byte other than `+33`, the histogram
assertion would have failed — the byte-34 mutation shows that. Had any
single cutoff value been mis-stated, the exact histogram equality at
`crates/rt3-kit/src/typed.rs:695` would have failed, and because the
histogram sums to 41 and covers all twelve distinct values, the document's
"1800–1990" range is pinned by the histogram rather than merely restated.
Had the rule-bounds offset been wrong, the scenario assertion at
`crates/rt3-kit/src/map.rs:390` would have failed — the mutation shows
that. Had any standalone pair or count been mis-stated, the histogram
equality at `crates/rt3-kit/src/map.rs:423` would have failed; because the
histogram sums to 99 and lists all twelve distinct pairs, the document's
"12 distinct pairs", "85 rules using 1800–9999", "lower bounds span
1800–1950" and "upper bounds span 1876–9999" are all pinned by it. Had the
scenario count been mis-stated, the equality at
`crates/rt3-kit/src/map.rs:396` would have failed.

## Findings

No blocking finding remains. One non-blocking finding is recorded.

**1 — non-blocking: the summary line and layout block still carry the
superseded label and the superseded upper bound.**
`docs/evidence/typed-formats-v1.md:22` still declares the field
`u32 icon;` in the `CargoTypes` layout block, and `:28` still reads
"category 0..11, icon 0x708..0x776, index 1..42 (file order)" — the
label and the upper bound that the new section at `:32-36` says it
corrects. The new section is placed immediately below, in the same
`### CargoTypes/*.cty` section, so a reader meets the correction
directly after the stale claim, and the section states plainly that it
"corrects the label and the earlier reported upper bound". The old
upper bound `0x776` = 1910 is also not merely a naming difference: 3 of
the 41 shipped cargo files exceed it, so the earlier line is factually
wrong rather than merely differently labelled. Amending `:22` and `:28`
in place, or adding a pointer from them to the new section, would remove
the residue. I record it as non-blocking because the change's own text
claims the correction explicitly and places it adjacent to the claim it
corrects, and because the value, its range and its semantics are all
correctly stated in the section that the record's reader is directed to;
this is a presentation residue in the same document, not a defect in the
measurement, the code or the check. It is within the change's stated aim
(the label and the upper bound) and is recorded so the owner can decide
whether to fold the edit into this change or file it as its own.

Two points of scope are noted for the record rather than as findings:

- The document's dated section is correctly scoped, and the genuinely open
  items stay open. The new `## Behavior rule bounds` section
  (`docs/evidence/gmp-format-v1.md:152-176`) keeps "The other predicates
  and their gameplay effects remain open" (`:174`), the earlier
  "Quantity units, text execution and the remaining fields are open"
  (`:147`) is narrowed rather than deleted, and the flag's gameplay
  meaning is left open in the typed record
  (`docs/evidence/typed-formats-v1.md:48`). The claim is a measurement
  claim, not a gameplay claim, and it is stated as one.
- The two documents' internal anchors resolve: `[rule-bounds
  follow-up](#behavior-rule-bounds)` (`docs/evidence/gmp-format-v1.md:148`)
  matches the heading `## Behavior rule bounds` (`:152`);
  `[availability cutoff](typed-formats-v1.md#cargo-availability-cutoff)`
  (`docs/evidence/gmp-format-v1.md:161`) matches `#### Cargo availability
  cutoff` (`docs/evidence/typed-formats-v1.md:30`); and `[rule bounds]
  (gmp-format-v1.md#behavior-rule-bounds)`
  (`docs/evidence/typed-formats-v1.md:51`) matches the same heading.
- The public field keeps its historical name. `CargoType::icon` is
  retained (`crates/rt3-kit/src/typed.rs:96`) and only its doc comment
  changes, so no consumer outside this repository breaks; the two test
  fixtures that construct `CargoType { icon: 0, .. }`
  (`crates/engine/tests/session.rs:26`, `crates/engine/tests/economy.rs:19`
  and `:70`) still compile, as the green workspace build and test run
  confirm.

The change is confined to the four files in the pull request's file list.
Every finding above names a file in that list. It adds one install-backed
assertion to each of two existing tests and two dated evidence sections; it
introduces no unrelated cleanup and folds in no separate concern. The
project slot records `design: none`, so this implementation review alone
decides the change.

## Not checked, and why

- **The full fixture-backed gates and GitHub CI.** The brief for this review
  directs that the full gates are tracked separately by the coordinator and
  need not be repeated here. I ran `cargo build --workspace`,
  `cargo clippy --workspace --all-targets`, `cargo test --workspace` and
  `make evidence-check` locally and found them green, and I reproduced both
  scratch reds the pull-request body quotes, independently of the
  coordinator's tracking.
- **The pull request's body protocol.** The body was read and is consistent
  with the diff (what was built; the done-when; the check output; the
  scope). The body says "Advances #8", a link rather than a close, as the
  protocol requires. Its two unchecked done-when boxes are the full
  fixture-backed gates and CI, which the coordinator tracks separately, and
  this review's own green.
- **The gameplay meaning of the cutoff, the flag at scenario `+0x46c38`, and
  the other rule predicates.** Out of the change's scope and left open by
  the documents; this review claims nothing about them.
- **The `.cty` records' `icon` field beyond the cutoff word** — the
  `price`, `factor`, `category`, `car_type` and `index` semantics are
  untouched by this diff.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: no file in the change's
  file list is on a save path. The two control saves were read only, to
  check the recorded 1829 date words.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The cargo fixture check verified all 41 cutoff words and the
  1800–1990 range. Shifting the read by one byte failed the check.
- All 617 scenario rules use bounds 1800–9999. The fixture check
  pinned all 12 pairs across the 99 standalone rules, and failed on
  a shifted lower-bound read.
- The dated evidence records the cargo cutoff comparison, the
  standalone loader adjustment, and the rule's inclusive bounds.
  The dated cutoff correction supersedes the older layout summary
  identified in the review's non-blocking note.
- All 148 Rust tests, the evidence check and the install-free
  regression passed with all five fixture variables set.
- PR #100 merged as `1fb0359a50cfe806628e660da0e6a810387449e2` after
  first-round MiniMax-M3 AGREE on `ac4c984`. The named workspace
  workflow on the exact review-record commit passed before merge
  (run `46421022407`). Issue #8 remains open.

— Codex, completion coordinator
