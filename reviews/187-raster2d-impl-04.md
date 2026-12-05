# PR #187 implementation review, round 4

Revision covered is `6f4722d4cd23afe100327b65e53a0b0d6053063c` on
`render/186-raster2d`. Both `gh pr view 187 --repo diegoami/rt3engine
--json headRefOid,files` and `git rev-parse HEAD` returned this SHA.
`git merge-base origin/main HEAD` returned
`eb8205024d634da978c58e27c1e82591f2904525`. The pull request and
`git diff --name-only eb8205024d634da978c58e27c1e82591f2904525..HEAD`
returned the same 15 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified that the PR closes #186, read all four slices,
the owner's decision after round 3 and the builder's reply, and checked this
head against #186's done-when, milestone 9 claim C4 and the client UI design.
The session scene and #149 pose checks are slice 2, the offscreen command and
Windows hash comparison are slice 3, and the live window is slice 4.
[#187](https://github.com/diegoami/rt3engine/pull/187),
[#186](https://github.com/diegoami/rt3engine/issues/186),
[C4](../docs/milestones.md#L357),
[Design](../docs/m9-client-ui.md#L34),
[C4 verification rows](../docs/m9-client-ui.md#L688).

## Findings

1. **Blocking. Projection can cross an accepted saved quad's edges and
   the fill depends on the first corner.** With `view 0 0 32 32 32`, both
   `saved-piece 1 -10 7.905 8 5.911 40 2.402 38 2.833` and
   `saved-piece 1 8 5.911 40 2.402 38 2.833 -10 7.905` parse.
   They describe the same strictly convex world quad. After fixed-point
   conversion and screen projection the first order is
   `[[200,212], [300,222], [478,242], [467,240]]` in subpixels.
   Edges from the second to third and from the fourth to first corners
   now cross. At pixel (24, 14), the first order leaves the background
   and the second draws saved-track brown. A shader counter on the
   second projection recorded two visits to that pixel. The reflex
   fan fixes simple concave quads, but the world-space convexity check
   does not establish that the projected quad is simple. The crossed
   fallback picks a corner based on traversal order, letting the same
   measured geometry produce two frames. Preserve or define coverage
   for this quantized case and assert it through parse/build/render.
   (`crates/client-core/src/scenario.rs:243`,
   `crates/client-core/src/scenario.rs:365`,
   `crates/client-core/src/scene.rs:381`,
   `crates/raster2d/src/lib.rs:134`,
   `crates/raster2d/src/lib.rs:278`,
   `crates/raster2d/src/lib.rs:529`,
   `crates/raster2d/tests/c4_synthetic.rs:93`,
   `docs/evidence/raster2d-v1.md:188`.)

2. **Blocking. A train can still disappear just after the start at Z2
   and Z3.** With `view 0 0 32 96 96` and
   `train 1 1 0.001 -46 0 46 0`, the builder emits one shortened
   locomotive and the head is on-screen at subpixel (512, 768).
   Both ends of the quad project to the same horizontal coordinate.
   The fill draws zero pixels and the nonempty list suppresses the head
   dot. At 64 px/cell the head is at (256, 768) in subpixels and the
   train also draws zero pixels. At fraction 0 it draws nine blue pixels
   at both zooms. Even a nondegenerate projected quad can miss every
   pixel centre. At fraction 0.01 the same train has a five-subpixel
   length at Z2 and again draws zero pixels. Use whether the locomotive
   has visible coverage to decide the fallback, and assert on-screen
   visibility for positive fractions near zero. The first positive
   fraction in the new test is 0.1.
   (`crates/client-core/src/scenario.rs:422`,
   `crates/client-core/src/scene.rs:433`,
   `crates/raster2d/src/lib.rs:219`,
   `crates/raster2d/src/lib.rs:611`,
   `crates/raster2d/src/lib.rs:973`,
   `docs/evidence/raster2d-v1.md:209`.)
   [Design zoom table and consists](../docs/m9-client-ui.md#L126).

3. **Non-blocking. The corner-order claim also has a painter-order
   exception.** With `view 0 0 32 32 32`, `player-path 1 -30 0 30 0`
   and `saved-piece 1 -20 -20 20 -20 20 20 -20 20`, pixel (16, 16)
   is saved-track brown. Cycling the piece's corners to start at
   (20, 20) makes it player-track red. Both quads are simple and the
   fill itself is unchanged. The saved piece's first corner is its
   sort anchor, so it switches sides of the player path in the draw
   order. This follows the documented total sort for a given input.
   The evidence should limit its frame-invariance claim to the isolated
   quad fill, or the sort should use a corner-order-independent anchor
   if frame invariance is intended for overlapping track as well.
   (`crates/client-core/src/scene.rs:273`,
   `crates/client-core/src/scene.rs:293`,
   `crates/raster2d/tests/c4_synthetic.rs:93`,
   `docs/evidence/raster2d-v1.md:145`,
   `docs/evidence/raster2d-v1.md:188`.)

4. **Non-blocking. The terrain equation mixes pixels and subpixels.**
   The evidence gives `x₀ + (s − width/2)·92/k` for a subpixel sample
   `s`. For an 8-pixel frame the centre is at subpixel 64, so that
   equation gives `x₀ + 690` at 8 px/cell where it must give `x₀`.
   The implementation and the subsequent denominator use the proper
   scale. The displayed equation should use
   `x₀ + (s − width·16/2)·92/(k·16)`.
   (`docs/evidence/raster2d-v1.md:179`,
   `crates/raster2d/src/lib.rs:426`.)

## Verification

- **Round 3, quad.** I replayed the original `-27 -9 11.4 10.798
  37 24 -40 40` case in all eight rotations and windings. Each gives the
  same frame and leaves (15, 14) as background. Forcing the fan to start
  at the first corner in scratch sources fails both the unit coverage
  test and the parse/build/render test. The committed integration test
  tries six of the eight orders. Finding 1 exercises a different projected
  boundary. (`crates/raster2d/src/lib.rs:287`,
  `crates/raster2d/src/lib.rs:948`,
  `crates/raster2d/tests/c4_synthetic.rs:93`.)
- **Round 3, train.** I replayed the 92-unit line at fractions 0, 0.1,
  0.2, 0.25 and 1, each at 8, 32 and 64 px/cell. All these cases show
  locomotive pixels, including 32 and 96 at the two detail zooms for the
  original fraction 0.25. Restoring the old omission in scratch sources
  fails the scene shortening test. Removing the detail-zoom dot fails
  the renderer test at fraction 0. Finding 2 covers the gap between
  the empty and drawable quads. (`crates/client-core/src/scene.rs:708`,
  `crates/raster2d/src/lib.rs:973`.)
- **Round 3, badges and line.** The large footprint test asserts nine
  pixels per colour and checks grey on the orientation side and green on
  the extent side. Deleting either side independently in scratch sources
  fails it. The synthetic close-zoom check also counts each colour, and
  the evidence now permits a small badge to disappear. I replayed the
  horizontal line at subpixel y = −160 on an 8 × 8 frame. It invokes the
  dash predicate eight times and paints zero pixels, matching the
  revised major-axis and minor-axis wording for a line with a walk.
  The single-point case invokes the predicate once and still relies on
  `Frame::set` for clipping. (`crates/raster2d/src/lib.rs:178`,
  `crates/raster2d/src/lib.rs:306`,
  `crates/raster2d/src/lib.rs:1001`,
  `crates/raster2d/tests/c4_synthetic.rs:181`,
  `docs/evidence/raster2d-v1.md:57`,
  `docs/evidence/raster2d-v1.md:160`.)
- **Integer render and platform determinism.** `Camera::new` converts
  the floating-point centre into the scene's fixed-point units. The render,
  projection from that camera, winding normalization, edge coverage,
  patterns, shading, hash and PNG encoding then operate on integers.
  For finite accepted scenarios on x86_64 I found no Linux/Windows
  bit-variation source in Rust's decimal parsing, unfused basic operations,
  the bounded remainder and polynomial reduction, square root, floor,
  rounding, casts or sorting of fixed-point keys. Positive heading turns
  clockwise in the north-up projection. The heading tests exercise
  known values and the bounded scenario range. The diagonal is owned
  exactly once for adjacent triangles sharing the same projected edge
  with opposed interiors. Degenerate and off-frame triangles emit no
  samples. Clamps and 128-bit intermediates bound the line and triangle
  work and prevent overflow on the tested extremes. Out-of-range public
  endpoints saturate before the draw, which can move the geometry.
  Making every edge own ties in scratch sources fails the coverage test.
  (`crates/client-core/src/scenario.rs:168`,
  `crates/client-core/src/scene.rs:53`,
  `crates/client-core/src/scene.rs:72`,
  `crates/client-core/src/scene.rs:124`,
  `crates/client-core/src/scene.rs:323`,
  `crates/client-core/src/scene.rs:516`,
  `crates/raster2d/src/lib.rs:92`,
  `crates/raster2d/src/lib.rs:187`,
  `crates/raster2d/src/lib.rs:740`.)
- **Terrain, zoom, painter order and format.** The fixture-free comparison
  passes at all five scales and 36 signed pans per scale. The projected
  sample uses the decoded 92-unit grid, takes the upper triangle on
  `u == v`, and treats any zero or NaN corner as water. Water flags come
  from source heights before rounding. Exact diagonal samples follow
  the declared tie rule where the engine's floating-point fractions
  differ. Changing the comparison to `u > v` fails the diagonal test.
  Terrain and water precede the common track rank, footprints and trains.
  The zoom checks exercise overview player lines, region track quads
  and markers, game footprints and consists, and close boundaries and
  badges. At game zoom player track uses a centre line over its hatch.
  The parser's refusal suite passes for limits, counts, duplicates, tags,
  incomplete terrain, unknown tokens and invalid world-space quads.
  I also parsed a space/tab-separated view with LF and CRLF and checked
  that the final line may end at EOF. Findings 1 and 2 concern accepted
  geometry after parsing. (`crates/client-core/src/scenario.rs:258`,
  `crates/client-core/src/scenario.rs:508`,
  `crates/client-core/src/scene.rs:481`,
  `crates/raster2d/src/lib.rs:391`,
  `crates/raster2d/src/lib.rs:500`,
  `crates/raster2d/src/lib.rs:536`,
  `crates/raster2d/tests/terrain_matches_engine.rs:25`.)
  [Engine track-world predicates](../crates/engine/src/track.rs#L777).
- **Golden frame and provenance.** The published
  `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`
  passed in Linux x86_64 debug and release. I inspected the 256 × 192 PNG,
  independently checked its chunk CRCs and recovered the hash from its
  decoded RGBA and the versioned size header. The movement, rotation and
  both independent tag perturbations pass. Forcing the declared styling for
  either orientation or extent in separate scratch builds fails its own
  retag assertion. Declared orientation has a dashed outline and no
  notch, and declared extent is hatched. Corroborated orientation draws a
  solid outline and a local +X notch. The station tag in this scenario is
  synthetic and leaves actual front corroboration to C1.
  (`crates/raster2d/src/lib.rs:551`,
  `crates/raster2d/src/lib.rs:647`,
  `crates/raster2d/tests/c4_synthetic.rs:43`,
  `docs/evidence/raster2d-v1.md:230`.)
- **Dependencies and gates.** Both offline `cargo tree` checks, including
  dev and build dependencies, list only workspace crates. The client
  core has no graphics or window dependency. Workspace fmt and Clippy
  passed. The fixture-free Cargo workspace test run reported 356 passed
  and zero failed, the evidence self-skip worked with `RT3_HOME` unset,
  and the evidence skip regression passed. The GitHub `check` job passed.
  I skipped the optional install-backed gate. The native Windows
  comparison remains in slice 3.
  [GitHub check](https://github.com/diegoami/rt3engine/actions/runs/47455391083/job/145467434437).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
