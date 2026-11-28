## Where I reviewed

- **Revision:** `fc436e21c1d84ba4ffee1c49d518f48b2eb7f0ac`.
- **File list:** `gh pr view 72 --json headRefOid,baseRefOid,files` reports this
  head and base `56fec5f92a13019b95fe87cfc13b7538d5efbbb7`, with exactly one
  changed file: `docs/milestones.md`. `git merge-base main
  fc436e21c1d84ba4ffee1c49d518f48b2eb7f0ac` returns that reported base;
  `git diff --name-only 56fec5f92a13019b95fe87cfc13b7538d5efbbb7..fc436e21c1d84ba4ffee1c49d518f48b2eb7f0ac`
  also returns only `docs/milestones.md`.
- **Reviewer:** GPT-6 Luna (`opencode-go/gpt-6-luna#high`).
- **Mode:** OpenCode implementation review; project slot `design: none`.

## Verification

- C1–C4 cover every M7 ladder task: map, train and economy panels; run
  controls; and the owner-watched run. “Bounded campaign run” is explicitly
  limited to the declared British Isles scenario and 24-month horizon, not the
  campaign objectives and breadth assigned to M10.
- Each claim names a suitable planned check. The source map is available from
  `SaveGame` (`crates/rt3-kit/src/save.rs:41-56`) and is already compared with
  the loaded map in `crates/rt3ctl/src/sim_cmd.rs:405-433`. Terrain PNG encoding
  and CLI output already exist (`crates/rt3-kit/src/render.rs:70-113`,
  `crates/rt3ctl/src/map_cmd.rs:184-197`). The economy, world, movement,
  schedule and company primitives are present; C2 correctly scopes their
  integration as a new `engine::session`. `rt3ctl`'s direct dependencies are
  only the two path crates and `serde_json` (`crates/rt3ctl/Cargo.toml:9-12`).
- C4 specifies British Isles, the private populated save, typed `PlanetL`,
  default dwell, seed 0, 24 months / 720 ticks at 30 ticks per month, and the
  competitor's default policy. The owner acceptance is a recorded session, not
  an automated check. `docs/evidence/observer-v1.md` is absent at the reviewed
  revision and is correctly named as a future evidence output.
- The not-in-release list excludes the 3D client and route decision, player
  build/command surfaces, original-save entry, campaign breadth, MCP, original
  observer fidelity, authentication/multi-user access, recording/export,
  original AI beyond v0 and unrecovered constants. The gate does not require
  these. Recording the acceptance session is evidence, not a recording/export
  feature.
- The proposal leaves M7 proposed, says the owner calls it, assigns no version,
  and says landing the proposal does not start work. The PR body keeps both M6
  reviewer notes out of scope.
- `make fmt` could not run because `make` is unavailable in this environment;
  its formatting recipe, `cargo fmt --all -- --check`, passed. CI `check` passed
  on this revision (run
  [46181601053](https://github.com/diegoami/rt3engine/actions/runs/46181601053)).
  No emulator was booted.

## Findings

No reproduced issues.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
AGREE

## Completion

- The milestone 7 observer scope is fixed in `docs/milestones.md` before any
  M7 work: promise, claims C1–C4 (loopback observer, joined session, controls
  and deterministic replay, panels and the owner's bounded run), the
  not-in-release list and the gate.
- PR #72 merged as `51ac386`. This is a proposal only: no version is assigned
  and no M7 work starts until the owner opens the milestone.
- Reviews: `reviews/52-m7-scope-impl-01.md` (AGREE, no findings); formatting
  and CI green.

— Implementer (zai-coding-plan/glm-5.3)
