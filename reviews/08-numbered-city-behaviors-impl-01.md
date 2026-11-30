# Review — Numbered city behavior names (issue #8, PR #96)

- **Revision reviewed:** `4c2d08e9e41de7f24499f9018dfa8847f246a3d5` — the head of
  pull request #96, branch `re/8-numbered-city-behaviors`.
- **Target proof.** `gh pr view 96 --repo diegoami/rt3engine --json
  headRefOid,files` reported head `4c2d08e9e41de7f24499f9018dfa8847f246a3d5`
  and the file list below. The local detached `HEAD` is that same commit
  (`git rev-parse HEAD`), and the local branch `re/8-numbered-city-behaviors`
  and `origin/re/8-numbered-city-behaviors` both point at it.
  `git merge-base origin/main HEAD` gave
  `9a6d6aa93bee6a8a57099176142bbfaa1fbff368`, and
  `git diff --name-only 9a6d6aa..4c2d08e` printed exactly the same two files
  (`cities.rs` +9 −0, `gmp-cities-v1.md` +54 −2 — the pull request's file
  list). The revision held equals the named target and the file list equals
  the change's file list, so this is the right tree and not a wrong target.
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
only the pre-existing untracked `.opencode/`, with `git diff
4c2d08e9e41de7f24499f9018dfa8847f246a3d5` empty). The installation behind
`RT3_HOME` was read only.

### The fixture check, on the reviewed revision

`cargo test -p rt3-kit reads_all_shipped_city_marker_streams`, with the
read-only installation behind `RT3_HOME`:

```text
test cities::tests::reads_all_shipped_city_marker_streams ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 45.35s
```

`cargo test --workspace` is green (73 `rt3-kit` tests and every other crate),
`cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets
-- -D warnings` are clean, and `sh tools/evidence.sh check` reports no
artifact drift. GitHub CI on the pull-request head is green (the `check` job,
which runs fmt, clippy and the unit gate).

### The corpus figures, re-derived independently

I re-implemented the marker walk from scratch — my own copy of the framing
rules, not the candidate's reader — and read the `.bca` headers through the
public `rt3-kit` API, against the 43 shipped `.gmp` maps:

| Claim in `docs/evidence/gmp-cities-v1.md` | Independent result |
|---|---|
| 3,726 marker groups | 3,726 |
| 26,865 nested records | 26,865 |
| 26,260 records match a `.bca` header name | 26,260 |
| the other 605 | 605 |
| 20 distinct unmatched names | 20 |
| Port: 269 records, suffixes 00–08 and 11 | 269; `port00`–`port08`, `port11` |
| Warehouse: 336 records, suffixes 00–09 | 336; `warehouse00`–`warehouse09` |

The per-family counts of 269 and 336 sum to the 605 literal misses, and the
distinct-name set contains **no** name outside the two numbered families.
Every figure in the document's new table is reproduced, and the candidate's
expected set is exactly the measured set.

### The three executable paths, checked address by address

Every address in the document's new *Numbered behavior names* section was
checked against `RT3.exe` with `objdump`, and the load-bearing routine was
also read in full.

**1 — Temp-buffer classification (`0x004120b0`, prefix branches
`0x00412448..0x004124ca`).** The branches put the base name into the stack
buffer at `0x20(%esp)`: `mov %ecx,0x20(%esp)` at `0x412475` and
`mov %ecx,0x20(%esp)` at `0x4124a5`. The loader then uses that buffer to
search the table at `0x005ed338` — `mov $0x5ed338,%edi` at `0x4124ca`, the
loop stepping `add $0x24,%edi` (`0x4124e4`) to the limit `0x5edca4`
(`0x4124e8`), 67 entries of stride `0x24` — and stores the resulting
classification index at behavior `+0x798`: `mov %ebx,0x798(%esi)` at
`0x4124fe`, with `movl $0xffffffff,0x798(%esi)` initialising it at
`0x412453`. `%ebx` is the table counter (`inc %ebx` at `0x4124e7`), so the
stored value is the index of the matched classification, exactly as the
document says. The document's "the stored name at behavior `+4` remains the
lookup key" holds: the format target is `lea 0x4(%ebp),%ecx` (`0x412f55`),
and `BuildingBehavior::parse` reads the same 30-byte field at `+4`
(`typed.rs:248`, `fixed_name(&d[4..34])`).

**2 — Runtime numbered-entry formatting (`0x00412d70`).** The document's
claims each hold:

- *Returns early when `0x006cec78` is null* — `mov 0x6cec78,%eax`
  (`0x412d70`), `test %eax,%eax` (`0x412d78`), `je 0x412f9f` (`0x412d7d`).
