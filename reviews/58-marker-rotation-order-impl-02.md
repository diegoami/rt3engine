# Implementation review — city marker rotation axis and application order (round 2)

**Revision covered:** `042ebf7d77906bc8fffdc585a7f1cddf633c752e` ("Pin city marker rotation block to its stored byte offsets (#58)"), the local detached HEAD and the remote head of `diegoami/rt3engine` PR #127, verified identical with `gh pr view 127 --repo diegoami/rt3engine --json headRefOid,files` (returned `headRefOid` `042ebf7d77906bc8fffdc585a7f1cddf633c752e`).

**Files checked:** obtained from the pull request's file list and cross-checked against `git diff --name-only 37186d7951e5713af6717674da3d2f61b291ad5c..HEAD`; both lists agree, three files:

- `crates/rt3-kit/src/cities.rs` (modified, +2/-1)
- `docs/evidence/gmp-cities-v1.md` (modified, +64/-2)
- `reviews/58-marker-rotation-order-impl-01.md` (added, +78/-0) — the preserved round-one record, confirmed byte-identical to the copy written outside the working tree and unedited since `6075991`.

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`). **Mode:** OpenCode, round 2 of this implementation stage.

**Method.** The clarification in the diff from `6075991` was checked against the shipped executable under the inherited `RT3_HOME`, by disassembly only — no emulator boot and no original bytes in this record. The converter at `0x56e098` was re-executed instruction-by-instruction from the disassembled text with an independent x87 stack model, and the two stores named in the brief were read directly from the instruction stream rather than taken on trust. The builder at `0x56e7ea` was re-executed as in round one. The focused check `cargo test -p rt3-kit reads_grouped_city_markers_and_rejects_bad_frames` passes in the candidate tree (`1 passed; 0 failed`). The candidate tree was left unmodified; nothing was posted or merged.

---

## Findings

### 1. blocking (round one, finding 3) — resolved: the mixed-angle comparison now names the measured matrix

Round one recorded that the executable's block differs from `Rz * Rx * Ry` by up to 1.393631 and that the change's own "0.119" figure reproduces only against transposed products.

The new section fixes the root cause. `docs/evidence/gmp-cities-v1.md:351-359` now states that the converter writes the block "with element `M[i,j]` at byte offset `16*i + 4*j`", that the block is read by rows and applied as `v' = v * M`, and that "Each `R` uses the row-vector direction shown in the single-axis table below". With the element offsets pinned, the direction of each elementary matrix is no longer implicit.

Re-derived with the offset convention applied to the executable's own stores, the stored block for the mixed angles `(0.3, -0.6, 0.8)` is

```
row 0 (offsets +0x00, +0x04, +0x08):  +0.455316  +0.685317  +0.568356
row 1 (offsets +0x10, +0x14, +0x18):  -0.708314  +0.665589  -0.235121
row 2 (offsets +0x20, +0x24, +0x28):  -0.539424  -0.295520  +0.788473
```

which is exactly the block printed in the change at `docs/evidence/gmp-cities-v1.md:374-376`, entry for entry to better than 1e-6. Compared against products of the explicit elementary **row** matrices (each the transpose of the corresponding active column matrix), the stored block equals `Rz * Rx * Ry` to **0.00000000**, and the smallest gap among the other five orders is **0.11970038** against `Rz * Ry * Rx`. Both figures now agree with the prose: "within `10⁻⁶` of `Rz * Rx * Ry` entry by entry" and "differs by at least 0.119 in one entry". The remaining five gaps are 0.17496555, 0.44101153, 0.47902397 and 0.53064082 for the other orders. Resolved.

### 2. blocking (round one, finding 4) — resolved: the single-axis table's direction is correct under the stated convention

Round one recorded that the table's rotated direction was reversed. The cause was the row/column reading of the block, not the table: with `M[i,j]` pinned to byte offset `16*i + 4*j` and the block applied as `v' = v * M`, the table is right in all three rows.

Checked against the executable's own stored block, one saved input at `π/2` and the others at zero:

| slot | axis | basis held fixed | executable's result | change's table |
| --- | --- | --- | --- | --- |
| First | X | `+X` → `+X` ✓ | `+Y → +Z` ✓ | `+X`, `+Y → +Z` |
| Second | Y | `+Y` → `+Y` ✓ | `+Z → +X` ✓ | `+Y`, `+Z → +X` |
| Third | Z | `+Z` → `+Z` ✓ | `+X → +Y` ✓ | `+Z`, `+X → +Y` |

The brief's specific check — that the row vector applying the stored `+4` element gives `+X → +Y` for the third slot — was run directly. For the third slot the stored block is

```
[+0.000000, +1.000000, +0.000000]
[-1.000000, +0.000000, +0.000000]
[+0.000000, +0.000000, +1.000000]
```

so `M[0,1]` at byte offset **+4** is **+1.000000** and `M[1,0]` at byte offset **+16** is **−1.000000**. Applying `v' = v * M` to `+X` gives `+Y`, and `+Z` is held fixed. The table's third row is confirmed, and the offsets the change names are the ones that carry it.

### 3. non-blocking — the two stores named in the brief are confirmed, with the sign and the stack contents checked

`0x0056e108` and `0x0056e11d` were read from the instruction stream and their inputs traced.

