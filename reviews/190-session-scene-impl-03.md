Revision `2196c3b1c509e630930d88c06aaf4955d5b6287d`, PR #190, branch `render/189-session-scene`.
Reviewer GPT-6.2 Sol (`gpt-6.2-sol`), external Codex review in Claude Code mode, round 3.
The head and all 15 paths from `gh pr view 190 --json headRefOid,files` matched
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
- `reviews/190-session-scene-impl-02.md`

## Findings

1. **blocking** — A completed train can still quantize one step short of its
   last anchor, contrary to #189's endpoint acceptance check. The round 2
   fixture now passes and `placed_train` supplies exactly 1 at the end
   (`crates/client-core/src/session_scene.rs:258–269`). In `point_along`,
   `at == walked + len` can still yield `at - walked < len` after rounding,
   so the endpoint branch is missed (`crates/client-core/src/scene.rs:376–398,479–487,514–518`).
   I reproduced this through `Movement → placed_train → scene::build` with
   three convex parallelograms. Their four consecutive vertical edges are
   30 units high and centred at `(-14.96875, 82.125)`, `(15.03125, 95.375)`,
   `(45.03125, 110.3125)` and `(75.03125, 82.8125)`. The adjacent quads share
   each interior edge exactly and each anchor is its quad's centroid. With
   `at_end = true`, fraction 1 and no fallback, the last anchor
   `(60.03125, 96.5625)` quantizes to `[961, 1545]`, but the scene gives
   `[960, 1545]`. Comparing against the cumulative segment endpoint before
   subtracting fixed this probe in a temporary copy. Keep the existing
   summed-fraction regression and cover this second boundary case.

2. **non-blocking** — The evidence's unqualified `position()` compatibility
   claim misses the negative-distance one-point case
   (`docs/evidence/raster2d-v1.md:466–471,529–535`). In a side-by-side run with
   the merge base, a one-point path at distance `-1.0` panicked before and
   now returns the point (`crates/engine/src/movement.rs:294–303,333–338`).
   The new result is sensible. Qualify the claim so it describes normal
   movement and the coordinates returned by both revisions.

3. **non-blocking** — The public pose can return a NaN fraction. A two-point
   path from `[0.0; 3]` to `[f64::INFINITY, 0.0, 0.0]` passes
   `Path::from_points` (`crates/engine/src/movement.rs:174–193`). With
   `distance = f64::NEG_INFINITY`, I reproduced `Pose { segment: 0, fraction: NaN,
   at_end: false }` at `:304–325`. The calculation divides an infinite
   numerator by an infinite leg length, and the clamp preserves NaN despite
   the documented range at `:217–218`. This requires malformed movement
   input. Document the finite-path precondition or enforce the promised range.

4. **non-blocking** — Two evidence references need correction.
   `docs/evidence/raster2d-v1.md:265–269,537–541` dates the re-pin to round 1.
   Round 1 reviewed `3b76631` with the old hash. The re-pin landed in
   `80aff41`, the fix following round 1, and the owner accepted it after
   round 2. The hash and the reported three pixels are correct. The badge's
   colour accessibility rule is in design section 7
   (`docs/m9-client-ui.md:659–660`). The evidence and the glyph doc point to
   section 4 (`docs/evidence/raster2d-v1.md:238–245`,
   `crates/raster2d/src/lib.rs:349–353`).

## Verification

- **#189 pose and scene.** The fixture-free design pair draws the head at
  `(25, 100)`, versus legacy components `(25, 10)`, and its straight end at
  `(40, 100)`. A gapped pair draws the straight leg and carries
  `NoSharedEdge` through the real session adapter. The geometry test also
  detects a gap smaller than one fixed-point step
  (`crates/client-core/tests/session_scene.rs:77–107,179–199,254–294`).
  Saved record order preserves graph indices and slots. Only built vertices
  read the path coordinates as world coordinates. Saved legs use centres
  and the exact shared-edge midpoint, with precedence `NotConvex`,
  `AnchorOutside`, then `NoSharedEdge`. The adapter adds earlier world leg
  lengths once, applies the fraction to the head's own leg and uses that
  leg's badge (`crates/client-core/src/session_scene.rs:65–85,129–242`).
  The scene contains terrain, measured saved quads, committed player
  paths and both running trains (`:284–322`). A scratch probe confirmed
  straight mixed and built-only legs, one-point placement, and omission of
  a train referencing missing saved geometry. The save decoder rejects
  non-finite fields (`crates/rt3-kit/src/rail.rs:395–414`).
