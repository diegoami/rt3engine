# Implementation review — city marker rotation axis and application order (round 1)

**Revision covered:** `f834259d27687d7e0b3145183910cea510d65b3e` ("Identify city marker rotation axis and application order (#58)"), the local detached HEAD and the remote head of `diegoami/rt3engine` PR #127, verified identical with `gh pr view 127 --repo diegoami/rt3engine --json headRefOid,files` (returned `headRefOid` `f834259d27687d7e0b3145183910cea510d65b3e`).

**Files checked:** obtained from the pull request's file list and cross-checked against `git diff --name-only 37186d7951e5713af6717674da3d2f61b291ad5c..HEAD`; both lists agree, two files:

- `crates/rt3-kit/src/cities.rs` (modified, +2/-1)
- `docs/evidence/gmp-cities-v1.md` (modified, +48/-2)

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`). **Mode:** OpenCode, round 1 of this implementation stage.

**Method.** Every claim was re-derived from the shipped executable under the inherited `RT3_HOME`, by disassembly only — no emulator boot, no byte dump of the original into this record. The three x87 code paths (quaternion builder, quaternion→matrix converter, and the transform consumer) were re-executed instruction-by-instruction from the disassembled text, and the results were compared against the change's stated numbers. The focused library check `cargo test -p rt3-kit reads_grouped_city_markers_and_rejects_bad_frames` was run in the candidate tree and passes (`1 passed; 0 failed`). The candidate tree was left unmodified.

---

## Findings

### 1. non-blocking — the loaded-slot, setter-bit and reordered-argument claims are confirmed

Evidence, from the executable:

- Reader `0x455870` performs six float reads whose destination slots resolve (after the three argument pushes that precede each `lea`) to reads 1–3 → position setter `0x530720`, and reads 4, 5, 6 → rotation setter `0x52e8b0`. The three rotation arguments are pushed in the order `eax`(`[esp+0x14]`), `ecx`(`[esp+0x18]`), `edx`(`[esp+0x1c]`), i.e. `+0x4b` ← read 4, `+0x4f` ← read 5, `+0x53` ← read 6 — the last three floats in **disk order**. This matches `cities.rs:191`, `secondary: [a, b, c]`.
- Setter `0x52e8b0`: `mov al,[ecx+0x20]` / `and al,0x7d` clears bit 7 of object byte `+0x20`; `0x52f192` is `js 0x52f1b7`, so a cleared bit 7 falls through to the angle branch at `0x52f194`. Both statements in the change hold.
- `0x52f194..0x52f1a5` pushes `+0x53`, then `+0x4b`, then `+0x4f`, then the output matrix pointer, so the argument order after the pointer is `(+0x4f, +0x4b, +0x53)` exactly as stated.
- The constant at `0x5c8d48` is `0.5`, confirming the half-angle claim.

### 2. non-blocking — the axis assignment and the `qY * qX * qZ` product are confirmed

Re-executing the builder at `0x56e7ea` instruction-by-instruction, its arguments are the fields in the order `(+0x4f, +0x4b, +0x53)`, i.e. saved slot 2, saved slot 1, saved slot 3. Setting one slot to `π/2` in turn and the others to zero yields a quaternion that fixes `+X`, `+Y` and `+Z` respectively for slots 1, 2 and 3. The axis assignment **slot 1 = X, slot 2 = Y, slot 3 = Z** is therefore correct, and the change's statement that the angles are "about X, Y and Z respectively" holds.

For the mixed case `(0.3, -0.6, 0.8)` the builder produces, in X, Y, Z, W order, `(0.01770532, -0.32473051, 0.40852399, 0.85284510)`, matching the change's stated `(0.01770533, -0.32473052, 0.40852401, 0.85284513)` to 3e-8. That tuple equals the Hamilton product `qY * qX * qZ` to 0.00000000, confirming the change's `qY * qX * qZ` claim exactly.

### 3. blocking — the mixed-angle comparison names the wrong matrix

`docs/evidence/gmp-cities-v1.md:363` — "gives a 3×3 rotation block within `10⁻⁶` of `Rz * Rx * Ry` entry by entry".

Re-executing the converter at `0x56e098` over the builder's quaternion gives the block the executable actually writes:

```
[+0.455316, -0.708314, -0.539424]
[+0.685316, +0.665589, -0.295520]
[+0.568356, -0.235121, +0.788473]
```

Against `Rz * Rx * Ry` built from standard right-handed `Rx/Ry/Rz` this differs by up to **1.393631**, not within 10⁻⁶. The block equals the **transpose** of `Rz * Rx * Ry` to 1.1e-16. The change's own second figure betrays the transposition: "Each of the other five multiplication orders differs by at least 0.119 in one entry" reproduces only when every candidate is transposed — the smallest gap is 0.119700 against the transpose of `Rz * Ry * Rx`, whereas against the untransposed products the smallest gap is 1.277376. The measurement was taken against transposed products; the sentence states it against untransposed ones. The sentence must say what was measured — e.g. "the transpose of `Rz * Rx * Ry`", or the products must be re-derived in the orientation the sentence uses.

### 4. blocking — the single-axis table has the rotation sense reversed

`docs/evidence/gmp-cities-v1.md:356-358` — the table claims, for one input set to `π/2` and the others zero: First slot, `+X` fixed and `+Y → +Z`; Second slot, `+Y` fixed and `+Z → +X`; Third slot, `+Z` fixed and `+X → +Y`.

The transform consumer at `0x56d3d3` computes `result[i] = Σ_k edx[k]·ecx[4k+i]`, i.e. a **row** vector times the stored row-major matrix — the game applies the stored block as `v' = v·M`. Under that convention the executable's own block gives:

