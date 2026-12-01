# Implementation review — #58 city marker position calibration (round 1)

- **Revision covered:** `a3020af9052556362c1b2bffb358cc501878fe10` — the head of
  pull request #126, `Calibrate city marker positions against the terrain grid (#58)`,
  base `main`.
- **File list checked:** `crates/rt3-kit/src/cities.rs`, `docs/evidence/gmp-cities-v1.md`.
- **How the target was shown.**
  `gh pr view 126 --repo diegoami/rt3engine --json headRefOid,files` returned
  `headRefOid` `a3020af9052556362c1b2bffb358cc501878fe10` and exactly those two
  files (`crates/rt3-kit/src/cities.rs`, +37/−1; `docs/evidence/gmp-cities-v1.md`,
  +45/−1). The local worktree is a detached checkout at the same commit —
  `git rev-parse HEAD` printed `a3020af9052556362c1b2bffb358cc501878fe10` and
  `git symbolic-ref -q HEAD` printed nothing — and
  `git diff --name-only ccbae76479cab1ae21f9a30f641a66f86a924c22..HEAD` printed the
  same two files (stat: 82 insertions, 2 deletions across the two files). The
  revision held equals the named target and the file list equals the change's
  file list, so this is the right tree and not a wrong target.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of this change's own
  implementation stage; no earlier review of this revision exists.
- **Reviewer substitution (owner-directed).** `AGENTS.md` and `CLAUDE.md` name
  `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` for this review, replacing the configured Luna
  reviewer before its verdict. The substitution is recorded here as the protocol
  requires (*Fallback*), and it preserves the invariant that matters: the
  reviewing model family (minimax) is different from the implementing model
  family (`zai-coding-plan/glm-5.3`).

**Scope of verification.** The candidate tree was read-only throughout; it is
unmodified (`git status --porcelain` reports only the untracked `.opencode/`
agent directory, and `git diff --stat HEAD` is empty). Every executable claim was
checked against the original game install referenced by the inherited
`RT3_HOME`, by disassembly and by a read-only sweep of the installed map corpus.
The focused test assignment (`cargo test -p rt3-kit
reads_all_shipped_city_marker_streams`, inherited `RT3_HOME`,
`CARGO_PROFILE_TEST_OPT_LEVEL=1`) was run by me: **1 passed, 0 failed** (83
filtered out). The whole `rt3-kit` crate suite also passes under the inherited
`RT3_HOME` (**84 passed, 0 failed**), and `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` are both clean. The
workspace-wide gate run was the coordinator's assignment and was not re-run here.
The mutation experiments below were run on a scratch copy of the tree outside the
candidate; the candidate checkout was not modified.

## Findings

### 1. The 92-unit pitch is the executable's own constant, not an inference — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:297-303` claims the reciprocal spacing constant at
`0x005dcfe8` is approximately `1 / 92` and the f32 constant at `0x005c8700` is
`92`. Both are exact, not approximate.

Reading the two constants out of the original executable's `.rdata` gives
`0x005c8700` = `92.0` (bytes `0000b842`) and `0x005dcfe8` =
`0.010869565419852734` (bytes `4316323c`). The latter is bit-for-bit
`f32(1 / f32(92.0))` — i.e. the compiler's `1.0f / 92.0f` — and `92 ×` it is
`1.0000000186264515`, the f32 rounding of 1. So the spacing the executable
applies is exactly 92 world units per grid cell, and the "approximately `1 / 92`"
wording in the document is if anything conservative.

The reciprocal is used where the document says. At `0x00530720` the position
setter loads the first saved component from `+0x1e2`, multiplies it by the
constant at `0x005dcfe8`, truncates, and shifts the result right by 4 to derive
a spatial bucket index; the same happens to the third saved component from
`+0x1ea`. The middle component, at `+0x1e6`, is copied through untouched
(`0x530782: mov %ecx,0x1e6(%esi)`) and never takes part in a bucket lookup.

### 2. The middle component is the elevation — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:293` states "The middle component is elevation."
That holds, and it holds in the executable rather than only in the corpus.

At the marker placement site `0x0045ba5c..0x0045baa1` the two horizontal grid
coordinates are multiplied by 92, their ground height is sampled with
`0x00534490`, and the three values are handed to the same setter
`0x00530720` in the order (horizontal, sampled height, horizontal):

