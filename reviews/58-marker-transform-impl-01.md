# Implementation review — #58 marker transform and flag bytes (round 1)

- **Revision covered:** `906382f01d386bfd6ea88346d60837969aae4e9e` (detached local HEAD; identical to the pull request's head).
- **File list checked:** `crates/rt3-kit/src/cities.rs`, `docs/evidence/gmp-cities-v1.md`.
  Obtained from the pull request's file list (`gh pr view 125 --repo diegoami/rt3engine --json headRefOid,files` — `headRefOid` is `906382f01d386bfd6ea88346d60837969aae4e9e`, two files) and confirmed independently with the local diff from the merge base `e9564f9a1e1f6b7928e53e27dee410434bd89b94` (`git diff --name-only e9564f9a1e1f6b7928e53e27dee410434bd89b94..HEAD` → the same two files). The pull request list and the local diff agree; the change is `+53/−3` across those two files.
- **Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`).
- **Mode:** OpenCode.
- **Round:** 1 of this change's own implementation stage. No earlier review of this revision exists.

**Scope of verification.** The candidate tree was read-only throughout; it is unmodified
(`git status --porcelain` reports only the untracked `.opencode/` agent directory, and
`git diff --stat HEAD` is empty). Every executable claim was checked against the original
game install referenced by the inherited `RT3_HOME`, by disassembly and by a read-only
sweep of the installed map corpus. The focused test assignment
(`cargo test -p rt3-kit cities::tests`, inherited `RT3_HOME`) was run by me: **4 passed,
0 failed**. The workspace gates were run by the coordinator and were not re-run here.

## Findings

### 1. Corrected setter attribution — the first three reads reach the position setter, the next three the rotation setter — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:248-252` claims the six-float reader `0x00455870` sends
its first three reads to `0x00530720` (landing at `+0x1e2/+0x1e6/+0x1ea`) and the next
three to `0x0052e8b0` (landing at `+0x4b/+0x4f/+0x53`). This is the substance of the
correction, and it holds.

The reader's six reads are sequential 4-byte reads whose destinations are computed with
the three argument pushes still on the stack, so each `lea` target is `S + n − 12` where
`S` is the frame base. Resolved in call order the destinations are
`S+0x10`, `S+0x0c`, `S+0x24`, `S+0x1c`, `S+0x18`, `S+0x14`. The position setter is then
invoked with pointers `S+0x10`, `S+0x0c`, `S+0x24` — reads #1, #2, #3 — and the rotation
setter with `S+0x1c`, `S+0x18`, `S+0x14` — reads #4, #5, #6. `0x00530720` stores
`0x14(%esp)`/`0x18(%esp)`/`0x1c(%esp)` at `+0x1e2`/`+0x1e6`/`+0x1ea`; `0x0052e8b0` stores
its three arguments at `+0x4b`/`+0x4f`/`+0x53`. The previous attribution in the
cross-check section had these two triples swapped; the correction is right.

The library was already correct and is unchanged in behaviour: at
`crates/rt3-kit/src/cities.rs:182-190` the first triple becomes `position` and the
second becomes `secondary`, and the same holds at the merge base
(`git show e9564f9:crates/rt3-kit/src/cities.rs`), so no runtime fix was required — the
error was in the evidence document's attribution alone. The PR correctly leaves the
runtime code alone.

### 2. Writer order matches reader order — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:253-255` claims the writer at vtable slot `+0x4c`
(`0x00455930`) calls the position getter `0x0052e720` and then the rotation getter
`0x0052e880`, and writes the two triples in that order. Resolving the writer's stack the
same way, the position floats land at `S+0x4`, `S+0x8`, `S+0xc` and the rotation floats at
`S+0x10`, `S+0x14`, `S+0x18`; the six sequential 4-byte writes target exactly
`S+0x4 … S+0x18`. The writer therefore emits the position triple first and the rotation
triple second, in agreement with the reader. The vtable claim checks out too: the city
vtable at `0x005c9a28` resolves `+0x48` to `0x00455870` and `+0x4c` to `0x00455930`.

### 3. Rotation inference — the second triple is radian rotation input — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:255-264` traces the rotation triple into matrix
construction. Every link in that chain checks out against the executable:

- The transform builder at `0x0052f194` reads `0x4b`/`0x4f`/`0x53` from the object and
  passes them to `0x0056e1a8` before composing with the position and scale matrix.
- `0x0056e1a8` is `jmp *0x625d28`, a dispatch slot. `0x00571493` copies the dispatch
  table from `0x625d70` to `0x625c88` (`rep movsl`, 0x39 dwords); the source entry for
  slot `0x625d28` (offset `0xa0` in the copied block) holds `0x0056f882`. The document's
  wording — that the *copied* table resolves the call — is accurate. The pre-copy on-disk
  value at `0x625d28` is `0x0056e17a`, a dispatcher that re-enters the same slot after
  the copy, which is why the copy is the step that matters.
- `0x0056f882` loads the three angles, calls `0x0056e7e4`, then `0x0056e092`: a
  quaternion build followed by a quaternion-to-matrix conversion. The corresponding
  dispatch slot `0x625cec` resolves through the copied table to `0x0056e7ea`.
- `0x0056e7ea` multiplies each angle by the constant at `0x5c8d48`, whose value is
  exactly `0.5`, and takes `fsincos` of each half-angle — the document's "each angle's
  half-angle sine and cosine" is precise.
- The increment routine at `0x0052e8e0` compares each of the three fields against the
  constant at `0x005c8768`, whose value is `6.2831854820251465` (2π to f32 precision) —
  the document's "full-turn constant (approximately 2π)" is accurate, and it confirms the
  fields are angular.

Radian rotation inputs in disk order is a sound identification, and the document keeps
the rotation **axis order** explicitly open, which is the right boundary: the evidence
establishes that the three values are angles fed to a quaternion builder, but not which
axis each angle denotes.

### 4. The two flag bytes are separate bytes, bits 5 and 6 of object byte `+0x20` — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:265-268` claims the two bytes previously recorded as a
little-endian word are written separately by `0x0052ec50` after the float writer and read
by `0x0052ebd0` after the float reader, carrying bits 5 and 6 of object byte `+0x20` in
that order, with shipped pair `(1, 0)`.

- Reader `0x0052ebd0` reads a byte, shifts it left by 5 and masks with `0x20`, then reads
  a second byte, shifts it left by 6 and masks with `0x40` — bits 5 then 6 of `+0x20`, in
  that order.
- Writer `0x0052ec50` extracts `+0x20` shifted right by 5 and masked to one bit, then
  right by 6 and masked to one bit, and emits each as its own one-byte write.
- Ordering relative to the floats is confirmed at the call sites: the writer writes the
  `0x55f2` tag, calls vtable `+0x4c` (the float writer) and only then calls `0x52ec50`;
  the reader calls vtable `+0x48` (the float reader) and only then calls `0x52ebd0`.
- A read-only sweep of the 43 installed maps confirms the payload bytes at
  `payload+24`/`payload+25` are `(1, 0)` in **all 3,726** marker groups, with no other
  value pair occurring.

The claim that these are two separate bytes rather than one little-endian word is
therefore well founded, and the gameplay meaning of the bits is correctly left open.

### 5. The synthetic regression genuinely detects reversed rotation component order — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:270-272` claims the synthetic reader test checks distinct
nonzero values in disk order. `crates/rt3-kit/src/cities.rs:378` now uses
`rotation = [0.25, 0.5, 0.75]` (previously three zero floats), written after the
position triple at `crates/rt3-kit/src/cities.rs:399` and asserted at
`crates/rt3-kit/src/cities.rs:421`.

I confirmed this on a scratch copy of the tree outside the candidate, mutating only the
reader's assignment to the reversed component order:

- **Old test** (zero rotation values): the reversed-component mutation **passes** — the
  previous fixture could not detect it, because three zeros are invariant under
  reversal.
- **Strengthened test** (distinct nonzero values): the same mutation **fails** with
  `left: [0.75, 0.5, 0.25]`, `right: [0.25, 0.5, 0.75]` — exactly the output the pull
  request reports, and the failure lands on the `secondary` assertion
  (`crates/rt3-kit/src/cities.rs:421`) while the other three tests stay green.

The mutation is therefore load-bearing and the regression is real, not incidental.

### 6. The corpus test still asserts zero rotations across all 3,726 groups — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:271` claims the corpus test checks zero rotations. The
assertion is unchanged at `crates/rt3-kit/src/cities.rs:528`
(`assert_eq!(marker.secondary, [0.0; 3], "{map}")`), and my independent sweep of the 43
installed maps finds the second triple is `(0.0, 0.0, 0.0)` in all 3,726 groups. The
shipped corpus therefore cannot distinguish the two component orders, which is precisely
why the synthetic fixture had to change — the document presents this correctly.

### 7. The superseded attribution is retained as historical record with a pointer, matching the document's own convention — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:113-114` adds a pointer above the cross-check section
noting that the 2026-12-01 correction fixes the setter call attribution, and
`docs/evidence/gmp-cities-v1.md:244-246` states in the correction that the cross-check
assigned the triples to the wrong setters. The cross-check body
(`docs/evidence/gmp-cities-v1.md:116-124`) still carries the old, now-superseded
attribution.

This is the repository's established pattern rather than an oversight: the previous
correction in this same document (`docs/evidence/gmp-cities-v1.md:63-67`, commit
`3491f23`) adds a dated correction section and leaves the superseded open item in place,
and the document header carries a forward pointer to the correction
(`docs/evidence/gmp-cities-v1.md:5-8`). The anchor `#marker-transform-and-flag-bytes`
resolves to the new heading, and the correction links back to
`#city-coordinate-cross-check`, so the document is navigable in both directions and never
presents the superseded attribution as current. A reader who stops inside the cross-check
section sees the pointer immediately above the affected sentences. I record this only to
note that it was examined; I do not consider it a defect.

### 8. Claims are correctly narrowed to what the evidence supports — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:270-274` keeps the library member and the JSON key as
`secondary` (confirmed at `crates/rt3-kit/src/cities.rs:142` and
`crates/rt3ctl/src/map_cmd.rs:82`), and leaves coordinate calibration, the rotation axis
order, and the gameplay meaning of the flag bits open. The pull request's stated scope
matches. Nothing in the change asserts an axis order, a flag meaning, or a calibration
that the evidence does not establish, and the code change is confined to a doc comment
(`crates/rt3-kit/src/cities.rs:141`) and the test fixture — no public API or key rename,
which keeps the change as proposed.

### 9. Every address named in the reproduction block resolves — **verified, non-blocking**

The reproduction block at `docs/evidence/gmp-cities-v1.md:276-284` lists
`0x455870`, `0x52ebd0` and `0x52f194` with their ranges. All three fall in mapped
sections of the original executable and the ranges are the ones I disassembled; the
quoted `cargo test -p rt3-kit cities::tests` command is the one I ran, and it passes.

## Summary

The change does what it claims. The corrected setter attribution — first three reads to
the position setter, next three to the rotation setter — is the crux, and I verified it
by resolving the reader's and writer's stack layouts against the original executable
rather than by accepting the description; the reader and the writer agree with each other
and with the document. The rotation inference holds end to end (dispatch-table copy
resolving to `0x0056f882`, half-angle `fsincos` at `0x0056e7ea`, 2π wrap constant at
`0x005c8768`), and the two flag bytes are genuinely separate bits 5 and 6 of object byte
`+0x20`, with the shipped pair `(1, 0)` in all 3,726 groups. The synthetic regression is
load-bearing: the reversed-component mutation fails on the strengthened fixture and
passes on the old one. The claims are narrowed to the established evidence, the library
and JSON names are unchanged, and the focused test suite passes with the inherited
`RT3_HOME` (4 passed, 0 failed).

No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The dated correction traces the position and rotation triples through
  the executable. It records the two serialized flag bytes and the
  shipped pair `(1, 0)`. The library member and JSON key are
  `secondary`.
- The old synthetic fixture passed with the first and third rotation
  values reversed. The strengthened fixture failed with that mutation
  and passed with the original reader.
- Format, Clippy, all 173 tests, and the evidence checks passed with all
  five fixtures set. The evidence check used the temporary installation
  copy with its original directory name and matched the committed artifacts.
- [MiniMax's round-one AGREE](https://github.com/diegoami/rt3engine/pull/125#issuecomment-7321454019) covered
  `906382f01d386bfd6ea88346d60837969aae4e9e`. The posted verdict matched
  the signed file byte for byte before this note. [CI](https://github.com/diegoami/rt3engine/actions/runs/46718294938) and
  GitGuardian passed on the review-record head `34e0cb9`. PR #125
  merged as `e02e8058e6858cf5893fa597a4dcf233d5d82ba5`. Issue #58 remains open.

— Codex, completion coordinator
