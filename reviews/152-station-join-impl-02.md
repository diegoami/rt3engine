# PR #152 implementation review, round 2

Revision covered is `5be045bfc693fb3a34e4dbaa69ccb4e55da82692` on
`re/136-station-join`. Both `gh pr view 152 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The pull request
file list and `git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same four paths.

- `crates/rt3-kit/src/rail.rs`
- `docs/evidence/rail-v1.md`
- `docs/m9-gaps.md`
- `reviews/152-station-join-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an
external process in a fresh context. Mode is Claude Code, implementation
review, `design: none`.

## Round 1 findings

1. **Resolved. Geometry and heading inference.** An independent projection
   gives a maximum absolute along-X displacement of 2.602826 units
   outside the three outliers. The test and evidence now describe the
   2.61-unit bound along X. The evidence, G1, G2, and the PR body limit
   the near-constant per-type offset to the 222 non-outliers and include
   all 225 joins in the fixed-side observation. A half-turn preserves
   the modulo-π axis error and reverses local Z, so the inference is
   scoped to a consistent choice per type in this sample under the
   assumed transform. The corner-order split is 115 negative and 110
   positive. The building transform and visual front remain open in
   G1. (`crates/rt3-kit/src/rail.rs:1501`,
   `docs/evidence/rail-v1.md:448`, `docs/evidence/rail-v1.md:478`,
   `docs/m9-gaps.md:70`, `docs/m9-gaps.md:118`.)

2. **Resolved. Fixed side on outliers and one range per type.** The
   type lookup and local Z sign assertion now precede the outlier
   branch. Both fixture tests use the same fixed per-type bounds.
   Adding π to the headings used for the three outliers made the
   shipped-map test fail at the sign assertion on Poland 1, with
   local Z changing from +96.421991 to −96.421991 while the axis
   error stayed at 0.107381 rad. Adding 10 to the measured local Z
   of every save fit made the save test fail at station 1, where
   67.517259 fell outside 57.48–57.53. Both tests passed on the
   unmodified revision. (`crates/rt3-kit/src/rail.rs:1477`,
   `crates/rt3-kit/src/rail.rs:1508`, `crates/rt3-kit/src/rail.rs:1574`.)

3. **Resolved. Fixture-free footprint layout and axis.** The synthetic
   encoder writes the four literal offsets independently of the
   decoder constant. The test checks the anchor, all four ordered
   corners, and both components of the `[18.0, 24.0]` axis, plus
   truncation and a nonfinite value. Swapping the first two decoder
   offsets failed the ordered-corner assertion. Returning zero for
   axis Z failed with `[18.0, 0.0]` against `[18.0, 24.0]`.
   Both failures reproduced with the fixture variables unset.
   (`crates/rt3-kit/src/rail.rs:367`, `crates/rt3-kit/src/rail.rs:386`,
   `crates/rt3-kit/src/rail.rs:1219`.)

## Findings

1. **non-blocking. Clarify G2's rendering status.**
   `docs/m9-gaps.md:128` says stations “are drawn at their building
   marker.” The only calls to `station_buildings` in the revision
   are the two fixture tests, and the PR delivers the reader. Phrase
   this as what the join enables for the client and keep the G1
   orientation fallback explicit.

## Verification

- Read all 43 shipped maps and the populated save. For all 225 joins,
  independently read the forward slot words and footprint floats
  and recomputed the edge-midpoint axis. Both the resolved marker
  slots and the geometry matched the reader. There were 218 matching
  reverse links and seven absent reverse links, so the forward join
  is needed. In memory, unresolved building and track slots and a
  malformed marker stream each rejected the join. The absent-track
  sentinel kept the building join and returned no footprint for that
  station.
- Measured a maximum anchor distance of 96.428582 units and a maximum
  non-outlier angle of 0.004763786 rad. The 175 positive and 50
  negative local Z signs matched the documented types, including
  the outliers below. Every table count and outward-rounded range
  matched. The save's local Z values fell within the unrounded
  shipped-map extrema for both save types.

  | Station | Angle (rad) | Local X | Local Z |
  | --- | ---: | ---: | ---: |
  | Poland 1 | 0.107381 | 1.127448 | 96.421991 |
  | War Effort 17 | 0.014675 | 7.873088 | 44.894537 |
  | War Effort 62 | 0.011269 | −1.409093 | −25.082177 |

- The PR body covers #136's library join, totality and bounded-distance
  tests, modulo-π test and named exceptions, and signed offset
  distribution. The 222 map joins include 20 in Tutorial_2. The save
  pins station/building/piece slots `(1, 511, 3)` and `(2, 512, 8)`
  for Bath and Gloucester (`VictorianStationMed`), and `(3, 513, 23)`
  for the `ServiceTower`. G2's reader work and side measurement are
  complete. The coordinate field at `0x4a8`, the curvature question in
  G4, and G1's editor correlation remain open. GitHub lists #136 as the
  sole closing issue. The body embeds `Closes #136` in its opening
  paragraph, where `PRINCIPLES.md` calls for a line of its own.
  [PR #152](https://github.com/diegoami/rt3engine/pull/152),
  [#136](https://github.com/diegoami/rt3engine/issues/136)
- At the target SHA, all 20 rail tests passed with both fixtures.
  The offline workspace test run with both fixture variables unset
  reported 182 passed, with fixture-backed checks self-skipping.
  `cargo fmt --all -- --check`, workspace Clippy with warnings
  denied, and `git diff --check` passed. GitHub reported a successful
  `check` run at the target. The install-backed evidence gate was
  outside the local rerun. Temporary mutations ran in scratch copies,
  and the restored Rust source matched the target blob. The game
  installation and save were read-only throughout. No emulator or
  oracle was started.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #152 (merge `02fb2da`) on this clean round, closing #136.
CI `check` green on the head (https://github.com/diegoami/rt3engine/actions/runs/46976042266/job/143803650659). `make fmt`, `make clippy` and
`make test` with RT3_HOME and RT3_TRACK_SAVE set: exit 0, 182 passed and 0
failed, on the merged `main`. Done-when items met as the PR body lists them.
Left open, non-blocking, from this round: G2's wording that stations "are
drawn at their building marker" describes what the join enables, not
client code; it is corrected in the next change to `docs/m9-gaps.md` (#137).

— Claude Opus 5.5 (claude-opus-5-5), implementer