```
45ba5c: flds 0x20(%esp)      ; one grid coordinate
45ba60: fmuls 0x5c8700       ; × 92
45ba70: flds 0x1c(%esp)      ; the other grid coordinate
45ba78: fmuls 0x5c8700       ; × 92
45ba8f: call 0x534490        ; height sample
45ba9c: push %edi            ; horizontal
45ba9d: push %ebp            ; sampled height  <- middle argument
45ba9e: push %ebx            ; horizontal
45baa1: call 0x530720        ; the position setter
```

The setter stores its arguments at `+0x1e2` / `+0x1e6` / `+0x1ea` in that order,
and `rt3_kit::cities::read_markers` reads the same three floats as
`position = [x, y, z]` (`crates/rt3-kit/src/cities.rs:183`, `:189`). The height
is therefore the middle saved component and `position[1]` is the elevation.

### 3. Row/column order: `x / 92` is the column and `z / 92` is the row — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:291-293` and `crates/rt3-kit/src/cities.rs:140`
claim `x / 92` is the terrain column and `z / 92` is the row. I resolved this
from the executable rather than from the corpus fit, and the two routes agree.

**From the executable.** The height sampler `0x00534490` receives its two
horizontal values in the order (first pushed by the placement site is the
setter's first argument). It divides both by the reciprocal constant, truncates
each, and clamps the two resulting indices against two different terrain fields:
the index from the first argument is clamped against `0x15d9(%obj)` and the index
from the second against `0x15d5(%obj)`. The coarse-grid writer `0x00553760`
(`0x553810` / `0x553823`) and the reader `0x00553240` (`0x553291` / `0x5532a8`)
both store and load those two fields in the same order, and that order is the
frame's `cols` word followed by its `rows` word — `0x15d9` is **cols** and
`0x15d5` is **rows**. The sampler therefore clamps the *first* horizontal value
against the column count and the *second* against the row count.

At the placement site the sampler and the setter receive the two horizontal
values in the same order, and the setter's first argument becomes the first
saved component (`x`) and its third becomes the third (`z`). Hence `x` is
clamped against cols → **`x` is the column**, and `z` is clamped against rows →
**`z` is the row**. The document's phrasing ("the first horizontal component
selects column, the third position component selects row") is exactly this.

**From the corpus, independently.** I re-implemented the sampler's clamp
semantics as disassembled and ran it over all 3,726 markers:

| assignment | height matches | markers needing a clamp |
|---|---:|---:|
| `x` = column, `z` = row (the claim) | **3,440 / 3,726** | 0 |
| `z` = column, `x` = row | 291 / 3,726 | 523 |

Thirty of the 43 shipped maps have a non-square grid, so the two assignments are
not symmetric, and the wrong one is not merely a worse fit — it pushes 523
markers past the grid edge, which is why the pull request's swapped-axes
mutation fails on the bounds assertion rather than on the height count.

### 4. The terrain sampling diagonal is the (0, 0) to (1, 1) diagonal — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:309-310` claims both triangles of the cell
share the diagonal from corner `(row, col)` to corner `(row + 1, col + 1)`, and
`crates/rt3-kit/src/cities.rs:483` comments "The executable splits each cell
along the (0, 0) to (1, 1) diagonal."

The corner index is `row * (width + 1) + col`, as the document states at
`docs/evidence/gmp-cities-v1.md:305-306`. Resolving `0x00534532..0x0053454a`:
the sampler loads the column count, increments it, multiplies it by the row
index, adds the column index, and scales by 4 into the height array base. That
is `(cols + 1) * row + col` — the same layout `terrain::read_framed` extracts,
whose `cell_off(r, c) = r * (cols + 1) + c` (`crates/rt3-kit/src/terrain.rs:88-90`).
The executable's and the library's corner addressing agree exactly, so the
library's `grid.get(r, c)` is the corner the sampler reads.

The diagonal itself is confirmed two ways. In the executable, both arms of the
triangle branch at `0x00534553` read the shared corner at `index` and the
corner at `index + 1` — i.e. `(row, col)` and `(row, col + 1)` — and select
between the two triangles by comparing the two fractional offsets; the plane
routine `0x00533a30` then interpolates within the chosen triangle. On the
corpus, the two candidate diagonals are not close:

| cell split | height matches | maps fully matching |
|---|---:|---:|
| (0, 0)–(1, 1) diagonal (the claim) | **3,440 / 3,726** | **27** |
| (0, 1)–(1, 0) anti-diagonal | 913 / 3,726 | 0 |

The PR's `grid_height` helper (`crates/rt3-kit/src/cities.rs:483-495`) is the
barycentric interpolation on exactly those two triangles, with the side corner
chosen by `u >= v`; it reproduces the executable's sample to a median absolute
error of 2.7 × 10⁻⁶ across the corpus.

### 5. Every quantitative claim in the document reproduces exactly — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:312-317` claims a read-only check across the 43
installed maps found all 3,726 marker positions inside cells with four available
corners, a finite height at every marker, and 3,440 matches within 0.01
including every marker on 27 maps, with the other 286 differing. My independent
sweep of the same corpus reproduces each figure:

| quantity | document | my sweep |
|---|---:|---:|
| maps | 43 | 43 |
| markers | 3,726 | 3,726 |
| inside a cell with four corners | all | all (0 out of range) |
| corners containing a NaN water sentinel | — | 0 |
| finite sampled height | all | all (0 non-finite) |
| within 0.01 of the saved `y` | 3,440 | 3,440 |
| differing | 286 | 286 |
| maps with every marker matching | 27 | 27 |

The difference distribution is sharply bimodal — 3,440 markers at ≤ 0.01 and
then a long tail (11 in 0.01–1, 64 in 1–10, 109 in 10–100, 102 above 100) —
which is what a correct pitch and axis assignment with a stale saved elevation
on some markers looks like, and it supports the document's instruction to keep
the saved elevation rather than recompute it.

The claim that the corpus test uses `terrain::read_framed` for the same bounds
and match totals (`docs/evidence/gmp-cities-v1.md:319-321`) is accurate:
`crates/rt3-kit/src/cities.rs:535` reads the grid with `terrain::read_framed`,
`:552-557` asserts the bounds, and `:559` the finite sample.

### 6. The scoped fixture test is load-bearing on every axis it claims to pin — **verified, non-blocking**

The pull request's "Check output" block claims that swapping the horizontal
components fails the bounds check and that changing the pitch to 96 fails the
elevation comparison. I reproduced both on a scratch copy of the tree outside
the candidate, mutating only the test's own arithmetic, and the results match
the pull request's quoted output:

| mutation | outcome |
|---|---|
| swap the axes (`(row, col) = (x/92, z/92)`) | FAILED at `cities.rs:552` — the bounds assertion ("city slot N outside terrain grid") |
| pitch 96 | FAILED at `cities.rs:581` — `left: 347, right: 3440` |
| anti-diagonal cell split | FAILED at `cities.rs:581` — `left: 913, right: 3440` |
| elevation taken from the first component instead of the middle | FAILED at `cities.rs:581` — `left: 0, right: 3440` |

The fourth mutation is not in the pull request's block, but it is the one that
pins the "middle component is elevation" claim, and it fails too. The regression
is therefore load-bearing on the pitch, on the axis order, on the diagonal and
on the elevation component, and it is not incidental.

The test's bounds assertion is also correct on its own terms.
`terrain::read_framed` rejects any frame with `rows` or `cols` below
`MIN_GRID_CELLS` (`crates/rt3-kit/src/terrain.rs:414`), so `grid.rows - 1`
cannot underflow; and a cell with four available corners requires
`row <= rows - 2`, which is exactly what
`(0.0..(grid.rows - 1) as f64).contains(&row)` enforces.

### 7. The new doc section is accurate, and its links resolve — **verified, non-blocking**

The section `## Position on the terrain grid`
(`docs/evidence/gmp-cities-v1.md:289-330`) states the triple is `[x, y, z]`,
that fractional column is `x / 92` and fractional row is `z / 92` "measured from
the first stored corner", that the middle component is elevation, and that
"these are stored grid coordinates". Every one of those statements is what the
executable does: the sampler indexes the stored corner grid from its first
corner, and the setter's saved values are the stored grid coordinates
multiplied by 92, not world-space positions.

The anchor `#position-on-the-terrain-grid` added at
`docs/evidence/gmp-cities-v1.md:274-275` resolves to the new heading, and every
relative link in the document resolves — I resolved all seven in-document
anchors and the one sibling-document link (`gmp-terrain-v1.md`) mechanically.
The forward reference to "the minimap orientation comparison ... in the terrain
evidence" is accurate: `docs/evidence/gmp-terrain-v1.md:252-268` records exactly
that comparison, including its three-map scope and its explicit caveat that it
is "corroboration on these three maps, not a general acceptance threshold or a
row-order claim for maps not compared".

The reproduction block's two `objdump` ranges and the `cargo test` command are
the ones I ran, and both ranges bracket the instructions they claim
(`0x45ba5c..0x45baa1` covers the two ×92 multiplications, the height-sample call
and the setter call with the height in the middle; `0x534532..0x53454a` covers
the column-count increment, the row multiply, the column add and the array base
load).

### 8. The superseded "axis calibration remains open" line is left in place without a pointer — **verified, non-blocking**

`docs/evidence/gmp-cities-v1.md:121-122` still reads "Axis calibration,
population, and the remaining marker fields remain open", and the cross-check
section above it carries a pointer to the marker-transform correction but not to
the new position-calibration section. A reader who stops in that section will
read a statement this pull request has now closed.

This is the repository's established pattern rather than an oversight: the
previous correction in this same document
(`docs/evidence/gmp-cities-v1.md:63-67`, commit `3491f23`) adds a dated
correction section and leaves the superseded open item in place, and the pull
request does add a forward pointer from the marker-transform section to the new
one (`docs/evidence/gmp-cities-v1.md:274-275`). I record it only to note that it
was examined; I do not consider it a defect, and adding a pointer there would
be a preference rather than a requirement of the change as proposed.

### 9. The change is confined to evidence and to a test — **verified, non-blocking**

The runtime is untouched. `crates/rt3-kit/src/cities.rs` gains a doc comment on
`CityMarker::position` (`:139-141`) and a test-only helper plus assertions
inside `mod tests`; no public API, no JSON key and no parsing behaviour changes.
The pull request's scope statement ("The code used by the CLI and parser keeps
the saved values") is accurate: `read_markers` still returns the saved
`position` triple verbatim, and the calibration is recorded as a doc comment
and a corpus assertion. The claims are narrowed to what the evidence supports —
the rotation axis order, editor interactions and the reasons for the 286
elevation differences are all left explicitly open, which is the right boundary
for a change that establishes the axes and the pitch but not the gameplay
meaning.

## Summary

The change does what it claims. The 92-unit pitch is the executable's own
constant, verified bit-exactly in `.rdata` and used in both the reciprocal form
at `0x005dcfe8` and the direct form at `0x005c8700`. The middle component is
the elevation, verified in the setter's argument order rather than only in the
corpus. The row/column order is fixed from the sampler's own clamp fields —
`x` against the column count, `z` against the row count — and confirmed
independently by a corpus sweep in which the swapped assignment not only fits
286 fewer markers but pushes 523 of them off the grid. The cell diagonal is the
(0, 0)–(1, 1) diagonal: the corner index `row * (width + 1) + col` resolves to
the same layout the library extracts, and the anti-diagonal fits only 913 of
3,726 markers against 3,440. Every quantitative claim in the new document
section — 43 maps, 3,726 markers, all inside cells with four finite corners,
3,440 matches within 0.01, 286 differing, 27 maps fully matching — reproduces
exactly in my own sweep. The scoped fixture test is load-bearing on the pitch,
the axis order, the diagonal and the elevation component: each mutation fails,
with the same numbers the pull request reports.

The candidate tree is unmodified, the focused test passes with the inherited
`RT3_HOME` (1 passed, 0 failed), the full `rt3-kit` suite passes (84 passed,
0 failed), and `fmt` and `clippy` are clean.

No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The executable trace establishes column `x / 92`, row `z / 92`, and
  elevation `y`. The shipped corpus check found all 3,726 markers
  inside the grid with finite samples. The sample matched saved
  elevation within 0.01 for 3,440 markers, including every marker in
  27 of the 43 maps.
- Swapping the horizontal components failed the bounds check. Changing
  the pitch to 96 reduced the elevation match count to 347 and failed
  the corpus assertion. Format, Clippy, 173 tests, and the evidence
  checks passed with all five fixtures set. The local fixture test
  profile used optimization level 1.
- [MiniMax's round-one AGREE](https://github.com/diegoami/rt3engine/pull/126#issuecomment-7324587886) covered
  `a3020af9052556362c1b2bffb358cc501878fe10`. The posted verdict matched
  the signed file byte for byte before this note. [CI](https://github.com/diegoami/rt3engine/actions/runs/46737088116) and
  GitGuardian passed on the review-record head `6155fb2`. PR #126
  merged as `0d949b70587a969cbf24ad4d575922d67719ecfc`. Issue #58 remains open.

— Codex, completion coordinator