- **Movement and facing.** Compared `position()` to the merge base with
  bitwise coordinate assertions. The 58 matching cases covered ordinary
  legs, signed zero, repeated points, cumulative ties, the endpoint,
  overshoot, and NaN distance or positive infinity on finite paths. The
  two differences were negative distances on one-point paths (finding 2).
  An interior tie chooses the first matching leg. A reached endpoint
  selects the last leg and fraction 1 even if the last leg has zero
  length. A one-point path uses fraction 0. `Path::from_points` rejects
  empty input, and directly constructing an empty `Path` still leaves
  `position()` without an element to return
  (`crates/engine/src/movement.rs:174–193,294–359`,
  `crates/engine/tests/movement.rs:252–315`). The bend geometry now gives
  the locomotive a front quad facing along the final leg and counts all
  its quads before deciding whether to draw the head dot
  (`crates/client-core/src/scene.rs:401–415,489–513,764–796`,
  `crates/raster2d/src/lib.rs:628–652`). Exact endpoint placement remains
  open in finding 1.
- **#189 populated save and badges.** Both fixture variables were set.
  I confirmed 12 player samples five ticks apart by tightening the count
  in a temporary copy. Every leg of the player's saved route had an exact
  shared edge. The test identified both trains by ID and checked each
  sampled head against its own leg's quads within one fixed-point step,
  with no fallback. Removing the competitor failed the lookup for its ID
  (`crates/client-core/tests/session_scene.rs:300–393`). At Z2 and Z3 the
  fallback badge renders as a hollow magenta square, an orange X or a cyan
  plus, according to reason. I compared the rendered masks and RGB values
  with independent expectations at both zooms. The committed frame test
  catches reasons sharing a colour or a shape
  (`crates/raster2d/src/lib.rs:53–66,349–374,650–658,1073–1141`).
- **#188 and golden frame.** All polygon fill callers use nonzero winding
  and half-open crossings, including the footprint notch. The public
  guarantee is limited to the interior of a common edge. Terrain retains
  its cell classification (`crates/raster2d/src/lib.rs:211–280,426–470,541–646`).
  Restoring the old triangle rule failed the mixed triangle/quad test.
  Both reverse orders added by #188 are exercised, with and without a
  player path (`crates/raster2d/tests/c4_synthetic.rs:93–146`). I rendered
  the unchanged synthetic scenario at the base and head. Both hashes
  matched their respective pins. Exactly `(118, 68)`, `(118, 72)` and
  `(120, 72)` differed, each losing or gaining the car colour. Removing
  the last car made the two frames hash identically. The fixture-free
  golden and perturbation tests passed at head with
  `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.
  The re-pin follows the owner's decision in PR #190 and the amended
  done-when in #189. Native Windows and live-window evidence are later C4
  work (`docs/evidence/raster2d-v1.md:575–582`).
- **Mutations and dependency.** I replayed all seven slice 2 mutations, all
  six round 1 fix mutations and all three round 2 fix mutations listed in
  `docs/evidence/raster2d-v1.md:543–570`. Each failed its intended assertion.
  Removing the new `point_along` endpoint branch alone left the committed
  bent-route test green. That test catches the `placed_train` regression,
  and finding 1 supplies the remaining case. I restored and touched the
  mutated sources in temporary copies and verified they matched the
  reviewed files byte for byte. I did not replay the earlier slice's
  historical mutations. The direct `rt3-kit` dependency is justified by
  decoding saved geometry at the adapter boundary. The normal dependency
  tree, manifest pin and evidence reflect that it is a workspace crate
  already reached through `engine`
  (`crates/client-core/Cargo.toml:8–10`,
  `crates/client-core/tests/track_tool.rs:1046–1063`,
  `docs/evidence/client-core-v1.md:27–42`).

## Gates

- `CARGO_TARGET_DIR` pointed to this worktree's `target` for `make fmt`,
  `make clippy` and `make test`. Formatting and clippy passed.
- `make test` returned 2. Three observer integration tests could not
  obtain a loopback address, and opening an IPv4 socket returned
  `Operation not permitted` in this sandbox. I reproduced all three
  failures on the merge base. The observer's wrong-map rejection passed
  on both revisions. The full gate remains unverified in a network-capable
  environment.
- `RT3_HOME` and `RT3_TRACK_SAVE` were set. The install-backed workspace
  checks reached by the main run executed, including populated-save train
  placement, shipped maps and formats, and saved-route boot. I ran
  `make evidence-check` and `make evidence-skip-test` separately. Both
  passed, including the installation artifacts and the populated
  save-entry check. Optional original-save and controlled-save checks
  self-skipped where they require the unset `RT3_SAVE`, `RT3_CONTROL_SAVE`
  or `RT3_CONTROL_SAVE_2`.
- I ran the seven CLI integration suites after the observer separately.
  They reported 42 passes, including the install-backed checkpoint and
  resume checks. All six workspace doctests passed separately.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
