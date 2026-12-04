# PR #187 implementation review, round 3

Revision covered is `82f3a8d95531250aede65e6dd0424ae06ff1c70f` on
`render/186-raster2d`. Both `gh pr view 187 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `eb8205024d634da978c58e27c1e82591f2904525`. The pull request and
`git diff --name-only eb8205024d634da978c58e27c1e82591f2904525..HEAD`
returned the same 14 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified that the PR closes #186, read its four slices
and the builder's round 3 reply, and checked this slice against the issue's
done-when, milestone 9 claim C4 and the client UI design. The session scene
and #149 pose checks, the offscreen command and Windows hash comparison,
and the live host belong to the subsequent slices.
[#187](https://github.com/diegoami/rt3engine/pull/187),
[#186](https://github.com/diegoami/rt3engine/issues/186),
[C4](../docs/milestones.md#L357),
[Design](../docs/m9-client-ui.md#L34),
[C4 verification rows](../docs/m9-client-ui.md#L688).

## Findings

1. **Blocking. An accepted saved quad can become concave before the fan
   fill.** With `view 0 0 32 32 32`, the parser accepts
   `saved-piece 1 -27 -9 11.4 10.798 37 24 -40 40`. It also accepts
   `saved-piece 1 11.4 10.798 37 24 -40 40 -27 -9`, the same boundary
   starting at the next corner. The first draws pixel (15, 14) brown
   `[96, 72, 48]` and the second leaves it background `[24, 24, 24]`.
   The input passes all four strict turn checks, but the fixed-point
   conversion reverses the turn at the second vertex. In screen subpixels
   the corners are (105, 306), (319, 195), (461, 122), (33, 33). The first
   fan uses a diagonal outside the quantized boundary and covers sample
   (248, 232) with both triangles. The cyclic shift uses the interior
   diagonal. There is only one item, so painter order has no effect. The
   original concave and crossed inputs are now refused, but that check
   does not establish the fan's precondition for accepted geometry.
   Preserve the polygon through quantization or handle the resulting
   boundary, and assert coverage through the parse/build/render path for
   this case.
   (`crates/client-core/src/scenario.rs:243`,
   `crates/client-core/src/scenario.rs:365`,
   `crates/client-core/src/scene.rs:378`,
   `crates/raster2d/src/lib.rs:267`,
   `crates/raster2d/src/lib.rs:505`,
   `docs/evidence/raster2d-v1.md:117`.)

2. **Blocking. A train with an on-screen head can vanish at the game
   and close zooms.** With a 96 × 96 frame centred at (0, 0), the accepted
   `train 1 1 0.25 -46 0 46 0` puts its head at (−23, 0) on a
   92-unit line. It draws nine blue pixels at 8 px/cell and zero at
   both 32 and 64 px/cell. The result is also zero at Z2 and Z3 for
   fractions 0 and 0.2. At 1 it draws 32 and 102 blue pixels at those
   zooms, respectively. In the first 24 units the builder drops the
   locomotive along with the rest of the consist, and the renderer stops
   drawing the head dot at Z2. The evidence describes the vehicle
   truncation, but the zoom table calls for a train at these zooms and the
   scenario accepts the full fraction range. Keep a visible representation
   at an on-screen head when a full first vehicle cannot be placed, and
   assert it at both detailed zooms. The golden scenario starts well past
   this boundary.
   (`crates/client-core/src/scenario.rs:422`,
   `crates/client-core/src/scene.rs:430`,
   `crates/raster2d/src/lib.rs:479`,
   `crates/raster2d/src/lib.rs:589`,
   `crates/raster2d/tests/c4_synthetic.rs:78`,
   `docs/evidence/raster2d-v1.md:120`,
   `docs/evidence/raster2d-v1.md:200`.)
   [Design zoom table and consists](../docs/m9-client-ui.md#L126).

3. **Non-blocking. The close-zoom check can pass with one provenance badge
   absent.** With `view 0 0 64 32 32` and
   `footprint 1 building 0.7 0 0 1.6 1 declared decoded`, I counted two
   grey orientation pixels and zero green extent pixels. The two fixed
   badge locations can clip differently even when the footprint is centred
   on-screen. The unit test and the synthetic zoom test both count the two
   colours together. A centred footprint with room for both badges should
   exercise each colour independently, and the evidence's small-footprint
   rule should allow for a badge disappearing entirely. The orientation and
   extent perturbations at Z2 still exercise both tags.
   (`crates/raster2d/src/lib.rs:565`,
   `crates/raster2d/src/lib.rs:949`,
   `crates/raster2d/tests/c4_synthetic.rs:145`,
   `docs/evidence/raster2d-v1.md:159`.)

4. **Non-blocking. The line evidence overstates which steps are visited.**
   On an 8 × 8 frame, calling `line` with subpixel endpoints `[0, -160]`
   and `[112, -160]` calls the dash predicate eight times and draws zero
   pixels. The walk clips the major coordinate, then `Frame::set` checks
   both axes. The work bound and visible dash phase are correct.
   (`crates/raster2d/src/lib.rs:178`,
   `crates/raster2d/src/lib.rs:305`,
   `docs/evidence/raster2d-v1.md:57`.)

## Verification

- **Round 2, terrain.** The two fractional pans now give land at (3, 4)
  for centre (45.9375, 46) and water at (0, 4) for centre (132.1875, 46).
  The exact diagonal sample at centre (46, 46) gives water. I checked the
  inverse projection against the 92-unit grid and the engine's upper
  triangle and zero-or-NaN corner rule. The water flags come from the
  original heights, before height rounding. The fixture-free comparison
  passed across all five scales and 36 signed pans per scale. The test
  handles exact ties explicitly, where the engine's floating-point
  fractions can disagree with the exact geometric rule. Changing the
  comparison to `u > v` in scratch sources failed the diagonal test.
  (`crates/client-core/src/scene.rs:479`,
  `crates/raster2d/src/lib.rs:370`,
  `crates/raster2d/src/lib.rs:899`,
  `crates/raster2d/tests/terrain_matches_engine.rs:49`.)
  [Engine cell, triangle and water predicates](../crates/engine/src/track.rs#L777).

- **Round 2, Z0 and badges.** The same isolated saved piece gives zero
  saved-track pixels at 1 and 2 px/cell and 256 at 8. An isolated player
  path gives five and nine pixels at the two Z0 scales. The original
  off-screen footprint gives 1,024 background pixels and zero badge
  pixels. Both badges appear on a large footprint, and the badge
  callback now runs only on the footprint fan's covered samples. Finding
  3 records the small-footprint limit. Z1 station markers and train dots,
  the Z2 styles and the Z3 saved-piece boundaries pass the zoom checks.
  (`crates/raster2d/src/lib.rs:500`,
  `crates/raster2d/src/lib.rs:565`,
  `crates/raster2d/src/lib.rs:921`,
  `crates/raster2d/tests/c4_synthetic.rs:101`.)

- **Round 2, saved pieces and grammar.** The original concave quad,
  a crossed quad, three collinear corners and a repeated corner each
  returned `NotConvex { line: 3, slot: 1 }` in isolated scenarios. A
  convex reversed order parsed. Finding 1 concerns the subsequent
  conversion of an otherwise valid quad. Space and tab separated views
  with CRLF parsed, a form feed produced `UnknownLine`, and the trailing
  space on the header produced `NotAScenario`. I replayed `NoView`
  and the extra-height-row diagnostic; both matched the revised location
  convention. Validated arities, finite bounds, enum tokens and duplicate
  IDs give the documented named refusals.
  (`crates/client-core/src/scenario.rs:53`,
  `crates/client-core/src/scenario.rs:258`,
  `crates/client-core/src/scenario.rs:365`,
  `crates/client-core/src/scenario.rs:654`,
  `docs/evidence/raster2d-v1.md:98`.)

- **Round 2, heading and saturation.** In an independent sweep across
  ±64 radians in 0.001-radian steps, the largest axis component error
  was 2.46 × 10⁻¹⁵. Positive heading rotates clockwise on the north-up
  screen. The docs describe the accuracy loss outside the scenario
  domain. The full-range public line from round 2 still paints eight
  pixels after coordinate saturation, which the evidence now allows.
  A degenerate triangle and an off-frame triangle invoked no shader.
  An independently clipped triangle covered 24 samples under either
  winding. The committed extreme-range and dashed clipping assertions
  passed. Making both directions of an edge own ties in scratch sources
  failed the shared-edge coverage counter.
  (`crates/client-core/src/scene.rs:111`,
  `crates/raster2d/src/lib.rs:187`,
  `crates/raster2d/src/lib.rs:211`,
  `crates/raster2d/src/lib.rs:713`,
  `docs/evidence/raster2d-v1.md:62`.)

- **Integer render and golden frame.** Projection, coverage, patterns,
  shading, hashing and PNG encoding on the render path use integers.
  `Camera::new` delegates centre conversion to the scene's fixed-point
  converter. For finite accepted scenarios on x86_64 I found no
  Linux/Windows bit-variation source in Rust's decimal parsing, the
  basic floating-point operations and bounded trigonometric reduction,
  square root, floor, rounding, integer casts, or total sorting over
  fixed-point keys. Terrain and water precede the common track rank,
  then footprints, then trains. Within a rank, the order is descending
  anchor z, then ascending x and id. Saved, player and train variants carry provenance
  in their meaning, and the two footprint tags are independent fields.
  I reproduced
  `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`
  in debug and release on Linux x86_64. I inspected the 256 × 192 PNG,
  independently decoded its pixels and recovered the same SHA-256 from
  the versioned size header and RGBA bytes. Moving elements, rotating
  the footprint, and both tag perturbations passed. Forcing the declared
  orientation style in scratch sources failed the specific retag
  assertion. The corroborated style here uses a synthetic tag. C1
  remains the source of actual front corroboration.
  (`crates/client-core/src/scene.rs:226`,
  `crates/client-core/src/scene.rs:290`,
  `crates/client-core/src/scene.rs:506`,
  `crates/raster2d/src/lib.rs:92`,
  `crates/raster2d/src/lib.rs:539`,
  `crates/raster2d/src/lib.rs:608`,
  `crates/raster2d/tests/c4_synthetic.rs:43`,
  `docs/evidence/raster2d-v1.md:228`.)

- **Dependencies and gates.** Both offline `cargo tree` commands listed
  only workspace crates, including dev dependencies. The client core has
  no graphics or window crate. The Cargo equivalents of fmt, clippy and
  the workspace unit gate passed with a private build target for
  compilation. The fixture-free workspace total was 352 passed and zero
  failed, and the evidence skip regression passed. The GitHub `check`
  job passed. I skipped the optional install-backed gate. The native
  Windows run remains in slice 3.
  [GitHub check](https://github.com/diegoami/rt3engine/actions/runs/47438972010/job/145411373234).

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