- *Outer loop has two passes* — `mov 0x1c(%esp),%eax` / `inc %eax` /
  `cmp $0x2,%eax` / `jl 0x412d90` at `0x412f8a`–`0x412f96`.
- *Each pass iterates 12 slots with stride `0x4e1` and limit `0x3a8c`* —
  `add $0x4e1,%esi` (`0x412f6f`) and `cmp $0x3a8c,%esi` (`0x412f76`); and
  `0x3a8c / 0x4e1` is exactly 12.
- *Finds or allocates a behavior entry and formats its name at `+4`* — the
  find path (`0x412e05`–`0x412e1f`, `0x10(%esp)` holding the matched index)
  and the allocate path (`0x412e28`–`0x412e3a`, the vtable's `+0x4` call
  returning a fresh index stored at `0x14(%esp)`), then
  `lea 0x4(%ebp),%ecx` (`0x412f55`).
- *At `0x00412f3b` the `+0xba` flag selects `Warehouse%02d`
  (`0x005c93d8`) or `Port%02d` (`0x005c93e8`)* — `mov 0xba(%ebp),%al`
  (`0x412f3b`), `mov $0x5c93e8,%eax` (`0x412f43`), `mov $0x5c93d8,%eax`
  (`0x412f4a`); the two strings read out of `.rdata` at `0x5c93d8` and
  `0x5c93e8` are `Warehouse%02d` and `Port%02d`.
- *The format call is at `0x00412f59`* — `call 0x5a19c4` (`0x412f59`), with
  the format string, the destination at `+4` and the index pushed in that
  order.

The index that reaches `%02d` is read from `0x14(%esp)` at `0x412f4f`. That
slot is reset to zero at the head of each pass (`xor %eax,%eax` /
`mov %eax,0x14(%esp)` at `0x412d90`–`0x412d92`) and incremented once per
outer iteration (`inc %edi` / `mov %edi,0x14(%esp)` at `0x412f75`–
`0x412f7c`), so the generated suffixes run 00–11 within a pass. The
document's "the executable's generated name range of 00–11 for each family" is
therefore supported by the code, not merely by the observed corpus.

**3 — Full-name lookup (`0x00412b70` / `0x00412af0`).** The document's
claims hold:

- *The city routine calls `0x00412b70`* — `call 0x412af0` at `0x412b7a`,
  inside `0x412b70`, with the name pushed as the argument.
- *Its inner lookup `0x00412af0` compares the full name case-insensitively
  against behavior `+4` at `0x00412b34`* — the entry pointer is taken with
  `lea 0x4(%eax),%edi` (`0x412b13`), so `edi` is the name at `+4`; the
  query's first byte is folded by `0x51d660` (`0x412b1c`) and the record's
  first byte by the same helper (`0x412b25`), and the two folded bytes are
  compared (`cmp %bl,%al` / `jne 0x412b40` at `0x412b2a`–`0x412b2c`); the
  full-string comparison is `call 0x5a57cf` at `0x412b34`. `0x51d660` is
  the ASCII case-fold (`cmp $0x61` / `cmp $0x7a` / `sub $0x20` at
  `0x51d664`–`0x51d670`), and `0x5a57cf` is a whole-string comparison
  (it iterates both strings character by character through the trait
  routine at `0x5a5838`), so the comparison is over the *full* name and is
  case-insensitive — matching the document's wording, and matching the
  fixture test's own `to_ascii_lowercase()` comparison.

The directory-loader call site is also as documented: `0x00412fb0` loops the
`.bca` files (the loader call at `0x41304b`), then calls `0x00412d70` at
`0x00413068` — `mov %esi,%ecx` (`0x413066`), `call 0x412d70` (`0x413068`) —
and then `0x00412ab0` at `0x41306f`. The document's "the directory loader
`0x00412fb0` calls `0x00412d70` at `0x00413068`" is exact.

All four reproduce commands in the document's *Reproduce the follow-up* block
run as written and disassemble the intended ranges.

### The mutation, reproduced

The document claims that "a scratch copy with a single changed suffix fails
even though the totals still match". I made that change in a scratch copy
(`port11` → `port10`) and got the intended failure:

```text
test cities::tests::reads_all_shipped_city_marker_streams ... FAILED
panicked at crates/rt3-kit/src/cities.rs:425:9:
distinct unmatched names must match the measured numbered-name set
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 72 filtered out; finished in 29.92s
```

