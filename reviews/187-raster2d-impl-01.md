# PR #187 implementation review, round 1

Revision covered is `7b30b1da083b3c1591c61c1d39862dd84c71347d` on
`render/186-raster2d`. Both `gh pr view 187 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `eb8205024d634da978c58e27c1e82591f2904525`. The pull request and
`git diff --name-only eb8205024d634da978c58e27c1e82591f2904525..HEAD`
returned the same 11 paths.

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

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through Codex as an external
process in a fresh context. Mode is Claude Code, implementation review,
`design: none`. I verified the closing reference to #186 and reviewed its
first-slice scope against milestone 9 claim C4 and the client UI design.
[#187](https://github.com/diegoami/rt3engine/pull/187),
[#186](https://github.com/diegoami/rt3engine/issues/186).

## Findings

1. **Blocking. The declared scenario format admits inputs that panic in the
   parser or renderer.** After a valid header and view,
   `terrain 9223372036854775808 2` panics at the parser's unchecked
   `rows * cols` before it can return the promised `TerrainRows` for the
   missing heights. A view of `4294967295 × 4294967295` parses, then
   panics computing RGBA capacity. An 8 px/cell view and
   `player-path 0 0 0 10000000000000000 0` parse, then panic in projection
   before clipping. A 2 × 2 field with rows `-1e20 1e20` and `1 1`
   parses, then panics subtracting the saturated fixed heights. The public
   triangle routine also panics for `[[i64::MIN, 0], [i64::MAX, 0], [0, 20]]`
   because the coordinate differences are computed before the i128
   conversion. All five failures reproduced in the checked Linux build.
   The format needs checked size and numeric limits that cover the entire
   rendering path, or arithmetic and allocation handling that support the
   documented inputs. Clamping a triangle's pixel iteration bounds leaves
   the preceding projection and area arithmetic exposed.
   (`crates/client-core/src/scenario.rs:120`,
   `crates/client-core/src/scenario.rs:208`,
   `crates/client-core/src/scenario.rs:232`,
   `crates/client-core/src/scene.rs:388`,
   `crates/raster2d/src/lib.rs:65`,
   `crates/raster2d/src/lib.rs:85`,
   `crates/raster2d/src/lib.rs:113`,
   `crates/raster2d/src/lib.rs:135`,
   `crates/raster2d/src/lib.rs:243`,
   `docs/evidence/raster2d-v1.md:73`,
   `docs/evidence/raster2d-v1.md:87`.)
2. **Blocking. A line wholly outside the frame still walks its full
   length.** On an 8 × 8 frame, a horizontal line from screen pixel
   1,000,000 to 2,000,000 invoked the step callback 1,000,001 times and
   drew nothing. This path is used by player track and footprint outlines.
   The scenario format allows endpoints many orders of magnitude farther
   away even when projection succeeds. Frame bounds must also bound the
   line work. Partially visible dashed lines need to retain their dash
   phase from the original start.
   (`crates/raster2d/src/lib.rs:103`,
   `crates/raster2d/src/lib.rs:180`,
   `crates/raster2d/src/lib.rs:270`,
   `crates/raster2d/src/lib.rs:295`.)
3. **Blocking. The painter key permits file order to decide visible
   overlap.** The parser accepts two footprints with slot 1 and identical
   geometry, one `declared declared` and one
   `corroborated decoded`. Swapping their records changed the hash from
   `635d41db…af9ab` to `2f3618fe…cad7ea`. Their keys compare
   equal, so the stable sort keeps file order despite the stated total
   order. There is also a mismatch when anchors coincide across the two
   track variants. The key compares the variant before the slot or path
   number. The train anchor is documented as its head but uses the first
   quad corner, on the side of the vehicle's back. Settle the identity
   and anchor rules in the builder and format, and exercise overlapping
   objects tied in Z. Removing both the X and ID keys in a scratch copy
   left every client-core and raster2d test green.
   (`crates/client-core/src/scenario.rs:306`,
   `crates/client-core/src/scene.rs:280`,
   `crates/client-core/src/scene.rs:223`,
   `crates/client-core/src/scene.rs:235`,
   `crates/client-core/src/scene.rs:362`,
   `crates/client-core/src/scene.rs:422`,
   `crates/client-core/src/scene.rs:477`,
   `crates/raster2d/tests/c4_synthetic.rs:77`,
   `docs/evidence/raster2d-v1.md:100`.)
4. **Blocking. The terrain diagonal can show land where the engine
   treats the point as water.** For a 2 × 2 heightfield with rows
   `10 0` and `10 10`, draw an 8 × 8 frame centred at (46, 46) at
   8 px/cell. Pixel (3, 4) samples the cell's exact SW–NE diagonal
   and renders as land. The engine's `u >= v` selects the triangle
   through the south-east zero vertex, so the corresponding point is
   water. The cell split and each triangle's water predicate are correct
   away from the boundary. The raster tie rule assigns the diagonal to
   the opposite triangle. A mixed land/water cell with pixel centres
   on its diagonal would catch the discrepancy while checking one owner
   per sample.
   (`crates/raster2d/src/lib.rs:122`,
   `crates/raster2d/src/lib.rs:153`,
   `crates/raster2d/src/lib.rs:235`,
   `docs/evidence/raster2d-v1.md:105`.)
   [Engine triangle and water rule](../crates/engine/src/track.rs#L788-L839).
5. **Blocking. Scenario headings can fall outside the working range of
   quarter-turn reduction.** The format accepts any finite radians and
   the builder passes them directly to `sin_cos`. The reducer subtracts
   a large rounded multiple of π/2 and loses the remainder. For
   `1e20` radians it returned `(0.0, 1.0)` in a scratch probe. The
   reference values are approximately `(-0.64525, 0.76397)`. The
   authored footprint therefore renders at heading zero. The design
   calls for a heading taken modulo 2π, and the known-angle tests cover
   ordinary stored-heading magnitudes. Define and enforce a bounded
   heading input contract, or make reduction accurate over the range
   the format admits.
   (`crates/client-core/src/scenario.rs:308`,
   `crates/client-core/src/scene.rs:54`,
   `crates/client-core/src/scene.rs:317`,
   `crates/client-core/src/scene.rs:434`,
   `docs/evidence/raster2d-v1.md:56`,
   `docs/evidence/raster2d-v1.md:84`.)
6. **Blocking. The projection scales with zoom, but the drawn objects do
   not follow the design's zoom table.** The renderer draws footprint
   polygons and train consists at every scale. For the committed scene
   at Z1, removing the house changed 20 pixels. The design calls for
   station markers and train dots at Z1 and introduces all-building
   footprints and consists at Z2. Z3 also specifies piece boundaries,
   while saved pieces use the same solid fill at every scale. The zoom
   test checks projection alone. Issue #186 excludes Z0 fitting and
   labels. It still references the section that defines the zoom display
   rules for the scene primitives.
   (`crates/client-core/src/scene.rs:378`,
   `crates/raster2d/src/lib.rs:287`,
   `crates/raster2d/src/lib.rs:341`,
   `crates/raster2d/src/lib.rs:483`.)
   [Design zoom table](../docs/m9-client-ui.md#zoom-levels-declared-tuned-in-the-owners-c6-session).
7. **Non-blocking. The documented grammar and diagnostic wording are
   stricter than the parser.** A header with a trailing space and a
   tab-separated `view` line both parsed. The evidence says the first
   line is exact and tokens are separated by spaces. It also promises
   line numbers for malformed input, while `TerrainRows` carries only
   counts. An extra row after a complete two-row terrain reports that
   zero rows were expected and one followed, because the active terrain
   state has already been cleared. The refusal test pins that misleading
   count. Whitespace itself is unambiguous. Document the accepted
   whitespace and report the offending extra row or the missing rows
   with the correct location and counts.
   (`crates/client-core/src/scenario.rs:57`,
   `crates/client-core/src/scenario.rs:82`,
   `crates/client-core/src/scenario.rs:162`,
   `crates/client-core/src/scenario.rs:244`,
   `crates/client-core/src/scenario.rs:261`,
   `crates/client-core/src/scenario.rs:429`,
   `docs/evidence/raster2d-v1.md:73`,
   `docs/evidence/raster2d-v1.md:87`.)

## Verification

- **Golden frame and provenance.** The fixture-free test matched SHA-256
  `e3415867fa9c16c869e162f359da57b4fe5873827811b3d3a62c2c3fc0aac194`
  on Linux x86_64 in both debug and release. I inspected the 256 × 192
  PNG. The two structures, solid saved track, hatched player track and
  train are visible. Footprint orientation selects dashed/no notch or
  solid/notch, and extent independently selects the fill hatch. The
  corroborated tag in this scenario exercises a synthetic style. Front
  corroboration from original assets belongs to C1. Forcing all
  footprints to use the declared orientation in scratch sources failed
  the golden hash and the orientation-retag assertion. The committed
  perturbation test also passed for both footprint positions, heading,
  saved track, player track, train position, extent and terrain height.
  The hash includes the documented version and dimensions before RGBA.
  (`crates/raster2d/src/lib.rs:292`,
  `crates/raster2d/src/lib.rs:307`,
  `crates/raster2d/src/lib.rs:366`,
  `crates/raster2d/tests/c4_synthetic.rs:28`,
  `crates/raster2d/tests/c4_synthetic.rs:37`.)
- **Arithmetic and coverage.** The render path takes a fixed-point
  scene and camera and uses integer projection, shading, fills and lines
  throughout. The convenience constructor `Camera::new` converts a
  floating-point world centre through `client_core::scene::fixed_point`
  before rendering. For the committed inputs I found no Linux/Windows
  x86_64 bit-variation source in Rust decimal parsing, the explicit
  non-fused f64 arithmetic, square root, floor, round, casts, or fixed
  integer sorting keys. The heading test confirms the sign and ordinary
  angle range. The sort can still depend on file order for equal keys,
  as shown above. A scratch coverage probe confirmed reversed winding,
  clipping of a partially visible triangle and no pixels from a
  wholly off-screen triangle at ordinary coordinates. Changing the fill
  to include every edge failed the shared-edge test, which counts draws
  rather than comparing opaque overdraw. The committed degenerate and
  five-scale north-up projection tests passed.
  (`crates/client-core/src/scene.rs:39`,
  `crates/client-core/src/scene.rs:54`,
  `crates/client-core/src/scene.rs:268`,
  `crates/client-core/src/scene.rs:422`,
  `crates/client-core/src/scenario.rs:120`,
  `crates/raster2d/src/lib.rs:51`,
  `crates/raster2d/src/lib.rs:130`,
  `crates/raster2d/src/lib.rs:441`.)
- **Dependencies, gates and slice scope.** Both offline Cargo trees have
  only workspace crates, with no graphics or window dependency in
  client-core and no external dependency in raster2d. Local `make fmt`,
  `make clippy`, fixture-free `make test` and `git diff --check`
  passed. The workspace reported 338 tests passed and the evidence skip
  regression passed. The optional install-backed gate was skipped.
  GitHub returned the PR target and closing reference, but subsequent
  CI queries could not connect, so I could not verify the remote gate.
  The session scene and #149 pose checks, offscreen CLI and native
  Windows hash, and live-window evidence belong to slices 2–4.
  The review used a private Cargo target and scratch sources for mutations.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Six blocking findings remain.
