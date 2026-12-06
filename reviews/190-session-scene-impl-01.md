# PR #190 implementation review

Revision `3b766312a3fb39e05168bff7bf8fb12d181b4302`, branch `render/189-session-scene`.
Reviewer GPT-6.2 Sol (`gpt-6.2-sol`), external Codex review in Claude Code mode.
`gh pr view 190 --json headRefOid,files` matched `git rev-parse HEAD` and the file list from
`git diff --name-only 884ef7808e3d7e4bde89ef76fc7235d5058a557c..HEAD`, using `git merge-base
origin/main HEAD`.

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

## Findings

1. **blocking** — The raster badge does not identify the fallback reason. The #149 design calls
   for a “badge naming the reason” (`docs/m9-client-ui.md:240–245`). The scene carries the enum
   (`crates/client-core/src/scene.rs:485–489`), but `crates/raster2d/src/lib.rs:609–614` tests
   only `is_some()` and draws the same magenta square. I rendered identical geometry with each
   of the three variants and compared the full RGBA buffers at Z2 and Z3. All three frames
   matched at each zoom. The badge test at `crates/raster2d/src/lib.rs:1029–1054` checks
   presence for one variant and cannot detect this. The output needs to distinguish the reason
   carried by the scene.

2. **blocking** — A locomotive at the end of a bent path can face across the turn. The design
   specifies facing along the last leg at the end (`docs/m9-client-ui.md:222–235`). The new
   session adapter supplies a whole-path polyline and a scalar head distance
   (`crates/client-core/src/session_scene.rs:233–258`). The scene derives the locomotive axis
   from the chord between its front and back, which can straddle the bend
   (`crates/client-core/src/scene.rs:365–370,455–483`). In a fixture-free probe with valid
   shared edges and anchors `(10, 100) → (40, 100) → (40, 120)`, the head correctly reached
   `(40, 120)` with no fallback. The locomotive pointed from `(36, 100)` to `(40, 120)` instead
   of along `+z`. Its long edge advanced 64 fixed-point units in `x` when the last leg advanced
   zero. The end test at `crates/client-core/tests/session_scene.rs:91–102` checks the head
   coordinate on a straight leg only.

3. **non-blocking** — The bit-for-bit compatibility statement needs a distance invariant. The
   new clamp in `crates/engine/src/movement.rs:315–319` changes the result of `position()` for a
   negative value in the public `distance` field (`:231–232,333–348`). I ran the merge-base and
   head implementations side by side. Half a leg before the start of the design pair, the base
   returned piece 0 at `[-5, 100, -20]` and the head returned piece 0 at `[10, 100, -5]`. The
   discrepancy is outside normal session distances. `docs/evidence/raster2d-v1.md:453–455`
   should qualify the compatibility claim or the engine should preserve the legacy interpolation
   for callers that set the field directly.

4. **non-blocking** — The declared shared-corner tolerance can suppress `NoSharedEdge` for a
   real gap. At `crates/client-core/src/session_scene.rs:110–112,138–146`, endpoints within 0.01
   are treated as equal and the midpoint is taken from the first quad. With 30-unit squares
   centered at `(9.996, 100)` and `(40.004, 100)`, I got a head at fixed-point world `x = 25`,
   between edges at `24.996` and `25.004`, with no fallback. This gap is smaller than the
   scene's fixed-point step and absent on the populated fixture. Qualify the geometric
   containment claim for approximate matches or require a shared edge when classifying disjoint
   quads.

5. **non-blocking** — The fallback tests leave a gap at the production scene boundary. The
   helper at `crates/client-core/tests/session_scene.rs:46–59` assembles its own `TrainInput`.
   `a_fallback_reaches_the_scene` at `:142–151` uses that helper, and the real session tests at
   `:207–234,275–299` exercise only non-fallback routes. A mutation that discarded the reason
   when `crates/client-core/src/session_scene.rs:251–261` built its `TrainInput` passed all
   eight committed session-scene tests with fixtures enabled. A session with a gapped pair would
   cover the missing link.

6. **non-blocking** — The populated-save test should select the player by ID. It uses the
   player's leg to choose the quads (`crates/client-core/tests/session_scene.rs:275–285`) but
   selects the first rendered train via `head` (`:62–69,286`). The scene sorts trains by world
   position before it considers ID (`crates/client-core/src/scene.rs:292–320`). I confirmed the
   first item was the player on all 12 samples of this fixture, including ten with a running
   competitor. A change to the fixture or painter ordering could switch the inspected train
   without changing the assertion.

7. **non-blocking** — The raster evidence describes the tie rule too broadly and mislocates the
   movement tests. `docs/evidence/raster2d-v1.md:200–206` should scope the tie rule to polygon
   fills and to samples in the interior of a common edge between adjacent polygons. At a shared
   edge's excluded endpoint both polygons may omit the sample, and terrain uses cell lookup and
   its exact diagonal rule (`crates/raster2d/src/lib.rs:403–429`). The movement assertions cited
   at `docs/evidence/raster2d-v1.md:497–499` are integration tests in
   `crates/engine/tests/movement.rs:252–294`.

