# PR #190 implementation review, round 4

Revision `9c7073c782b975f62deedad9fdbb09b54c3533e7`, branch `render/189-session-scene`.
Reviewer GPT-6.2 Sol (`gpt-6.2-sol`), external Codex review in Claude Code mode.
The PR's `headRefOid` and 16 `files` returned by `gh pr view 190` in JSON
match `git rev-parse HEAD` and the file list from
`git diff --name-only 884ef7808e3d7e4bde89ef76fc7235d5058a557c..HEAD`.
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
- `reviews/190-session-scene-impl-02.md`
- `reviews/190-session-scene-impl-03.md`

## Findings

1. **blocking** — The fallback reason glyphs miss the design's 4.5:1
   contrast minimum on ordinary terrain (`docs/m9-client-ui.md:649–660`).
   The badge is the visible indication of why the train can be off its
   track (`:240–245`). The renderer paints the glyph directly over the
   scene (`crates/raster2d/src/lib.rs:53–65,354–373,650–657`).
   I rendered the three reasons at Z2 and Z3 over flat land and compared
   the changed pixels with the frame rendered without the badge.
   Against land RGB `[96, 140, 72]` the contrast ratios at both zooms were
   1.06:1 for the hollow square, 1.32:1 for the X and 2.09:1 for the plus.
   The committed test uses a scene without terrain and checks pixel
   counts and distinct shapes (`:1074–1140`). Give the three distinct
   glyphs a contrasting background or treatment and assert the resulting
   contrast over terrain.

2. **non-blocking** — Interior leg boundaries can still round one fixed
   step away from the anchor. `train_placement` adds lengths grouped by
   leg and `placed_train` divides by the full line length
   (`crates/client-core/src/session_scene.rs:227–242,258–269`).
   Multiplying that fraction back in `crates/client-core/src/scene.rs:485–493`
   need not recover the exact cumulative distance that `point_along`
   compares at `:392–399`. A fixture-free four-piece route with 30-unit
   vertical edges centred at `(0.03125, 97)`, `(30.03125, 88.78125)`,
   `(60.03125, 114.78125)`, `(90.03125, 100.53125)`, and
   `(120.03125, 105.6875)` gave pose `(1, 1.0, false)` with no fallback.
   The grouped distance was `71.8577744631213` and the cumulative vertex
   distance was `71.85777446312132`. The head was `[1200, 1723]`, one
   sixteenth of a world unit short of the fixed-point anchor
   `[1201, 1723]`. The anchor is on a rounding boundary. The explicit path-end cases in #189 pass.

3. **non-blocking** — The evidence overview still says
   “`Movement::position()` is unchanged”
   (`docs/evidence/raster2d-v1.md:467–472`). The accurate qualification
   appears later at `:534–544`. A negative distance on a one-point path
   panicked at the base and returns the sole point now. Carry that
   qualification into the overview. At `:543–544`, the infinite-leg
   example gives fraction zero for the indeterminate division in the
   test. At a reached endpoint the fraction is one
   (`crates/engine/src/movement.rs:304–325`).

## Verification

- **#189, normal scene path.** The fixture-free design pair lands at
  `(25, 100)` while the corresponding legacy components are `(25, 10)`.
  The straight endpoint lands at `(40, 100)`. A gapped pair follows its
  straight leg with `NoSharedEdge` through the real session adapter.
  The bent and unequal-length tests check the shared midpoint and that the
  fraction applies to the head's own leg
  (`crates/client-core/tests/session_scene.rs:77–107,190–245,302–340,444–503`).
  Saved record order preserves graph indices and slots. Only built vertices
  read their movement path point as world coordinates, and a leg with either
  endpoint built is straight. An overlapping-fault probe confirmed
  `NotConvex` takes precedence over `AnchorOutside`, which takes precedence
  over `NoSharedEdge`. The sub-step gap gets a badge. A running train whose
  route references missing geometry is omitted without a panic. The adapter
  includes world terrain, measured saved quads and committed player paths.
  The saved-footprint decoder rejects non-finite fields
  (`crates/client-core/src/session_scene.rs:61–85,129–205,279–323`,
  `crates/rt3-kit/src/rail.rs:395–414`).
