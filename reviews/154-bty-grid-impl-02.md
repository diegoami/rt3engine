# PR #154 implementation review, round 2

Revision covered is `c59237e50e1679e3187aa899b28c8488da61fcdb` on
`re/137-bty-grid`. Both `gh pr view 154 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `a7190d270a8794bc1287a71c013944c6b6f6e841`. The pull request
file list and `git diff --name-only a7190d270a8794bc1287a71c013944c6b6f6e841..HEAD`
returned the same four paths.

- `crates/rt3-kit/src/typed.rs`
- `docs/evidence/typed-formats-v1.md`
- `docs/m9-gaps.md`
- `reviews/154-bty-grid-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

### Round 1 findings at this revision

1. **Resolved. Nibble order.** An independent read of the packed
   installation data gives 15,201 horizontal value changes high-first and
   32,190 low-first. High-first is smoother in 145 types. The other 45
   grids are identical after the swap. Each order gives 21,527 vertical
   changes. For the 20 lanes, the high-first and low-first counts are
   1,324 and 2,486 horizontal transitions between 4 and other values,
   and 20 and six grids with a single four-neighbor component of 4s,
   respectively. Both orders give the same lane centre rows and a
   crossing at each spanned column-tile seam. The high-first spans are
   123–168 columns, versus 124–168 low-first. `ServiceTower` accounts
   for the lower bound. The original high-first mutation failed the
   round 1 corpus test at `ServiceTower` (33 rows by 123 columns).
   The reverse mutation at round 2 fails the corpus comparison at
   `Aluminum Mill` (428 versus 214 changes) and the synthetic sample
   matrix. The corpus comparison and connected lanes support the
   reader's high-first interpretation as a measured layout.
   (`crates/rt3-kit/src/typed.rs:247`, `crates/rt3-kit/src/typed.rs:856`,
   `docs/evidence/typed-formats-v1.md:86`.)

2. **Resolved. Seam and tile-layout coverage.** Round 2 parses a complete
   synthetic record with three tile columns and two tile rows, then
   checks all 24 positions. The install check asserts a single lane
   component and a crossing at every spanned column-tile seam. Clearing
   every 4 in the first column of every tile still passes all eight
   round 1 typed tests. At round 2 it leaves four components in
   `ClpbrdStationLrg` and fails the install check. With the component assertion bypassed,
   the seam assertion itself fails at column 96.
   Swapping the two header dimension reads now fails the synthetic test
   with 6 × 4 against an expected 4 × 6. The shipped square grids still
   pass.
   The mutation table records the other layout probes.
   (`crates/rt3-kit/src/typed.rs:183`, `crates/rt3-kit/src/typed.rs:746`,
   `crates/rt3-kit/src/typed.rs:875`, `crates/rt3-kit/src/typed.rs:895`.)

3. **Resolved. Origin assumption and coverage.** I joined 222 stations
   from the shipped maps and three from the populated save using
   `rail::station_buildings`. Projecting the marker-to-anchor offset
   onto the assumed local Z gives 175 positive and 50 negative offsets,
   with all negatives at `Maintenance`. The largest non-outlier
   piece-axis error modulo π is 0.004763786 rad. The 14 joined types
   match the lane side under the grid-centre origin assumption. The
   populated save has three joins across two of those types. The six
   types with grid observations only are the medium and small Kyoto,
   Persian and SoWest stations. The revised API, evidence, G3 and PR
   state the origin assumption, and G3 limits the measured match to
   the axis and relative side. The evidence leaves type-specific
   origins and the sign of the column direction open.
   (`crates/rt3-kit/src/typed.rs:226`,
   `docs/evidence/typed-formats-v1.md:106`, `docs/m9-gaps.md:164`,
   `docs/m9-gaps.md:182`.)

4. **Resolved. Reproducible scale fit.** I took the mean signed local Z
   of the attached piece anchors for each type, and fitted those
   14 equally weighted means against `143.5 - lane_row` with an
   intercept. The lane row is the midpoint between the first and
   last rows holding at least 90% of the maximum row count of 4s.
   Both nibble orders give the same fit. With all joins, the slope is
   2.1931 units per sample and the maximum absolute residual is 17.8782
   units at `ServiceTower`. Dropping Poland station 1 and War Effort
   stations 17 and 62 before taking the means gives 2.1792 and
   17.7453. Using unsigned horizontal anchor distances gives 1.1691
   and 25.6201 with all joins. The evidence specifies the signed
   projection, weighting, lane row rule and outlier treatment, and
   limits the conclusion to the observed relationship between the
   lane row and the anchor. World scale remains open.
   (`docs/evidence/typed-formats-v1.md:122`, `docs/m9-gaps.md:169`.)

5. **Resolved. Grid invariants and odd counts.** The external probe could
   assign `cols = 3` on round 1's parsed 2 × 2 grid and make
   `get(1, 1)` panic. At round 2 the same assignment fails compilation
   with E0616 because the field is private. A complete version-1004
   record with dimensions (1, 1, 3) and four synthetic `0x11` blob
   bytes still parses with `blob_len == 4`. Round 1 returns
   `Some(0)` at (2, 2). Round 2 returns no grid. The production API
   exposes read-only dimensions and the new synthetic test pins the
   odd-count policy.
   (`crates/rt3-kit/src/typed.rs:142`, `crates/rt3-kit/src/typed.rs:230`,
   `crates/rt3-kit/src/typed.rs:242`, `crates/rt3-kit/src/typed.rs:262`,
   `crates/rt3-kit/src/typed.rs:775`.)