## Verification

- **#189 pose and scene.** The fixture-free design pair lands at `(25, 100)` with legacy `x, z`
  at `(25, 10)`. The end and gap cases place the head at `(40, 100)` and `(27.5, 100)`
  respectively, with `NoSharedEdge` on the gap
  (`crates/client-core/tests/session_scene.rs:72–151`). The bent-leg and unequal legacy-length
  tests verify the shared midpoint and the fraction on its own leg (`:302–362`). The session
  test exercises the normal scene path across ticks (`:207–234`). Saved centres come from
  decoded anchors in record order, with slots retained. Only built vertices use their path
  coordinates, and their legs are straight
  (`crates/client-core/src/session_scene.rs:70–85,163–205`). The fallback precedence is
  `NotConvex`, `AnchorOutside`, then `NoSharedEdge`. Prior world leg lengths are counted once
  and only the head's leg supplies the badge (`:233–248`). The builder takes terrain, measured
  saved quads and committed player paths, and maps each running train through its own pose
  (`:251–307`). A temporary synthetic session probe reached a tick with both trains, checked the
  competitor's separate ID and placement, and confirmed that missing saved geometry omits
  affected trains without a panic. `Path::from_points` rejects the empty input. One-point and
  cumulative ties around a zero-length leg pass the committed movement checks. For normal
  distances the old and new leg selection and interpolation agree, including the direct endpoint
  return. A NaN `distance` on a finite path selects that endpoint in both implementations
  through `f64::min`. The saved footprint decoder rejects non-finite fields.
- **#189 populated save.** `RT3_HOME` and `RT3_TRACK_SAVE` were set and usable.
  `the_saved_train_is_drawn_on_its_pieces` ran and passed. I confirmed all 12 samples, five
  ticks apart, by tightening the count assertion in the temporary copy. Each head was within the
  test's 1/16-unit tolerance of one of its two quads, with no fallback
  (`crates/client-core/tests/session_scene.rs:239–299`).
- **#188 and golden frame.** All polygon fill callers, including the notch, reach `fill_polygon`
  (`crates/raster2d/src/lib.rs:214–265,499–601`). Restoring the previous triangle tie rule
  caused `a_triangle_and_a_quad_share_an_edge_like_two_quads` to fail. The integration test
  includes both missing reverse orders and passes all eight
  (`crates/raster2d/tests/c4_synthetic.rs:129–143`). The fixture-free golden test passed with
  the same baseline constant,
  `4983ca02e04c03fe88c1f7fc49efbcd3d1e2d932180dbd9babda31a07057a670`. Neither the scenario
  fixture nor its expected hash changed.
- **Mutation evidence.** I replayed all seven slice 2 mutations from
  `docs/evidence/raster2d-v1.md:501–504` in a temporary copy. Straightening the leg failed the
  bent-leg and named-fallback tests. Removing `NoSharedEdge`, dropping prior leg lengths,
  returning fraction zero at the end, and removing the badge failed the fallback propagation,
  own-leg fraction, endpoint, and Z2/Z3 badge assertions respectively. Removing either geometry
  guard failed the corresponding named-reason assertion. I restored and touched the mutated
  files and compared them against the reviewed source. The earlier slice's historical mutation
  runs were not replayed.
- **Dependency.** `cargo tree -p client-core --edges normal` confirms `engine` and `rt3-kit`
  only. `rt3-kit` was already a dev-dependency and was promoted to support
  `SavedTrack::from_collection` and its format decoder (`crates/client-core/Cargo.toml:9–11`,
  `crates/client-core/src/session_scene.rs:31–32,66–85`). The manifest pin and evidence record
  the reason (`crates/client-core/tests/track_tool.rs:1046–1063`,
  `docs/evidence/client-core-v1.md:30–42`).

## Gates

- With `CARGO_TARGET_DIR` set to this worktree's `target`, `make fmt` and `make clippy` passed.
- `make test` ran the new session, movement and raster checks successfully, including the
  populated-save and golden-frame tests. It returned 2 after three `rt3ctl` observer tests
  failed to receive a loopback address. Binding `127.0.0.1:0` in this sandbox returned
  `Operation not permitted`. The same three tests failed on the merge base, and the observer's
  wrong-map rejection passed on both revisions. The full gate is unverified in a network-capable
  environment.
- I ran the seven remaining CLI integration suites and the workspace doctests separately. They
  passed, including the install-backed checkpoint and resume tests.
- Because `make test` stopped at the observer suite, I ran `make evidence-check` and `make
  evidence-skip-test` separately with the same target directory. Both passed. The installation
  checks and `RT3_TRACK_SAVE` save-entry check ran. The optional save inventory, controlled-save
  inventory and controlled-save diff checks skipped because `RT3_SAVE`, `RT3_CONTROL_SAVE` and
  `RT3_CONTROL_SAVE_2` were unset.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Two blocking findings remain.