Instrumenting the counts in the same scratch copy showed the 605 unmatched
records and the 20 distinct names still matching, with the failure coming
from the set equality alone — which is exactly the document's claim, and
confirms the new assertion is load-bearing rather than resting on the
pre-existing totals. The assertion is a full set equality (`unmatched_names
== numbered_names`, `cities.rs:425`), so it catches a wrong suffix, a
missing name and an extra name alike; the expected set is the measured set
exactly.

### What a passing check would have caught

Had the unmatched-name set been wrong in any of the twenty entries, the set
equality would have failed as shown above. Had the prefix or suffix of a
family been misread from the binary, the recorded family split (269 / 336)
would not have reproduced. Had the `+0xba` flag been misattributed, the
`Warehouse%02d` / `Port%02d` selection would not have matched the two
strings actually in `.rdata` at `0x5c93d8` and `0x5c93e8`. Had the lookup
compared a prefix rather than the full name, the disassembly at `0x412b34`
would have shown a bounded compare rather than the whole-string
`0x5a57cf` call. Had the comparison lost its case folding, the two
`0x51d660` calls at `0x412b1c` and `0x412b25` would be missing. Had the
generator's range been other than 00–11, the per-pass reset at `0x412d90`
and the per-iteration increment at `0x412f75` would not produce it.

## Findings

No blocking finding remains, and no non-blocking finding is recorded either.
The change does what it claims, its claims are backed by the binary, and its
check is discriminating.

Two points of scope are noted for the record rather than as findings:

- The document's statement that "the 605 literal misses fall into the numbered
  families below" is exact: my independent walk found no unmatched name
  outside `port00`–`port11` and `warehouse00`–`warehouse09`, so the 605
  partition cleanly into 269 and 336 with no residual.
- The document keeps "Scenario-specific slot population and the gameplay of
  the individual caller modes remain open", and the pull request's scope
  paragraph says the same. This review confirms only that the branch
  described is the one the binary contains; it does not claim the caller's
  gameplay meaning, and the open list still carries it.

The previously recorded observation from the round-one review of pull request
#95 — that the observed port suffixes are 00–08 and 11, and the warehouse
suffixes 00–09 — is confirmed here and is now the documented, checked
result rather than an observation.

## Not checked, and why

- **The pull request's body protocol.** The body was read and is consistent
  with the diff (what was built; the done-when; the check output; the
  scope). `closingIssuesReferences` is empty, which is consistent with the
  body's `Advances #8` — a link rather than a close, as the protocol
  requires.
- **The full fixture-backed gate and CI on the pull-request head.** The
  brief for this review directs that the full gates and the intentional
  suffix mutation are tracked independently and need not be repeated here;
  I ran the unit gate, fmt, clippy and the evidence check locally and found
  them green, and the `check` CI job on the head is green.
- **Scenario-specific slot population and the gameplay of the individual
  caller modes.** Out of the change's scope and left open by the document.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the
  change's file list is on a save path.
- **`tools/evidence.sh`'s handling of the optional fixture variables.** With
  `RT3_TRACK_SAVE` unset the script aborts under `set -u` at line 221. I
  confirmed on the merge-base tree that this reproduces identically there, so
  it is pre-existing and not introduced by this change; it is recorded here
  only so it is not mistaken for a gate failure of this pull request.

## Scope discipline

The change is confined to the two files in the pull request's file list.
Every finding above names a file in that list. The change is necessary to
its stated aim — pinning the exact set of numbered names among the city's
605 literal catalogue misses, and documenting the loader's classification,
generation and lookup paths — and carries no unrelated cleanup: it extends
one install-backed test with a set equality over the measured names and adds
one dated evidence section, replacing the earlier "remain open" sentence with
a cross-reference to it. The document's internal anchor links were checked
and all four resolve to existing headings. No separate concern was folded in.
The project slot records `design: none`, so this implementation review alone
decides the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The 43-map corpus matched the exact 20 distinct names among the 605
  literal misses. The observed port suffixes were 00–08 and 11, and the
  warehouse suffixes were 00–09.
- Changing one suffix in a scratch map failed the membership assertion
  with counts intact. Swapping 11 for 10 in the exact candidate's expected
  set also failed in scratch.
- The dated city evidence records the loader's classification buffer, the
  conditional formatting of numbered behavior names, and the full-name
  lookup used by the city routine.
- All 147 tests and the evidence check passed with the five fixture
  variables set. GitHub CI passed on the review-record head (run
  `46355826044`).
- PR #96 merged as `e45070e5fadea3bc490ab6cf99700b4f53c6b894` after
  MiniMax-M3's first-round AGREE on `4c2d08e`. Issue #8 remains open.

— Codex, completion coordinator