### Current revision

1. **non-blocking. Qualify the axis description.** The API says columns
   follow local X without stating the heading assumption, and the
   evidence describes the joined pieces as parallel without mentioning
   the three exceptions. Carry the assumed heading convention into the
   API and describe the measured axis agreement as within 0.0048 rad
   off the three G2 outliers.
   (`crates/rt3-kit/src/typed.rs:226`,
   `docs/evidence/typed-formats-v1.md:106`.)

2. **non-blocking. Name the fixtures and the fitted quantity precisely.**
   The shipped maps already contain all 14 joined types. The populated
   save provides three additional joins in two of those types
   (`VictorianStationMed` and `ServiceTower`). The phrase “the save
   alone contributing two of them” can imply that the save added two
   types, and “joined saves” in G3 and the PR obscures that most joins
   came from shipped maps. “Track distance” in G3 and the PR also reads
   as unsigned, which gives a different fit. Use “mean signed local Z
   of the piece anchor” and call 17.88 the maximum absolute residual.
   (`docs/evidence/typed-formats-v1.md:118`,
   `docs/evidence/typed-formats-v1.md:126`, `docs/m9-gaps.md:166`,
   `docs/m9-gaps.md:170`, PR body, “Finding”.)

3. **non-blocking. Redact the installation path in the PR check excerpt.**
   Round 1 flagged the machine-local path and the current excerpt
   still includes it. Replace the path value with `$RT3_HOME` in
   the excerpt. The reviewed source and Markdown diff contain derived
   figures and synthetic inputs. (PR body, “Check output”.)

## Verification

- All 190 shipped files were 41,827 bytes with dimensions (6, 6, 48)
  and 41,472-byte blobs at `0xCF`. Both orders yielded eight empty
  grids (two rulers and six smoke types), 161 with {1}, one with
  {1, 2, 3} (`Port`) and 20 with {1, 4} (the 18 station types,
  `ServiceTower` and `Maintenance`). `RadioStation` had {1}.
  The lanes were 19–38 rows deep. Lane centres were at rows
  102.5–120.0 except for `Maintenance` at 153.5, where the 1s
  spanned rows 116–171.
- Each mutation below changed one behavior in a scratch source copy.
  Each result shows the synthetic test followed by the install-backed
  test. The tests were run using private Cargo targets in this
  worktree. The shipped files and save were read-only.

  | Mutation | Round 1 `8e1389e` | Round 2 `c59237e` |
  | --- | --- | --- |
  | Reverse the two nibbles | Fail / fail | Fail / fail |
  | Delete 4s in the first column of each tile | Pass / pass | Pass / fail |
  | Read the entire blob as global scanlines | Fail / fail | Fail / fail |
  | Arrange tiles column-major | Pass / fail | Fail / fail |
  | Swap width and height in `from_blob` | Fail / pass | Fail / pass |
  | Swap width and height in the parser header reads | Pass / pass | Fail / pass |

  The round 1 column-major mutation produced a lane 192 rows by 96
  columns for `ClpbrdStationLrg`. At round 2 the synthetic matrix
  differs and the install test finds eight components for that type.
- G2 describes what the join enables and retains the G1 orientation
  fallback. I found no client code calling the join. The PR references
  open issue #137 and GitHub reports an empty closing-issue list. The
  reader and counts address method step 3. Step 2 has partial axis and
  side evidence. Spatial alignment, world scale, corpus overlap and
  static loader-consumer tracing remain open.
  [PR #154](https://github.com/diegoami/rt3engine/pull/154),
  [#137](https://github.com/diegoami/rt3engine/issues/137)
- `cargo test --offline -p rt3-kit` passed all 91 tests with the
  installation and populated save set, including both G2 join tests
  and all eight typed tests. The `rt3ctl typed list --json` output
  matched the checked-in typed-table artifact byte for byte.
  Formatting, workspace Clippy with warnings denied, and
  `git diff --check` passed. The hosted `check` completed
  successfully on this head.
  [GitHub Actions run](https://github.com/diegoami/rt3engine/actions/runs/46983057389)
- Scratch sources were restored or removed. The review file is the
  only remaining worktree change. No emulator or oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #154 (merge `da16b85`) on this clean round. It refers to #137 and
leaves it open: the sample's world size, the model origin within the grid,
the direction of local X and the value meanings remain. CI `check` green on
the head (https://github.com/diegoami/rt3engine/actions/runs/46985015489/job/143836229081). `make fmt`, `make clippy` and `make test` with RT3_HOME and
RT3_TRACK_SAVE set on a private target directory: exit 0, 183 passed and 0
failed. The method items the PR body ticks are met. Left open, non-blocking,
from this round: finding 1 (carry the heading assumption into the
`FootprintGrid` docs and state the 0.0048 rad axis agreement off the three
outliers) and finding 2 (say that the save adds joins to two of the 14
types rather than types, and name the fitted quantity as the mean signed
local Z of the piece anchor and 17.88 as the maximum absolute residual), for
the next change to those files. Finding 3 is done: the PR bodies no longer
echo the installation path.

— Claude Opus 5.5 (claude-opus-5-5), implementer
