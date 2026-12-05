# PR #187 implementation review, round 5

Revision covered is `3f299f247ba87989ce8966ad54cb655f6e50420a` on
`render/186-raster2d`. Both `gh pr view 187 --repo diegoami/rt3engine
--json headRefOid,files` and `git rev-parse HEAD` returned this SHA.
`git merge-base origin/main HEAD` returned
`eb8205024d634da978c58e27c1e82591f2904525`. The pull request and
`git diff --name-only eb8205024d634da978c58e27c1e82591f2904525..HEAD`
returned the same 16 paths.

- `Cargo.lock`
- `Cargo.toml`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/scenario.rs`
- `crates/client-core/src/scene.rs`
- `crates/raster2d/Cargo.toml`
- `crates/raster2d/scenarios/c4-synthetic.txt`
- `crates/raster2d/src/lib.rs`
- `crates/raster2d/tests/c4_synthetic.rs`
- `crates/raster2d/tests/terrain_matches_engine.rs`
- `docs/evidence/README.md`
- `docs/evidence/raster2d-v1.md`
- `reviews/187-raster2d-impl-01.md`
- `reviews/187-raster2d-impl-02.md`
- `reviews/187-raster2d-impl-03.md`
- `reviews/187-raster2d-impl-04.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified that the PR closes #186 and read all four slices,
the owner decision after round 4 and the builder's reply. I checked this
head against #186's done-when, milestone 9 claim C4 and the client UI design.
Slice 2 covers the session scene and #149 pose checks, slice 3 covers the
offscreen command and Windows hash comparison, and slice 4 covers the live
window.
[#187](https://github.com/diegoami/rt3engine/pull/187),
[#186](https://github.com/diegoami/rt3engine/issues/186),
[C4](../docs/milestones.md#L357),
[Design](../docs/m9-client-ui.md#L34),
[C4 verification rows](../docs/m9-client-ui.md#L688).

## Findings

1. **Non-blocking. Triangle and quad fills use opposite edge ownership.**
   At pixel (1, 1), with a centre at subpixel (24, 24), a quad
   `[[8,8],[24,8],[24,56],[8,56]]` on the left and a triangle
   `[[24,8],[56,24],[24,56]]` on the right invoke their shaders zero
   times in total. Putting the triangle on the left with
   `[[24,8],[24,56],[8,24]]` and the quad on the right with
   `[[24,8],[56,8],[56,56],[24,56]]` invokes both shaders at that
   sample. I measured both cases against the compiled library. The
   triangle owns that boundary on the left and the winding fill owns it
   on the right. The same-type partitions required by this slice have
   single coverage, and the renderer uses the triangle for the front
   notch over an already outlined footprint. A caller composing an
   unoutlined mixed mesh would need a common tie rule. The coverage
   guarantee can be stated explicitly for same-type partitions.
   (`crates/raster2d/src/lib.rs:201`,
   `crates/raster2d/src/lib.rs:286`,
   `crates/raster2d/src/lib.rs:310`,
   `crates/raster2d/src/lib.rs:598`,
   `docs/evidence/raster2d-v1.md:199`,
   `docs/evidence/raster2d-v1.md:227`.)

2. **Non-blocking. The evidence overstates the committed integration
   test's corner-order coverage.** The baseline plus five comparisons
   cover every start in the forward direction and two starts in the
   reverse direction. The reverse orders `[1, 0, 3, 2]` and
   `[2, 1, 0, 3]` are absent. I replayed both through parse, build and
   render and got the baseline frames. The raster unit test does cover
   all eight orders, and the committed integration test catches both the
   former fan and the former anchor. The evidence can state six orders
   or the integration test can exercise the other two.
   (`crates/raster2d/tests/c4_synthetic.rs:128`,
   `crates/raster2d/src/lib.rs:1034`,
   `docs/evidence/raster2d-v1.md:285`.)

## Verification

- **Round 4, quad coverage.** I replayed the reflex quad from round 3,
  the crossed projection from round 4 and the square in all eight
  orders, alone and with the player path, at 8, 32 and 64 px/cell. Each
  set gives one frame. At 32 px/cell the crossed quad now covers zero
  samples, including the former double visit at (24, 14). The signed
  half-open crossings sum independently of their starting index, and
  reversing the cycle negates the sum. A crossed quad has defined
  coverage even where its lobes wind in opposite senses. A collinear
  collapsed quad and a wholly off-frame quad emitted zero samples in my
  probe. A rectangle with corners at the extremes of `i64` covered
  exactly 64 samples on an 8 × 8 frame after saturation. The edge
  differences and products fit in 128 bits after the coordinate clamp,
  and only the clipped bounding box is sampled. The shared-edge tests
  count shader visits for adjacent triangles and adjacent quads, with
  the latter covering vertical, horizontal and slanted partitions.
  Restoring the first-corner fan and closing the winding row interval
  independently failed the integration and shared-quad-edge tests,
  respectively, using scratch copies.
  (`crates/raster2d/src/lib.rs:187`,
  `crates/raster2d/src/lib.rs:292`,
  `crates/raster2d/src/lib.rs:774`,
  `crates/raster2d/src/lib.rs:1051`,
  `crates/raster2d/tests/c4_synthetic.rs:93`.)
- **Round 4, train.** Through parse, build and render I replayed the
  92-unit line at fractions 0, 0.0001, 0.001, 0.01, 0.05, 0.25 and 1
  at 8, 32 and 64 px/cell. At fraction 0.001 both detail zooms draw
  nine head-dot pixels. At 0.01 Z2 draws nine and Z3 draws seven
  locomotive pixels from the quad. At 0.25 Z2 and Z3 draw 32 and 112
  locomotive pixels. The coverage check uses the same clipped fill
  as the visible locomotive. Changing the fallback to check only for an
  empty vehicle list failed the near-start test in a scratch build.
  (`crates/client-core/src/scene.rs:438`,
  `crates/raster2d/src/lib.rs:637`,
  `crates/raster2d/src/lib.rs:1083`.)
- **Round 4, painter anchor.** The square's north-west corner, at world
  (−20, 20), precedes the player's path anchor (−30, 0) in descending
  world `z`. Pixel (16, 16) at Z2 is player-track red in all eight
  orders, with saved-track brown at that pixel when the path is absent.
  The anchor's minimum over the fixed corners is permutation-independent.
  Substituting the old first-corner anchor failed the committed
  overlap test in a scratch build.
  (`crates/client-core/src/scene.rs:273`,
  `crates/client-core/src/scene.rs:298`,
  `crates/raster2d/tests/c4_synthetic.rs:111`.)
- **Round 4, terrain equation.** In an eight-pixel view at 8 px/cell,
  subpixel 64 gives `x₀` and subpixel 56 gives `x₀ − 5.75` under the
  revised equation. The terrain sampler uses the same offset and scale
  after converting world units to sixteenths. The engine comparison
  passed for all five scales and 36 signed pans per scale. The sampler
  uses the engine's 92-unit grid, the upper triangle on `u == v`, and
  water when any source corner is zero or NaN. At exact ties it uses
  the rational rule, including where the engine's floating-point
  fractions round differently. Shading uses the two triangles' integer
  height gradients.
  (`docs/evidence/raster2d-v1.md:169`,
  `docs/evidence/raster2d-v1.md:181`,
  `crates/client-core/src/scene.rs:495`,
  `crates/raster2d/src/lib.rs:417`,
  `crates/raster2d/tests/terrain_matches_engine.rs:25`.)
  [Engine track-world predicates](../crates/engine/src/track.rs#L777).
- **Integer render and platform determinism.** `Camera::new` converts
  the world centre once. After that boundary, projection, edge and
  line arithmetic, terrain classification, shading, patterns, hash
  and PNG serialization operate on integers. For accepted scenarios
  under the ordinary Linux and Windows x86_64 Rust builds, I found no
  bit-variation source in decimal parsing, unfused binary operations,
  the bounded remainder and polynomial reduction, square root, floor,
  rounding, or casts. The sort compares integer coordinates and ids
  with a whole-item tie-break. Positive heading turns clockwise on
  the north-up screen and the bounded headings are checked against
  known values and a sweep. Public primitives saturate extreme
  coordinates before drawing, so the resulting geometry can move at
  those limits. The scenario coordinate limits stay well within the
  projection clamp. Native Windows execution remains in slice 3.
  (`crates/client-core/src/scenario.rs:168`,
  `crates/client-core/src/scene.rs:53`,
  `crates/client-core/src/scene.rs:72`,
  `crates/client-core/src/scene.rs:124`,
  `crates/client-core/src/scene.rs:328`,
  `crates/client-core/src/scene.rs:521`,
  `crates/raster2d/src/lib.rs:92`,
  `crates/raster2d/src/lib.rs:134`,
  `crates/raster2d/src/lib.rs:332`.)
- **Scenario, zoom and provenance.** The parser takes a versioned header
  and space/tab-separated tokens through named checks for counts,
  values, limits, duplicates, incomplete terrain and invalid world
  quads. It checks finite numbers before geometry and consumes all
  value tokens. At overview zoom it draws the player centre line, at
  region zoom it adds track quads, station markers and train dots, at
  game zoom it draws oriented footprints and consists, and at close
  zoom it adds piece boundaries and individual footprint badges.
  The player band's hatch marks the declared track model. Declared
  footprint orientation has a dashed outline and no notch. The
  corroborated tag draws a solid outline with the notch along local
  +X. The separately declared extent has a hatch. I forced each of
  the orientation and extent branches to ignore its tag, one at a
  time, in scratch builds. Each failed its corresponding hash
  perturbation. The fixture's corroborated orientation is synthetic.
  (`crates/client-core/src/scenario.rs:243`,
  `crates/client-core/src/scenario.rs:258`,
  `crates/client-core/src/scenario.rs:365`,
  `crates/client-core/src/scenario.rs:508`,
  `crates/raster2d/src/lib.rs:527`,
  `crates/raster2d/src/lib.rs:562`,
  `crates/raster2d/src/lib.rs:586`,
  `crates/raster2d/tests/c4_synthetic.rs:53`.)
- **Golden frame and gates.** The compiled-in scenario matched
  `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`
  in Linux x86_64 debug and release. I checked the PNG's chunk CRCs,
  decoded the RGBA and independently recovered that hash with the
  versioned size header. Movement of the track, train and each
  footprint, rotation, both retags and a terrain height change each
  change the frame. Offline dependency trees including build and dev
  edges list only workspace crates, with no graphics or window crate
  below `client-core`. Workspace tests reported 358 passed, zero
  failed. Format and Clippy checks passed. I ran the Makefile gate
  commands directly because `make` was unavailable in the review
  shell. The evidence check self-skipped without `RT3_HOME` and its
  fixture-skip regression passed in scratch. GitHub's `check` job
  passed. I skipped the optional install-backed gate.
  (`crates/raster2d/src/lib.rs:682`,
  `crates/raster2d/tests/c4_synthetic.rs:11`,
  `docs/evidence/raster2d-v1.md:232`.)
  [GitHub check](https://github.com/diegoami/rt3engine/actions/runs/47460261559/job/145483787097).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Round 5 was clean, and CI passed on the reviewed head `1af0c61`. PR #187 was merged as `c1662649305ee0188a3be85ff9b437cedad2cca8` on 2026-12-05. The owner decided to continue after rounds 3 and 4 (PR comments "Owner decision after round 3" and "Owner decision after round 4"). The two non-blocking findings of this round are tracked in #188.
