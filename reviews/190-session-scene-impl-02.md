# PR #190 implementation review, round 2

Revision `80aff41a0f5e2135a73679f052964c14bea8635e`, branch `render/189-session-scene`.
Reviewer GPT-6.2 Sol (`gpt-6.2-sol`), external Codex review in Claude Code mode.
The head and all 14 paths from `gh pr view 190 --json headRefOid,files` match
`git rev-parse HEAD` and `git diff --name-only 884ef7808e3d7e4bde89ef76fc7235d5058a557c..HEAD`.
The base came from `git merge-base origin/main HEAD`.

- `crates/client-core/Cargo.toml`
- `crates/client-core/src/lib.rs`
- `crates/client-core/src/scenario.rs`
- `crates/client-core/src/scene.rs`
- `crates/client-core/src/session_scene.rs`
- `crates/client-core/tests/session_scene.rs`
- `crates/client-core/tests/track_tool.rs`
- `crates/engine/src/movement.rs`
- `crates/engine/tests/movement.rs`
- `crates/raster2d/src/lib.rs`
- `crates/raster2d/tests/c4_synthetic.rs`
- `docs/evidence/client-core-v1.md`
- `docs/evidence/raster2d-v1.md`
- `reviews/190-session-scene-impl-01.md`

## Findings

1. **blocking** — The fallback reason still depends entirely on colour. The
   #149 contract calls for a “badge naming the reason”
   (`docs/m9-client-ui.md:240–245`), and the design says “Colour is never the
   only channel” (`:659–660`). The mapping in `crates/raster2d/src/lib.rs:53–64`
   picks three distinct colours, but `:623–629` draws each in the same 3 × 3
   square. I rendered each reason at Z2 and Z3 and compared the changed pixel
   positions against the no-badge frame. All three reasons changed the same
   nine positions at each zoom. The colour-count test at `:1045–1085` verifies
   the mapping and leaves the design requirement untested. Give the player a
   way to identify each reason without relying on hue alone. Round 1 finding 1
   remains open.