- `0x0056e106 fadd st,2` / `0x0056e108 fstp DWORD PTR [eax+0x4]`: `0x0056e103 fld DWORD PTR [ebp-0x4]` pushes `2*qx*qy*qz`, and `st(2)` at that moment holds `2*qz*qw`. The addition therefore yields `2*qx*qy + 2*qz*qw`, stored at byte offset **+4**.
- `0x0056e11b fsub st,2` / `0x0056e11d fstp DWORD PTR [eax+0x10]`: `0x0056e118 fld DWORD PTR [ebp-0x4]` again pushes `2*qx*qy*qz`, `st(2)` again holds `2*qz*qw`, and the subtraction yields `2*qx*qy - 2*qz*qw`, stored at byte offset **+16**.

Both formulas in `docs/evidence/gmp-cities-v1.md:353-355` are therefore exactly right, including the sign of the operation at each store.

For `q = (0, 0, sqrt(0.5), sqrt(0.5))` — the positive quarter turn about Z — the re-execution gives **+1.00000000 at offset +4** and **−1.00000000 at offset +16**, against `2*qx*qy + 2*qz*qw = +1` and `2*qx*qy - 2*qz*qw = -1`. This matches the change's "approximately `+1` and `-1`" and the brief's native-harness figures of +0.99999994 and −0.99999994 (the difference is 80-bit intermediate rounding in the harness, which evaluates the same arithmetic on the CPU rather than in a model). The claim that "the two offsets distinguish the stored block from its transpose" holds: `M[0,1]` and `M[1,0]` differ in sign and magnitude (+0.68531645 against −0.70831428 at the mixed angles), and the transpose would place them the other way round.

### 4. non-blocking — the rest of the section is unchanged and remains correct

The loaded-slot, setter-bit, reordered-argument, axis-assignment and `qY * qX * qZ` findings of round one were re-checked against the new revision's unchanged text and still hold: reader `0x455870` passes the last three floats in disk order to `0x52e8b0`, which assigns them to `+0x4b`, `+0x4f`, `+0x53` and clears bit 7 of object byte `+0x20`, selecting the angle branch at `0x52f192`; that branch passes `(+0x4f, +0x4b, +0x53)` after the output matrix pointer; the builder's arguments are saved slots 2, 1, 3, so slots 1, 2, 3 are the X, Y and Z angles; and the builder's product is `qY * qX * qZ` exactly. The clarification is confined to the convention, and it does not disturb any of these.

The statement at `docs/evidence/gmp-cities-v1.md:336-339` that the block "applies the Z rotation first, then X, then Y" also holds in the stated row-vector reading: multiplying a row vector by `Rz * Rx * Ry` applies `Rz` first, then `Rx`, then `Ry`, which was verified by composing the three steps and comparing with the single product (agreement to 1.1e-16).

### 5. non-blocking — the source change is a doc comment, and the library surface is unchanged

The only source change is the doc comment at `crates/rt3-kit/src/cities.rs:143`, now "The scalar rotation block applies Z, X, then Y when used as a row-vector transform." It restates the convention the section pins down, and unlike the round-one wording it no longer asserts a sense the executable contradicts. No behaviour, signature or data path changes; `cargo test -p rt3-kit reads_grouped_city_markers_and_rejects_bad_frames` passes.

### 6. non-blocking — open items correctly left open

The change still records that the 3,726 shipped markers all carry zero angles, so the nonzero examples remain synthetic, and it still leaves the original editor interactions open. Both remain accurate: with every shipped marker at zero rotation, no shipped marker can discriminate between the candidate orders, and the synthetic examples are what pin the convention down.

---

## Summary

Both blocking findings of round one are resolved, and they resolve for the same underlying reason: the change now pins the block's element offsets — `M[i,j]` at byte offset `16*i + 4*j` — and states the row-vector reading, so the direction of each elementary matrix is determined rather than assumed. With that convention the executable's stored block equals `Rz * Rx * Ry` to 0.00000000 and the other five orders differ by at least 0.11970038, and the single-axis table is correct in all three rows, including the third slot's `+X → +Y` carried by the element at byte offset +4. The two stores named in the brief were checked directly and yield `2*qx*qy + 2*qz*qw` at +4 and `2*qx*qy - 2*qz*qw` at +16, as the change states.

No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- Saved marker angles are about X, Y, and Z in disk order. The
  scalar matrix applies Z, X, then Y to row vectors. Single-angle
  checks establish the axes and a mixed-angle check distinguishes
  all six multiplication orders.
- The clarification following round one records the original
  matrix stores at offsets `+4` and `+16`. The native x87
  check and MiniMax's independent trace agree on their signs.
- Format, Clippy, 173 tests, and the evidence checks passed on
  the clarified revision with all five fixtures set. The local
  fixture test profile used optimization level 1.
- [MiniMax's round-two AGREE](https://github.com/diegoami/rt3engine/pull/127#issuecomment-7326652853) covered
  `042ebf7d77906bc8fffdc585a7f1cddf633c752e`. Both verdicts were
  posted verbatim. [CI](https://github.com/diegoami/rt3engine/actions/runs/46751757178) and GitGuardian passed on
  the review-record head `ea88f8f`. PR #127 merged as
  `00f354ba7bd975b3d8f8c7b89dd98c742fe2e4ec`. Issue #58 remains open for editor correlation.

— Codex, completion coordinator
