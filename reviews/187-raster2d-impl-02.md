# PR #187 implementation review, round 2

Revision covered is `1f2a4ae0790a39164276983c222449bdcafd420a` on
`render/186-raster2d`. Both `gh pr view 187 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `eb8205024d634da978c58e27c1e82591f2904525`. The pull request and
`git diff --name-only eb8205024d634da978c58e27c1e82591f2904525..HEAD`
returned the same 12 paths.

- `Cargo.lock`
- `Cargo.toml`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/scenario.rs`
- `crates/client-core/src/scene.rs`
- `crates/raster2d/Cargo.toml`
- `crates/raster2d/scenarios/c4-synthetic.txt`
- `crates/raster2d/src/lib.rs`
- `crates/raster2d/tests/c4_synthetic.rs`
- `docs/evidence/README.md`
- `docs/evidence/raster2d-v1.md`
- `reviews/187-raster2d-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the closing reference to #186 and read its four
C4 slices, the round 1 record and the builder's round 2 reply. I checked the
first-slice scope and done-when against milestone 9 claim C4 and the client
UI design. The session scene and #149 pose checks, the offscreen command and
native Windows comparison, and the live window belong to the subsequent
slices.
[#187](https://github.com/diegoami/rt3engine/pull/187),
[#186](https://github.com/diegoami/rt3engine/issues/186),
[Round 2 reply](https://github.com/diegoami/rt3engine/pull/187#issuecomment-7425465470),
[C4](../docs/milestones.md#L357),
[Design](../docs/m9-client-ui.md#L677).

## Findings

1. **Blocking. Terrain classification can cross a cell edge or diagonal as
   the camera pans by one fixed-point step.** The original exact-diagonal
   repro now passes. Change its view to `view 45.9375 46 8 8 8` with the same
   rows `10 0` and `10 10`. Pixel (3, 4) still renders water
   `[56, 104, 176]`, but its world centre (40.1875, 40.25) has `u < v` and
   the engine's triangle has three nonzero heights. A second repro uses
   `view 132.1875 46 8 8 8` and a 2 × 3 terrain with both rows
   `0 10 10`. Pixel (0, 4) renders land `[96, 140, 72]` at world
   (91.9375, 40.25), where the engine selects the left cell's water triangle.
   Projection floors the vertices to 1/16-pixel steps before the edge tests,
   turning samples just to one side into ties. The ownership test derives
   its expected extent from the same floored projection. Evaluate terrain
   edge ownership in integer coordinates that retain the projection
   remainder, and assert the sample's engine-side classification for
   fractional pans as well as exact ties.
   (`crates/raster2d/src/lib.rs:134`, `crates/raster2d/src/lib.rs:237`,
   `crates/raster2d/src/lib.rs:370`, `crates/raster2d/src/lib.rs:859`,
   `docs/evidence/raster2d-v1.md:144`.)
   [Engine cell and triangle selection](../crates/engine/src/track.rs#L777).

2. **Blocking. Z0 draws saved-piece axes.** Design section 2 lists the
   player's track as lines at Z0 and introduces track quads at Z1. The
   saved-piece branch adds its own lines at Z0. On a 32 × 32 frame centred
   at (0, 0), `saved-piece 1 -184 -46 184 -46 184 46 -184 46` alone paints
   five saved-track pixels at 1 px/cell and nine at 2 px/cell. The overview
   test removes both track kinds together, so either can satisfy its
   track assertion. Exercise saved and player track separately at Z0 and
   Z1 to enforce the table.
   (`crates/client-core/src/scene.rs:378`,
   `crates/raster2d/src/lib.rs:484`,
   `crates/raster2d/tests/c4_synthetic.rs:118`,
   `docs/evidence/raster2d-v1.md:131`.)
   [Design zoom table](../docs/m9-client-ui.md#L126).

3. **Blocking. Z3 provenance badges can draw detached from an entirely
   off-screen footprint.** With `view 0 0 64 32 32` and
   `footprint 1 building 0 27 0 1 1 declared decoded`, the frame has zero
   footprint or outline pixels, three grey badge pixels and nine green
   badge pixels. The projection puts the rectangle to the right of the
   frame. The 3- and 7-pixel insets can pass beyond the opposite edge
   because their offsets follow the signs of the screen axes and ignore
   the footprint size and orientation. The result gives two provenance
   marks to empty ground, contrary to the evidence's placement inside
   each footprint. The Z3 test counts palette pixels anywhere in the
   frame. Check that the marks remain attached at the size and clip
   boundaries, including a small rotated footprint.
   (`crates/raster2d/src/lib.rs:547`,
   `crates/raster2d/tests/c4_synthetic.rs:136`,
   `docs/evidence/raster2d-v1.md:140`.)
   [Design provenance requirements](../docs/m9-client-ui.md#L159).

4. **Blocking. The declared saved-piece grammar and the fan fill disagree
   on an ordered concave quad.** With `view 0 0 64 32 32`,
   `saved-piece 1 -20 -20 20 -20 20 20 10 0` parses as four corners in
   order around a simple polygon. Pixel (16, 16), at world
   (0.71875, −0.71875), is outside that polygon above the closing edge
   and renders brown `[96, 72, 48]`. The fan from corner 0 places both
   triangles on the same side of their common edge, so normalising their
   winding cannot make the triangles cover the input polygon. The parser
   also admits crossed corner orders. Either support the ordered concave
   quad or specify and validate the convex boundary that the normal render
   path requires, with a named refusal for malformed geometry.
   (`crates/client-core/src/scenario.rs:344`,
   `crates/raster2d/src/lib.rs:267`, `crates/raster2d/src/lib.rs:484`,
   `docs/evidence/raster2d-v1.md:102`.)

5. **Non-blocking. The public heading conversion has a wider advertised
   domain than its angular accuracy.** The scenario now refuses `1e20`
   and a Linux sweep in 0.001-radian steps over [−64, 64] agreed with
   `(cos h, −sin h)` within 2.5 × 10⁻¹⁵ per component. Directly calling
   `local_x_axis(1e20)` returns approximately (−0.31911, −0.94772); the
   axis of that heading is approximately (0.76397, 0.64525). The residual
   is computed against a rounded period, and `rem_euclid` can also round
   when it adjusts a negative remainder. The large-angle test compares
   against the same rounded-period reduction. Describe the accurate
   heading domain of the scene API and distinguish the bounded
   determinism claim from the exact-remainder assertion.
   (`crates/client-core/src/scene.rs:111`,
   `crates/client-core/src/scene.rs:553`,
   `crates/client-core/src/scenario.rs:390`,
   `docs/evidence/raster2d-v1.md:63`.)

6. **Non-blocking. Saturation changes the geometry of out-of-range public
   line inputs.** On an 8 × 8 frame, calling `line` with subpixel
   endpoints `[-M, -M/2]` and `[M/2, M]` for `M = i64::MAX` paints
   eight diagonal pixels. The unclamped line is far below the frame at visible
   X coordinates. Per-axis saturation moves the endpoints before the integer walk. The
   arithmetic is safe, and the scenario's bounded geometry stays well
   within this range. Qualify the evidence's clipping guarantee as
   applying within range, and distinguish the public coordinate
   saturation policy from the visible-step clipping.
   (`crates/raster2d/src/lib.rs:187`, `crates/raster2d/src/lib.rs:278`,
   `docs/evidence/raster2d-v1.md:54`.)

7. **Non-blocking. A small grammar mismatch remains.** The exact header
   check, tab-separated view and extra-row diagnostic work. A form feed
   between `view` and its first value still parses because
   `split_ascii_whitespace` accepts it. The evidence and the scenario
   comments specify spaces or tabs. The extra separator is unambiguous.
   Also, the evidence promises a line with each named refusal, while
   `NoView` carries no location and `NotAScenario` has an implicit line 1.
   State the accepted whitespace and the location convention.
   (`crates/client-core/src/scenario.rs:55`,
   `crates/client-core/src/scenario.rs:125`,
   `crates/client-core/src/scenario.rs:237`,
   `crates/raster2d/scenarios/c4-synthetic.txt:7`,
   `docs/evidence/raster2d-v1.md:84`.)

## Verification

- **Round 1, range and clipping.** I replayed the oversized terrain and
  frame, the 10¹⁶ path point, and the 10²⁰-magnitude heights. Each returned
  `BadValue` on the intended field. The original full-i64-width triangle
  covered eight samples without overflow, and the million-pixel line to the
  right invoked no step. A separate clipped triangle drew 37 samples with
  either winding, and a wholly off-screen triangle invoked no shader.
  Degenerate coverage and the shallow and steep dashed clipping tests
  passed. Counting dash phase from the first visible step in scratch
  sources failed the clipping test. Owning every edge failed the
  shared-edge coverage counter. The terrain tests now cover exact ties,
  including the original water sample. Finding 1 describes the additional
  fractional-pan case.
  (`crates/raster2d/src/lib.rs:211`, `crates/raster2d/src/lib.rs:697`,
  `crates/raster2d/src/lib.rs:735`, `crates/raster2d/src/lib.rs:782`,
  `crates/raster2d/src/lib.rs:903`.)

- **Round 1, order, heading, zoom and grammar.** The original duplicate
  footprint input now returns `DuplicateId`. With a saved piece and a
  player path at the same anchor, a lower player id sorts first, and a
  train's anchor is the interpolated head. The tied-footprint test checks
  both the X/id order and the full-item tie-break with reversed input.
  The bounded heading sweep and committed signed-axis test verify the
  clockwise convention. The Z1 station-only, train-dot and Z2
  footprint/consist behavior pass, including the Z2 golden frame. The
  Z3 test detects boundaries and both badge colors combined. Findings
  2 and 3 cover location and visibility cases those zoom assertions
  miss. I independently checked the trailing-space header refusal,
  tab-separated view acceptance, and the extra height row's line and counts.
  (`crates/client-core/src/scene.rs:266`,
  `crates/client-core/src/scene.rs:517`,
  `crates/client-core/src/scene.rs:574`,
  `crates/client-core/src/scene.rs:641`,
  `crates/client-core/src/scenario.rs:315`,
  `crates/raster2d/tests/c4_synthetic.rs:101`.)

- **Integer render and golden frame.** Projection, triangle and line
  coverage, shading, painter order, hashing and PNG encoding on the render
  path operate on integers. `Camera::new` accepts a floating-point centre
  and delegates its fixed-point conversion to `client_core::scene` before
  rendering. For accepted scenario inputs I found no Linux/Windows x86_64
  bit-variation source in the Rust decimal parser, basic non-fused f64
  arithmetic, square root, floor, rounding, integer casts or the total sort
  over fixed-point keys. I reproduced
  `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`
  on Linux x86_64 in debug and release and inspected the 256 × 192 PNG.
  The hash takes the version and frame dimensions before the RGBA bytes.
  The geometry and extent perturbations passed. Forcing all footprints to
  the declared orientation in scratch sources failed both the golden hash
  and the orientation-retag assertion. The corroborated station exercises
  a synthetic tag and style. Original front corroboration belongs to C1.
  The PR body still lists the round 1 hash. The current evidence and test
  agree on the round 2 hash.
  (`crates/client-core/src/scene.rs:51`,
  `crates/client-core/src/scene.rs:72`,
  `crates/client-core/src/scene.rs:316`,
  `crates/raster2d/src/lib.rs:92`, `crates/raster2d/src/lib.rs:520`,
  `crates/raster2d/src/lib.rs:585`, `crates/raster2d/src/lib.rs:599`,
  `crates/raster2d/tests/c4_synthetic.rs:15`,
  `docs/evidence/raster2d-v1.md:199`.)

- **Dependencies and gates.** Both offline `cargo tree` commands showed
  only workspace crates, including dev dependencies. The client core has
  no graphics or window dependency. Local Cargo equivalents of the fmt,
  clippy and workspace unit gates passed using a private Cargo target
  because `make` was unavailable. The workspace reported 350 passed
  and zero failed. The evidence skip regression passed. I skipped the
  optional install-backed gate. The GitHub check job was pending on the
  first query, and later queries failed to connect. The native Windows
  comparison remains part of slice 3.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Four blocking findings remain.
