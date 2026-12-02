# PR #152 implementation review, round 1

Revision covered is `a2921e07a6c61dfbf5868966ed227368dce35f97` on
`re/136-station-join`. Both `gh pr view 152 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same three paths.

- `crates/rt3-kit/src/rail.rs`
- `docs/evidence/rail-v1.md`
- `docs/m9-gaps.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Findings

1. **blocking. Correct the geometry and bound the heading inference.**
   The test measures `abs(local[0])`, the along-X displacement, with a
   maximum of 2.602826 units among the 222 non-outliers. Distance from
   the local X axis is `abs(local[1])`, at least 24.91 units on those
   same records. Describe the along-X displacement as about 2.60 units
   or below 2.61, and correct the test's description too. State that the
   near-constant local Z offset excludes the named outliers, including
   in G1, G2, and the PR summary. A half-turn reverses the local Z sign
   while leaving the modulo-π axis error unchanged. That is why the
   fixed side supports a consistent choice of heading modulo 2π in
   this sample under the assumed transform. Modulo π alone supplies
   no probability distribution for the two choices. The 115/110
   split rules out a single side shared by all records in stored
   corner order. The editor correlation for visual front and the
   building transform remain open.
   (`docs/evidence/rail-v1.md:448`, `docs/evidence/rail-v1.md:475`,
   `crates/rt3-kit/src/rail.rs:1472`, `docs/m9-gaps.md:70`,
   `docs/m9-gaps.md:117`.)

2. **blocking. Assert the fixed side for all 225 joins.** The outlier
   branch continues before the local Z sign check. Adding π to the
   stored heading as used by the measurement for just those three
   stations reverses all three signs and leaves the shipped-map test
   green. Check the type and sign before applying the outlier exceptions
   for angle, local X, and spread. The spread test also groups maps
   and save separately. A uniform +10-unit change to the save's
   measured local Z values leaves its test green. Check the claimed
   common range across fixtures, or limit the tested spread claim to
   the groups each test actually compares.
   (`crates/rt3-kit/src/rail.rs:1478`, `crates/rt3-kit/src/rail.rs:1504`,
   `crates/rt3-kit/src/rail.rs:1550`, `docs/evidence/rail-v1.md:452`.)

3. **blocking. Pin the measured layout and both axis components in CI.**
   The synthetic encoder uses the decoder's corner-offset constant
   and checks only corner 2 directly. Swapping the first two offsets
   changes the public corner ordering while the fixture-free test
   passes. The same test also passes when `axis()` always returns
   zero for Z, because the synthetic piece is aligned with X. Encode
   at independent fixed offsets, assert the four corners in order,
   and use an axis with both components nonzero. The existing
   fixture-free test detects a swapped anchor pair and covers a
   short record and a nonfinite value.
   (`crates/rt3-kit/src/rail.rs:364`, `crates/rt3-kit/src/rail.rs:386`,
   `crates/rt3-kit/src/rail.rs:1219`.)

## Verification

- Read #136, G1 and G2, *Station database links*, *Measured track
  footprint correction*, the building-marker evidence, and the city
  rotation-axis follow-up. The join uses the forward slots at
  `+0x04/+0x08` and resolves the marker by actual slot. An independent
  byte-offset read of `+12/+16` and `+20/+32/+44/+56` agreed with every
  returned anchor and corner and with the edge-midpoint axis. The
  218 matching reverse links and seven absent War Effort reverse
  links explain why a forward join is needed. In memory, unresolved
  building and track slots returned `None`, and the absent-track
  sentinel preserved the building join with no footprint. The traced
  city row-vector transform agrees with the projection used by the
  test. All 225 joined markers had zero X and Z rotations.
- #136's library and fixture deliverables are present. All 43 shipped
  maps were read, with station counts of 8, 1, 54, 23, 14, 1, 38, 20
  and 63 in the nine maps named by the test. That is 222 joins including
  Tutorial_2's 20. The save added `(1, 511, 3)` and `(2, 512, 8)`
  for Bath and Gloucester (`VictorianStationMed`), and `(3, 513, 23)`
  for the `ServiceTower`. GitHub lists #136 as the closing issue.
  The station record's own coordinate field remains open at the
  name reader's boundary, `0x4a8`.
  [#136](https://github.com/diegoami/rt3engine/issues/136)
- Recomputed the requested offset distribution using the absolute
  angle between the projected piece axis and local X, and an
  independent projection of the anchor displacement. The maximum
  world anchor distance was 96.428582 units and the maximum
  non-outlier angle was 0.004763786 rad. The signed local Z counts
  were 175 positive and 50 negative. The corner-order cross product
  gave 115 negative, 110 positive and zero neutral. Every table count
  and rounded local Z range matched, including G2's
  `VictorianStationMed` range of 57.48–57.52. The measured offsets
  and angles of the three named cases were:

  | Station | Angle (rad) | Local X | Local Z |
  | --- | ---: | ---: | ---: |
  | Poland 1 | 0.107381 | 1.127448 | 96.421991 |
  | War Effort 17 | 0.014675 | 7.873088 | 44.894537 |
  | War Effort 62 | 0.011269 | −1.409093 | −25.082177 |

- Excluding Tutorial_2 reproduced the historical G1 probe. Of 205
  joins, 202 fit within 0.01 rad modulo π, two fit under the opposite
  turning sense, and 103 fit modulo 2π against stored corner order.
  The historical maximum distance rounds to 96.4. The G1 filename
  count also reproduced from the `Data/2D` archive indexes, with
  110 of 111 descriptor stems matching all four names.
- With both fixtures set, the unmodified rail suite passed all 20
  tests. Mutations in scratch copies made the shipped-map test fail
  at the axis check with the heading sign flipped, at the local X
  displacement check with local axes swapped, and at Poland 1 with
  the outlier list emptied. With both fixture variables unset,
  `cargo test --offline -p rt3-kit` passed all 90 tests, with the
  fixture-backed checks self-skipping. Formatting, workspace Clippy,
  the install-backed evidence check, the evidence skip regression and
  `git diff --check` passed. The hosted `check` run succeeded.
- The three changed files are Rust and Markdown. Added fixture
  expectations contain decoded identifiers, slots, and framing
  constants. I found no original asset or save payloads in the
  commit and no secrets, signing material, or machine-specific paths
  in the changed files. The remote PR body's check excerpt contains
  a machine-local installation path and the initial PR metadata
  output displayed it. The review record omits that path. The
  installation and save were read-only and no emulator or oracle was
  started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Three blocking findings remain.