2. **blocking** — The no-fallback scene changes the C4 golden hash despite the
   explicit done-when in #189. `crates/raster2d/tests/c4_synthetic.rs:15`
   replaces `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`
   with `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.
   I rendered the unchanged synthetic scenario at the merge base, round 1 and
   this revision. The first two buffers match. Round 2 changes exactly
   `(118, 68)`, `(118, 72)` and `(120, 72)` in zero-based frame coordinates.
   One pixel loses the last car's yellow and two gain it. Rendering with the
   last car omitted confirms that neither of the other vehicles owns these
   pixels. Restoring chord placement alone in
   `crates/client-core/src/scene.rs:399–409,497–506` reproduces the old hash.
   The bend correction is justified by the last-leg facing requirement, and
   `docs/evidence/raster2d-v1.md:527–530` describes its pixel impact accurately.
   C4's hash-and-perturbation test passes with the new hash. The re-pin still
   needs to be reconciled with #189's acceptance condition. Preserve the hash
   or record the owner's decision to change that condition. The PR body's
   bullet still says the hash is unchanged.

3. **non-blocking** — A bent route can put a completed train one fixed-point
   step short of the quantized last anchor. `crates/client-core/src/session_scene.rs:227–251`
   sums the completed distance per leg, then divides by the independently
   summed, flattened line length. It never uses `pose.at_end` to return the
   exact endpoint. `crates/client-core/src/scene.rs:376–393,474–482,509–513`
   interpolates the result before rounding. I reproduced this with 30-unit
   squares centred at `(0, 100)`, `(30, 100)`, `(60, 100)` and inside anchors
   `(-8.96875, 104.0625)`, `(33.84375, 108.40625)`, `(52.71875, 104.375)`.
   At the engine endpoint with no fallback the scene fraction was
   `0.9999999999999998`. The head was `[843, 1670]`, one sixteenth of a
   world unit short of the quantized last anchor at `[844, 1670]`.
   The straight case at `crates/client-core/tests/session_scene.rs:108–119`
   does not expose it.

4. **non-blocking** — The public fill documentation still promises single
   ownership at shared corners. `crates/raster2d/src/lib.rs:219–225` says
   “exactly one draws a sample on it,” while
   `docs/evidence/raster2d-v1.md:200–209` correctly limits that guarantee to
   the interior of a common edge of adjacent polygons. I filled a quad and
   triangle on opposite sides of the subpixel edge from `[24, 8]` to
   `[24, 40]`; neither shaded the sample at the latter endpoint. Match the
   public documentation to the evidence.

5. **non-blocking** — The competitor path works but the committed session
   checks allow it to disappear. Removing the competitor entry in
   `crates/client-core/src/session_scene.rs:265–268` left all ten
   `session_scene` tests green with both fixture variables set. The
   install-backed check at `crates/client-core/tests/session_scene.rs:313–349`
   correctly selects the player, and the fixture-free pair at `:244–270`
   expects one train. A temporary install-backed assertion verified 20
   competitor samples under the separate ID, with each head on one of its
   own leg's two quads. This covers the requested behavior in review and
   identifies an assertion the committed suite lacks.

## Verification

- **#189 pose and scene.** Saved indices map to decoded geometry in graph
  record order, retaining the slots. Saved centres use the decoded anchors.
  Built vertices use their path coordinates and their legs are straight.
  `world_leg` checks `NotConvex`, then `AnchorOutside`, then `NoSharedEdge`
  and otherwise passes through the exact shared-edge midpoint
  (`crates/client-core/src/session_scene.rs:65–85,129–205`). The head's
  fraction applies only to its own world leg, with previous leg lengths
  added once (`:217–255`). No saved-train placement uses the interpolated
  legacy point. The adapter includes the terrain, saved quads, committed
  paths and both running trains (`:263–301`). An empty `SavedTrack` omitted
  the affected train without a panic. The decoder rejects a malformed or
  non-finite footprint instead of shifting the record indices.
- **#189 fixture-free and populated save.** The fixture-free checks show
  `(25, 100)` instead of legacy `(25, 10)`, the straight path endpoint at
  `(40, 100)`, and straight fallback geometry with `NoSharedEdge` on a gap
  (`crates/client-core/tests/session_scene.rs:89–119,169–181,233–241`).
  I tightened the install-backed count in a temporary copy and confirmed
  all 12 player checks, five ticks apart. The route's legs all had exactly
  shared edges, the player was selected by ID, and each sampled head was
  in its leg's quads within the test's 1/16-unit tolerance
  (`:278–349`). The exact-equality change, production fallback
  propagation and ID selection resolve round 1 findings 4–6.
- **Movement and bend.** The merge-base `position()` and this revision
  returned identical piece IDs and coordinate bits in a side-by-side
  comparison of one-point, regular, all-zero, and mixed-length paths. The
  cases included zero-length ties, signed zero, endpoints, overshoot,
  negative distances on multi-point paths, and NaN and positive infinity on
  finite paths, which select the endpoint. `Path::from_points` rejects
  empty input. `pose()` selects the first matching leg at an interior
  tie. At the end it selects the last leg with fraction 1 even if that
  leg has zero length. A one-point path has fraction 0 at its end.
  The public pose clamps interpolation while `position()`
  uses its old unclamped formula (`crates/engine/src/movement.rs:294–359`),
  resolving round 1 finding 3.
  Setting a negative distance on a one-point path now returns that point,
  where the base panicked. Directly
  constructing an empty `Path` still makes `position()` panic on both
  revisions. The locomotive now follows each leg of
  the bend, its front quad faces along the last leg, and the head-dot
  coverage check uses all locomotive quads
  (`crates/client-core/src/scene.rs:758–787`,
  `crates/raster2d/src/lib.rs:612–621,1089–1139`). This resolves the
  facing defect from round 1 finding 2.
- **#188.** Both triangle and quad callers use the same nonzero winding and
  half-open crossing rule, and the footprint notch calls that same routine
  (`crates/raster2d/src/lib.rs:226–277,541–556`). Restoring the previous
  triangle rule failed `a_triangle_and_a_quad_share_an_edge_like_two_quads`.
  The saved-piece integration test covers all eight starts and directions,
  with and without overlying player track
  (`crates/raster2d/tests/c4_synthetic.rs:116–145`). The evidence scopes the
  polygon tie guarantee correctly and locates movement assertions in the
  integration tests (`docs/evidence/raster2d-v1.md:200–209,519–525`),
  resolving the specific evidence corrections in round 1 finding 7.
- **Mutations and dependency.** I replayed all seven slice 2 mutations and
  all six mutations of the round 1 fixes from `docs/evidence/raster2d-v1.md:532–550`.
  Each failed its intended assertion, including the old chord against
  both the bend test and the golden test. I restored and touched the
  sources in temporary copies. The earlier raster slice's historical
  mutation list was outside this replay. `cargo tree -p client-core --edges
  normal` confirms only `engine` and `rt3-kit`. The latter moved from
  dev-only to direct to call the workspace format decoder
  (`crates/client-core/Cargo.toml:8–10`,
  `crates/client-core/src/session_scene.rs:65–80`), with the reason and
  tree recorded at `docs/evidence/client-core-v1.md:30–42` and the manifest
  pinned at `crates/client-core/tests/track_tool.rs:1046–1063`.

## Gates

- `CARGO_TARGET_DIR` pointed to this worktree's `target` for `make fmt`,
  `make clippy` and `make test`. Formatting and clippy passed.
- `make test` returned 2 after three observer integration tests could not
  obtain a loopback address. This sandbox denied creation of an IPv4 socket
  with `Operation not permitted`. I reran the observer suite on the merge
  base and reproduced the same three failures. The wrong-map rejection
  passed on both revisions. The full gate still needs a network-capable run.
- `RT3_HOME` and `RT3_TRACK_SAVE` were set. The install-backed workspace
  tests reached before the observer suite ran, including the saved-train
  placement and installed map and format checks. I ran `make evidence-check`
  and `make evidence-skip-test` separately. Both passed, including the
  installation checks and the populated save-entry check. The optional
  save inventory, controlled-save inventory and controlled-save diff skipped
  because `RT3_SAVE`, `RT3_CONTROL_SAVE` and `RT3_CONTROL_SAVE_2` were unset.
- I ran the seven CLI integration suites after the observer separately.
  All 42 tests passed, including the install-backed checkpoint and resume
  checks. The workspace doctests passed separately as well.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
