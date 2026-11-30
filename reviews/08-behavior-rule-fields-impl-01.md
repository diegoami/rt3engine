# Review — Cargo fields in behavior rules (issue #8, PR #99)

- **Revision reviewed:** `6bedbbd6525e5505cdac1344f05f4210f4972a10` — the head
  of pull request #99, branch `re/8-behavior-rule-fields`.
- **Target proof.** `gh pr view 99 --repo diegoami/rt3engine --json
  headRefOid,files` reported head
  `6bedbbd6525e5505cdac1344f05f4210f4972a10` and two files. The local
  detached `HEAD` is that same commit (`git rev-parse HEAD` →
  `6bedbbd6525e5505cdac1344f05f4210f4972a10`). `git merge-base HEAD
  origin/main` gave `e9e90448208c4484da872920953f978250b6435c`, and
  `git diff --name-only e9e9044..6bedbbd` printed exactly those same two
  files (`crates/rt3-kit/src/map.rs` +174 −13, `docs/evidence/gmp-format-v1.md`
  +59 −3 — the pull request's file list). The revision held equals the named
  target and the file list equals the change's file list, so this is the
  right tree and not a wrong target.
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

Everything below was reproduced against the real files, the real executable
and the read-only installation behind `RT3_HOME`. The reviewed tree was never
edited (a scratch copy carried the mutation experiments; `git status
--porcelain` in the reviewed tree shows only the pre-existing untracked
`.opencode/`, and `git diff 6bedbbd` is empty). The installation was read only.

### The focused test, on the reviewed revision

`cargo test -p rt3-kit checks_behavior_rules_in_maps_and_catalogue`, with the
installation behind `RT3_HOME` (the GOG installation described in
`docs/environment.md`):

```text
test map::tests::checks_behavior_rules_in_maps_and_catalogue ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.45s
```

`make fmt`, `make clippy` and `make test` are green locally (74 `rt3-kit`
tests and every other crate). No oracle or emulator boot was involved, so no
capture lock was taken.

The reviewed executable is the documented one: `RT3.exe` is 2,330,624 bytes
with SHA-256 `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`,
matching `docs/environment.md:27-31`.

### The corpus figures, re-derived independently

I re-measured both corpora with my own reader — my own copy of the framing
rules, not the candidate's helpers — against the installed assets:

| Claim in `docs/evidence/gmp-format-v1.md` | Independent result |
|---|---|
| 617 selected scenario rules | 617 |
| 99 standalone `.bca` rules | 99 |
| 188-byte records in both corpora | 188 (`55 + count × 188 + 169` closes on every `.bca` file) |
| 43 maps | 43 (all carry the `0x32c8`/`0x32c9` frame) |
| 67 standalone `.bca` files | 67 |
| 41 cargo types | 41 |
| map kind 0 with 0, 1, 2 inputs = 202, 88, 0 | 202, 88, 0 |
| map kind 1 with 1 input = 327 | 327 |
| map kind-1 field at `+8` empty | 327/327 empty |
| standalone kind 0 with 0, 1, 2 inputs = 20, 38, 6 | 20, 38, 6 |
| standalone kind 1 with 1 input = 35 | 35 |
| standalone kind-1 field at `+8` NUL-terminated braced text | 35/35 braced, ASCII |
| map kind-0 output quantities 1.0–26.0 | 1.0 – 26.0 |
| map input quantities 1.0–36.0 | 1.0 – 36.0 |
| standalone kind-0 output quantities 0.06–3.0 | 0.06 – 3.0 |
| standalone input quantities 0.01–6.0 | 0.01 – 6.0 |
| both corpora store zero at `+4` for kind 1 | kind-1 `+4` is 0.0 in every record of both corpora |
| 705 named map references | 705 |
| 149 named standalone references, all holding zero | 149, every stored index 0 |
| scenario index = one-based position in the catalogue sorted case-insensitively | 705/705 |
| the `.cty` files' stored indices represent a different ordering | 39 of the 41 cargo types differ from the sorted position (only `alcohol` and `aluminum` coincide) |

The last row matters: the sorted-position rule is not a restatement of the
`.cty` stored index, so the scenario index assertion is a real constraint and
not a tautology.

The record arithmetic closes with no slack: `48 + 5 × 28 = 188`, the record
length exactly, so "five 28-byte positions" at `+48` fills the record.

### The loader and the field offsets, in `RT3.exe`

Every address and every offset in the document's new *Cargo fields in behavior
rules* section was checked against the executable with `objdump`.

**1 — The standalone loader reads the full record.** At `0x004121f3` there is
`call 0x531150`, preceded by `push 0xbc` (`0x004121ea`) — 188 bytes, the
record length — with the record count read at `mov 0x33(%esi),%eax`
(`0x004121b3`), the `.bca` header's count. The document's "reads the full
record at `0x004121f3`" is exact.

**2 — Kind, output name and output index.** `cmp DWORD PTR [eax],0x0` at
`0x004121fe` tests the kind at record `+0`; `jne 0x412242` skips the output
lookup for kind 1, so "For kind 0 it looks up the output name" is the
control flow as written. `add eax,0x8` (`0x00412209`) puts the output name at
record `+8`; `call 0x41e9f0` (`0x0041220d`) performs the lookup;
`mov %eax,0x1c(%ebx,%edx,1)` (`0x00412215`) writes the returned index at
`+0x1c` = **+28**. The document's range `0x00412209..0x00412215` brackets
exactly the offset arithmetic and the store.

**3 — Input count, input base, stride and input index.** `mov 0x2c(%ebx,%edx,1),%eax`
(`0x00412245`) reads the input count at `+0x2c` = **+44**.
`lea 0x30(%edi,%eax,1),%ecx` (`0x0041225a`) takes the input name at
`+0x30` = **+48**; `mov %eax,0x44(%edi,%edx,1)` (`0x0041226d`) writes the
input index at `+0x44` = **+48 + 20**; `add edi,0x1c` (`0x004122a8`) advances
the **28-byte stride**; `jl 0x412257` (`0x004122b1`) closes the loop. The
document's `0x00412245..0x004122b1` is exact.

**4 — The lookup compares names, case-insensitively.** `0x0041e9f0` walks the
catalogue with `call 0x518380` (element) and `call 0x518140` (element's name),
takes the name at `add eax,0x4` (`0x0041ea16`) and compares it through
`call 0x5a57cf` (`0x0041ea1b`). `0x5a57cf` compares byte by byte through
`call 0x5a5838`, a locale-aware case folding, so "compares names in the cargo
catalogue" and the case-insensitive match are as documented. All 41 cargo
names and all 38 distinct rule-referenced names are pure ASCII, so the
reader's `to_ascii_lowercase` (`crates/rt3-kit/src/map.rs:287` and `:358`) is a
correct model of the loader's comparison for this corpus.

**5 — The input quantity is an f32.** At `0x00412700` the code reads
`mov %ecx,(%eax)` (`0x00412700`) and `fld DWORD PTR [eax+0x4]`
(`0x00412702`), with `lea 0x44(%esi),%eax` (`0x004126f2`) and
`add eax,0x1c` (`0x00412713`). `0x44` = 68 = input `+20`, so the f32 at
`+4` from there is input `+24` — the quantity — read as a 32-bit float, with
the 28-byte stride. "The path at `0x00412700` loads the input quantity as
f32" is exact.

**6 — The kind-0 path without inputs.** `cmp DWORD PTR [esi],0x0`
(`0x004126e0`) / `je 0x412724` (`0x004126e6`) enters the kind-0 branch;
`test %eax,%eax` (`0x00412724`) / `jle 0x4127d9` (`0x00412726`) is the
no-inputs case; and `fld DWORD PTR [esi+0x4]` (`0x004127dc`) loads the
**output quantity at record `+4`**. "The kind-0 path without inputs loads
the output quantity at `0x004127dc`" is exact.

Every offset in the document's table is therefore anchored in the binary, not
merely observed in the data.

### The mutations, reproduced

The pull-request body claims that "reading the output-name field four bytes
later in a scratch copy" fails. I made that change in a scratch copy and got
the intended failure:

```text
thread 'map::tests::checks_behavior_rules_in_maps_and_catalogue' panicked at crates/rt3-kit/src/map.rs:288:51:
installed cargo name: 0
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.15s
```

The message and the count match the pull-request body's quoted output.

The other documented offsets are pinned independently, which the body does not
claim but which the shared evidence does rely on. Each mutation, in a scratch
copy, fails on its own:

| Mutation | Failure |
|---|---|
| input index read at input `+24` instead of `+20` | `assertion left == right failed: stored cargo index`, left `1084227584`, right `17` |
| input base `+48` → `+52` | `installed cargo name: 24` |
| input stride 28 → 32 | `installed cargo name: 18` |
| input count read at `+48` instead of `+44` | `rule kind and input count` |
| kind read at `+4` instead of `+0` | `rule kind and input count` |
| quantity read at `+8` instead of `+4` | `output amount` |
| `.bca` record base `+55` → `+56` | `rule kind and input count` |

So every offset in the document's table — the kind, the quantity, the output
name, the output index, the input count, the input base, the input stride, the
input index, the input quantity and the `.bca` record base — is independently
load-bearing, and a wrong reading of any one of them fails.

### What a passing check would have caught

Had the output name been read from anywhere but `+8`, or the output index from
anywhere but `+28`, the scenario index assertion would have failed. Had the
input count, input base or stride been wrong, the input-name lookup or the
index assertion would have failed. Had the kind been misread, the kind-1
branches would have been taken on kind-0 records and vice versa. Had the
quantity offset been wrong, the range assertion would have failed. Had the
quantity ranges been mis-stated, the range assertion would have failed. Had
the kind/input histograms been mis-stated, the equality at
`crates/rt3-kit/src/map.rs:391` and `:415` would have failed. Had the
corpus counts (43 maps, 67 `.bca` files, 41 cargo types) been mis-stated,
the equality assertions would have failed. And because the asserted histograms
fully determine the reference counts — 290 scenario outputs + 88 + 327 inputs
= 705, and 64 standalone outputs + 38 + 12 + 35 inputs = 149 — the document's
705 and 149 are pinned by the histogram, not merely restated.

## Findings

No blocking finding remains, and no non-blocking finding is recorded either.
The change does what it claims, its claims are backed by the binary and by the
installation, and its check is discriminating.

Two points of scope are noted for the record rather than as findings:

- The document's dated section is correctly scoped. The earlier
  "The rule fields, label use, meaning of the float and activation of slots
  in gameplay remain open" sentence is narrowed, not deleted
  (`docs/evidence/gmp-format-v1.md:89-92`), to what the new section actually
  measures, and the new section keeps the genuinely open items open —
  "Quantity units, text execution, rule activation and the remaining fields
  are open" (`docs/evidence/gmp-format-v1.md:147-149`). The dated
  "Follow-up dated 2026-11-30" heading and the implementer's signature
  follow the document's existing convention for dated sections.
- The document's internal anchor resolves: the link
  `[dated cargo-fields section](#cargo-fields-in-behavior-rules)` at
  `docs/evidence/gmp-format-v1.md:91` matches the heading
  `## Cargo fields in behavior rules` at `:100`.

The change is confined to the two files in the pull request's file list.
Every finding above names a file in that list. It adds one install-backed
test to an existing module and one dated evidence section; it introduces no
unrelated cleanup and folds in no separate concern. The project slot records
`design: none`, so this implementation review alone decides the change.

## Not checked, and why

- **The full fixture-backed gates and the exact scratch mutation.** The brief
  for this review directs that the full gates are tracked separately by the
  coordinator and need not be repeated here. I ran the unit gate, fmt and
  clippy locally and found them green, and I did reproduce the mutation the
  pull-request body quotes, plus the seven further offset mutations above.
- **The pull request's body protocol.** The body was read and is consistent
  with the diff (what was built; the done-when; the check output; the scope).
  The body says "Advances #8", a link rather than a close, as the protocol
  requires.
- **The gameplay meaning of the rules.** Out of the change's scope and left
  open by the document; this review claims nothing about rule activation,
  quantity units or text execution.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the change's
  file list is on a save path.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The fixture check covered 617 scenario rules and 99 standalone rules.
  It verified their kind/input profiles, cargo references, stored
  indices, quantity ranges and kind-1 field shapes.
- The dated evidence records the field offsets and original executable
  anchors. A four-byte shift of the output-name offset failed the
  fixture check in scratch.
- All five fixture variables were set for `make fmt clippy test`.
  All 148 Rust tests, the evidence check and the install-free regression
  passed.
- The target SHA and paths in the signed review match GitHub. The
  insertion counts printed in the review include deletions. The actual
  numstat is +161/−13 for `crates/rt3-kit/src/map.rs` and +56/−3 for
  `docs/evidence/gmp-format-v1.md`.
- PR #99 merged as `7140a12847a2ad2d2a9a4f51e606319071202510` after
  MiniMax-M3's first-round AGREE on `6bedbbd`. The named workspace
  workflow on the exact review-record head passed before merge
  (run `46395728646`). Issue #8 remains open.

— Codex, completion coordinator