- **Movement and the round 3 endpoint.** I matched the piece IDs and all
  coordinate bits against the base on 70 multi-point cases, including
  repeated points, zero-length legs, end and overshoot, negative and signed
  zero distances, and non-finite inputs. A one-point path is at its sole
  point, including the negative-distance exception above. The constructor
  rejects empty input. A manually constructed empty path still has no
  element for `position()` to return, as on the base. The first matching
  leg wins interior ties. At the endpoint the pose uses the last leg
  with fraction one. A NaN distance on a finite
  path selects the endpoint via `f64::min` in both revisions. The
  infinite-leg NaN guard passes its regression test (`crates/engine/src/movement.rs:169–195,292–367`,
  `crates/engine/tests/movement.rs:252–320`). At a distance equal to a
  vertex's cumulative end, `point_along` returns the stored vertex before
  subtracting the walked distance. The sum uses the same order as
  `line_length` for the clamped scene line. This applies to every exact
  cumulative vertex distance, including the last. Both prior bent-route
  endpoint regressions pass. The locomotive's front quad follows the final
  segment, and all its quads count when deciding whether to draw the head dot
  (`crates/client-core/src/scene.rs:376–427,485–525,768–802`,
  `crates/client-core/tests/session_scene.rs:109–187`,
  `crates/raster2d/src/lib.rs:628–652`).
- **Populated save and badges.** Both fixture variables were set. The test
  selects each train by ID and checks its head against its own leg's quads
  within 1/16 unit, with no fallback. A tightened count confirmed 12 player
  samples and 10 competitor samples. The test also checks exact shared
  edges along the player's route. With both variables unset the test reported
  its skip. The hollow square, X and plus are drawn in distinct colours
  at both zooms (`crates/client-core/tests/session_scene.rs:347–440`,
  `crates/raster2d/src/lib.rs:349–374,650–658,1073–1141`). Finding 1
  covers their visibility over terrain.
- **#188 and golden frame.** Triangles, quads and the footprint notch all
  reach the nonzero-winding polygon fill. Its half-open crossing rule gives
  single ownership of samples in the interior of a common edge between
  adjacent polygons. The public docs qualify shared corners. Terrain uses cell classification.
  The integration test draws all eight corner orders, including the two
  added reverse orders, with and without a player path
  (`crates/raster2d/src/lib.rs:211–280,426–470,541–646`,
  `crates/raster2d/tests/c4_synthetic.rs:93–146`). Independent renders at
  base and head matched their respective pins. Exactly `(118, 68)`,
  `(118, 72)` and `(120, 72)` changed, each losing or gaining the car
  colour. The fixture-free frame and perturbation tests pass at
  `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.
  The owner accepted the re-pin after round 2 and amended #189. The evidence
  correctly dates the change to `80aff41`, the fix after round 1, and
  cites design section 7 for the glyphs
  (`docs/evidence/raster2d-v1.md:238–245,265–270,546–551`).
- **Mutation evidence.** I replayed the seven slice 2 mutations, the six
  round 1 mutations, the three round 2 mutations and the two round 3
  mutations in `docs/evidence/raster2d-v1.md:553–587` in a temporary
  checkout. Each tripped an intended assertion. The restored subtract-first
  locator gave `[960, 1545]` where the last anchor is `[961, 1545]`, and the
  unguarded infinite-leg division returned NaN. The zero-fraction endpoint
  mutation was caught by the movement assertion. The old triangle tie rule
  failed the mixed quad/triangle test. Restoring chord placement also failed
  the golden check and reproduced the base hash. I restored and touched the mutated
  files and checked their contents. The earlier slice's historical mutation
  runs were outside this replay.
- **Dependency.** The normal dependency tree is `engine` and `rt3-kit`.
  Both are workspace crates, and `rt3-kit` was already reachable through
  `engine`. Promoting it from a dev-dependency gives the scene adapter
  access to the existing saved-footprint decoder. The manifest pin and
  evidence record the reason (`crates/client-core/Cargo.toml:8–10`,
  `crates/client-core/tests/track_tool.rs:1046–1063`,
  `docs/evidence/client-core-v1.md:27–42`).

## Gates

- With `CARGO_TARGET_DIR` set to this worktree's `target`, `make fmt` and
  `make clippy` passed. `make test` returned 2 after three tests in the
  observer suite could not get a loopback address. Opening or binding an
  IPv4 loopback socket in this sandbox returned `Operation not permitted`.
  The same three tests failed on the merge base, where the wrong-map
  rejection also passed. A green run of the full gate requires an
  environment with loopback access.
- `RT3_HOME` and `RT3_TRACK_SAVE` were set. The install-backed workspace
  checks reached by the main run executed, including populated-save
  train placement, shipped maps and formats, and saved-route boot.
  I ran `make evidence-check` and `make evidence-skip-test` separately.
  Both passed, including the installation artifacts and populated
  save-entry check. The optional save inventory, controlled-save
  inventory and controlled-save diff skipped because `RT3_SAVE`,
  `RT3_CONTROL_SAVE` and `RT3_CONTROL_SAVE_2` were unset.
- I ran the seven CLI integration suites after the observer separately.
  All 42 tests passed, including the install-backed checkpoint and
  resume checks. All six workspace doctests passed.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