| slot | axis | basis held fixed | the executable's actual result | the table claims |
| --- | --- | --- | --- | --- |
| First | X | `+X` ✓ | `+Y → −Z` | `+Y → +Z` |
| Second | Y | `+Y` ✓ | `+Z → −X` | `+Z → +X` |
| Third | Z | `+Z` ✓ | `+X → −Y` | `+X → +Y` |

The "basis vector held fixed" column is right, and so is the axis assignment, but the rotated direction is the opposite of the table in all three rows. The table reproduces `Rz * Rx * Ry` as a row-vector product with the opposite rotation sense from the one the executable implements; `qY * qX * qZ` and the table cannot both describe the executable's stored block as it is actually applied. The table must be corrected to the executable's sense, and the `Rz * Rx * Ry` sentence at `docs/evidence/gmp-cities-v1.md:336-337` and the doc-comment at `crates/rt3-kit/src/cities.rs:143` re-checked against it, since both currently restate the same reversed sense.

### 5. non-blocking — the change is a documentation change and its library surface is unaffected

The only source change is a doc comment (`crates/rt3-kit/src/cities.rs:142-143`); no behaviour, signature or data path changes. `cargo test -p rt3-kit reads_grouped_city_markers_and_rejects_bad_frames` passes in the candidate tree. The doc comment's two statements restate the same reversed sense as finding 4, so they move together with it.

### 6. non-blocking — open items correctly left open

The change keeps "the original editor interactions" open and notes that the 3,726 shipped markers all have zero angles, so the nonzero examples are synthetic. Both are consistent with the evidence: the shipped corpus carries zero rotation angles, so no shipped marker can discriminate between the candidate orders. The doc correctly does not overstate.

---

## Summary

The change's mechanical claims — loaded slots, setter bit, reordered arguments, the axis assignment, the `qY * qX * qZ` Hamilton product and the mixed-angle quaternion value — are all confirmed against the executable, and the focused library check passes.

Two blocking findings remain, both in the prose of the new section: the mixed-angle comparison at `docs/evidence/gmp-cities-v1.md:363` names `Rz * Rx * Ry` where the executable's block is its transpose (and the change's own "0.119" figure only reproduces against transposed products), and the single-axis table at `docs/evidence/gmp-cities-v1.md:356-358` states the opposite rotation sense from the one the executable implements in the game's own row-vector convention. The doc comment at `crates/rt3-kit/src/cities.rs:143` repeats the same reversed sense and must be corrected with them.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK
