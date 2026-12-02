# PR #154 implementation review, round 1

Revision covered is `8e1389e91ac58cce5a5ac063613e5bf32fa0701f` on
`re/137-bty-grid`. Both `gh pr view 154 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `a7190d270a8794bc1287a71c013944c6b6f6e841`. The pull request
file list and `git diff --name-only a7190d270a8794bc1287a71c013944c6b6f6e841..HEAD`
returned the same three paths.

- `crates/rt3-kit/src/typed.rs`
- `docs/evidence/typed-formats-v1.md`
- `docs/m9-gaps.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

1. **blocking. Establish the nibble order or label it as a convention.**
   Swapping the two nibbles preserves the value sets, the centre row of
   every lane, and a crossing at every spanned column-tile seam in all
   20 types. The alternative produces a single four-neighbor component
   of 4s in all 20 types, compared with six in the PR's order. Counting
   horizontal transitions between 4 and other values across all 20 grids
   gives 1,324 high-first and 2,486 low-first. The corpus test rejects
   high-first because the `ServiceTower` span shrinks from 124 to 123
   columns. The synthetic test enforces the selected order. Both checks
   encode expectations from the chosen interpretation. The continuity
   argument in the evidence therefore cannot establish low-first.
   Corroborate that order independently, or describe the
   reader as exposing a conventional low-first view and leave the
   original's within-byte sample order open. The seam crossings and
   geometry reproduce under either order.
   (`crates/rt3-kit/src/typed.rs:218`, `crates/rt3-kit/src/typed.rs:242`,
   `crates/rt3-kit/src/typed.rs:779`, `docs/evidence/typed-formats-v1.md:89`.)

2. **blocking. Exercise tile seams and header dimensions.**
   A scratch mutation that clears every 4 in the first column of every
   tile leaves all eight typed tests green while severing every lane at
   its tile seams. Assert a crossing on each spanned column-tile seam.
   Also make the fixture-free test pass a synthetic record with at
   least two tile rows and two tile columns, in unequal numbers, through
   `BuildingType::parse`. The present single tile row makes column-major
   placement identical to row-major placement in that test. Swapping the
   width and height byte reads in `parse` leaves both tests green because
   the synthetic calls `from_blob` directly and all shipped tile arrays
   are square.
   (`crates/rt3-kit/src/typed.rs:179`, `crates/rt3-kit/src/typed.rs:721`,
   `crates/rt3-kit/src/typed.rs:775`, `docs/evidence/typed-formats-v1.md:108`.)

3. **blocking. State the origin assumption and the measured coverage of
   the axis comparison.** The lane and the joined track piece support
   columns parallel to the local X axis under the assumed heading
   convention, with the column direction open. The sign of rows follows
   if the grid centre is a valid proxy for the marker origin for this
   comparison, or if the joined types share an origin row between the
   two groups of lane centres. The observations alone do not rule out
   type-specific origin rows that would fit the opposite row direction.
   Present local −Z as the supported interpretation with that assumption
   in the API docs, evidence, G3, and PR. The comparison covers 14 types
   in the shipped maps and populated save together. The six other types
   have grid observations only, and the populated save alone covers
   two types. G3's method wording should limit the measured match to
   the axis and relative side, with spatial alignment still open.
   (`crates/rt3-kit/src/typed.rs:223`, `docs/evidence/typed-formats-v1.md:92`,
   `docs/m9-gaps.md:160`, `docs/m9-gaps.md:182`.)

4. **blocking. Make the scale fit reproducible and narrow its conclusion.**
   One unweighted point per joined type using mean signed local Z for
   the attached anchor and the midpoint of the first and last rows
   with at least 90% of the maximum row count of 4s reproduces the
   numbers. Fitting against `143.5 - lane_row` with an intercept gives
   2.1931 units per sample and a 17.8782-unit maximum absolute residual
   with the three named outliers included. Excluding them gives 2.1792
   and 17.7453. An otherwise equivalent fit using mean unsigned
   horizontal anchor distance gives 1.1691 and 25.6201. Specify the
   signed projection, per-type reducer, lane-centre rule and outlier
   treatment in the evidence. The reported residual limits a single
   affine mapping from the lane centre to the piece anchor across
   types. The stronger assertion that the lane's centre cannot be the
   track position does not follow while the model origin and the
   relationship between piece anchor and track position remain open.
   Leaving scale open is appropriate.
   (`docs/evidence/typed-formats-v1.md:101`, `docs/m9-gaps.md:168`.)

5. **blocking. Keep the public grid dimensions consistent with its samples.**
   Changing `cols` from 2 to 3 on a parsed 2×2 grid makes the documented
   in-bounds `get(1, 1)` panic because the private sample vector has
   four elements. Expose read-only dimensions so callers cannot break
   the indexing invariant. The legacy length calculation also rounds
   odd sample counts down. A synthetic version-1004 record with
   dimensions (1, 1, 3) and four blob bytes all encoding 1 parses and
   reports a terminal `Some(0)` that has no on-disk nibble. Define and
   test how the reader handles these records without inventing a
   decoded sample. All shipped grids have even sample counts.
   (`crates/rt3-kit/src/typed.rs:179`, `crates/rt3-kit/src/typed.rs:227`,
   `crates/rt3-kit/src/typed.rs:240`, `crates/rt3-kit/src/typed.rs:257`.)

## Verification

- Independently read the 190 installation files from the dimension
  bytes and the packed blob at `0xCF`. All 190 were 41,827 bytes, with
  dimensions (6, 6, 48) and a 41,472-byte blob. The nonzero sets were
  empty in eight types, {1} in 161, {1, 2, 3} in `Port` alone, and
  {1, 4} in the 18 station types plus `ServiceTower` and `Maintenance`.
  The empty types were two rulers and six smoke types. `RadioStation`
  had {1}. Under low-first, all 20 lanes cross each spanned column-tile
  seam, span 124–168 columns and occupy 19–38 rows. Their centre rows
  range from 102.5 to 120.0 except for `Maintenance` at 153.5, with
  the first and last rows containing value 1 at 116 and 171.
- Recomputed the piece-axis angle and signed anchor displacement with
  the G2 reader on 222 shipped-map joins and three joins in the
  populated save. There were 175 positive and 50 negative local Z
  offsets, with the latter all maintenance buildings. The largest
  non-outlier angle was 0.004763786 rad modulo π. The six types with
  no join were the medium and small Kyoto, Persian and SoWest
  stations. Both orders produce the same lane-centre rows and the
  same fit. The largest signed-fit residual was at `ServiceTower`.
- On the unmodified revision the eight typed tests passed with the
  installation set, and both station-join tests passed with the
  installation and save set. Scratch mutations showed that switching
  to high-first or treating the blob as global scanlines fails both
  typed checks. Column-major placement fails the install-backed lane
  check at 192 rows by 96 columns for `ClpbrdStationLrg` and passes
  the synthetic check. Swapping width and height inside `from_blob`
  fails the synthetic dimensions assertion and passes the install check.
  The separate parser header mutation and seam deletion both passed
  the two checks. All mutations ran outside the checkout.
- The PR links #137 and GitHub reports an empty closing-issue list.
  Issue #137 is open. The reader and corpus counts address method
  step 3. Step 2 has partial axis and side evidence with the bounds
  above. Corpus overlap, scale and static loader consumer tracing
  remain open. G2 now accurately describes what the join enables and
  keeps the G1 orientation fallback. I found no client caller.
  [PR #154](https://github.com/diegoami/rt3engine/pull/154),
  [#137](https://github.com/diegoami/rt3engine/issues/137)
- The offline workspace tests passed with 183 tests and fixture
  variables unset. Cargo formatting and workspace Clippy with warnings
  denied passed on the clean revision. The installation-backed evidence
  check and the evidence skip regression passed with optional save
  evidence unset. The hosted `check` run succeeded. `git diff --check`
  passed, and each restored scratch copy of the Rust file matched the
  reviewed blob.
- The changed Rust and Markdown contain derived figures and synthetic
  test inputs. I found no original asset or save bytes, signing
  material, secrets, or machine-specific paths in the reviewed commit.
  The PR body's check excerpt includes a machine-local installation
  path, which the first metadata read displayed. Redact that path to
  `$RT3_HOME` in the excerpt. The review omits it. The installation
  and save were read-only and no emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Five blocking findings remain.
