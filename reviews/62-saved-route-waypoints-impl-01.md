# Review — Traverse saved track waypoints (issue #62, PR #120), implementation review, round 01

- **Revision reviewed:** `bff9f7bd44ed6ee0bffa2c747791a6f70284c647` — the head
  of pull request #120.
- **Target proof.** `gh pr view 120 --repo diegoami/rt3engine --json
  headRefOid,files` reports head
  `bff9f7bd44ed6ee0bffa2c747791a6f70284c647` and this file list:

  ```text
  crates/engine/src/session.rs
  crates/rt3ctl/src/boot_cmd.rs
  crates/rt3ctl/tests/boot.rs
  docs/evidence/save-entry-v1.md
  ```

  The detached `HEAD` under review is that same commit (`git rev-parse HEAD` →
  `bff9f7bd44ed6ee0bffa2c747791a6f70284c647`), and `git diff --name-only
  c86983ba438377b696d24e055eded63d40c12e04..HEAD` printed exactly those four
  files — the same set and the same per-file line counts as the pull
  request's list (`session.rs` +41 −17, `boot_cmd.rs` +17 −2, `tests/boot.rs`
  +93 −10, `save-entry-v1.md` +16 −7). `c86983ba438377b696d24e055eded63d40c12e04`
  is the merge base of the candidate, and the candidate is the single commit
  `bff9f7b` above it. The revision held equals the named target and the file
  list equals the change's file list, so this is a review of the named change
  and not of a wrong tree. Every finding below names a file in that list.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base `c86983ba438377b696d24e055eded63d40c12e04`:
  - `crates/engine/src/session.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
- **Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), owner-directed — a different
  model family from the implementer (`zai-coding-plan/glm-5.3`).
- **Mode:** OpenCode (`AGENTS.md`), implementation stage. The project slot
  records `design: none`, so this review alone decides the change.

## What the change does

`rt3ctl sim boot --saved-route` previously accepted only a saved route whose
targets were all attached stations. The change lets a saved route carry
direct track waypoints between its station endpoints: a waypoint constrains
travel order along the declared simple path, is reported with its index in the
complete destination list, and adds no dwell.

- `crates/engine/src/session.rs:87-99` adds `SavedRouteStart::track_waypoints`
  and the `SavedTrackWaypoint { destination_index, track_slot }` record.
- `crates/engine/src/session.rs:543-577` rewrites the destination loop: a
  `ResolvedTrainDestination::Track` is accepted only when it is neither the
  first nor the last destination; stations keep their own path point, and
  `track_slots` stays the station-attachment list parallel to the stop list.
- `crates/engine/src/session.rs:580-590` keeps the strict monotonicity check
  over **all** destination points — stations and waypoints alike — so a
  waypoint that would need backtracking is refused.
- `crates/rt3ctl/src/boot_cmd.rs:374-386` and `:609-615` report the waypoints
  in the text and JSON reports.
- `crates/rt3ctl/tests/boot.rs:658-731` adds the focused regression.

## Findings

No blocking finding remains, and no non-blocking finding is recorded; the
notes below are the verification record, not defects.

1. **Waypoint travel order is enforced, and the check is load-bearing.**
   `crates/engine/src/session.rs:580-590` derives `forward` from the first and
   last destination points and rejects the route unless every consecutive
   pair of points is strictly increasing (forward) or strictly decreasing
   (reversed). `points` holds one entry per destination in route order, so
   waypoint points are inside that window and a waypoint that would need
   backtracking fails the route. I confirmed this is not a redundant check by
   building a scratch copy of the tree whose order check ignores waypoint
   points: with a mid-route waypoint at track slot 1 — a path point *before*
   Bath — the correct build refuses the route (exit 1, empty stdout) while the
   mutated build accepts it (exit 0). The mutation also turns the new
   regression red, at `crates/rt3ctl/tests/boot.rs:720`, with `left: Some(0)`
   and `right: Some(1)`. So the order constraint is genuinely exercised by the
   test, not merely present in the code.

2. **The station endpoints are required at both ends of the route.**
   `crates/engine/src/session.rs:554-557` accepts a `Track` destination only
   when `destination_index > 0 && destination_index + 1 <
   route.destinations.len()`, so the first and last destinations must be
   attached stations. I confirmed both refusals on scratch copies of the
   fixture: a track waypoint as the first destination is refused, and a track
   waypoint as the last destination is refused, each with exit 1 and empty
   stdout. The same rule makes a two-destination route unable to hold a
   waypoint, which is right — there would be no station on one side.

3. **A waypoint adds no dwell.** The waypoint never becomes a `Stop`: it is
   pushed to `track_waypoints` and not to `stations`
   (`crates/engine/src/session.rs:564-573`), and dwell is a property of a
   `Stop` (`crates/engine/src/schedule.rs:72-80`), consumed only by
   `Train::step` (`crates/engine/src/schedule.rs:205-235`). Driving the engine
   over a scratch waypoint copy outside the crate, the schedule has exactly
   two stops — Bath at distance 0.0 with `dwell_ticks` 5 and Gloucester at
   distance 1921.556546 with `dwell_ticks` 0 — identical to the schedule the
   station-only route builds; the waypoint at track slot 23 appears in
   `track_waypoints` and nowhere else. The CLI agrees: on the fixture, the
   waypoint run and the station-only run have equal `start`, equal `monthly`
   (all 24 months) and equal `end` digests, `9bcd9d46892ba9f291eb5f1d40d8010b0db12f94fec4486a3ef80fde6ae037b5`
   in both. The reversed route behaves the same way, with equal start,
   monthly and end digests and end digest
   `7cf689ee254c543e144d19346db18f6f110bff2cbe1c6098b53234f413c2e749` — the
   same value the previous round recorded for the reversed two-station case,
   so the reverse case is preserved rather than changed.

4. **The index reporting is correct and the JSON shape is backward
   compatible.** `destination_index` is the destination's own position in the
   complete saved destination list, captured by `enumerate` in the loop
   (`crates/engine/src/session.rs:543`) and stored with the waypoint
   (`crates/engine/src/session.rs:569-572`). On a scratch route of Bath,
   waypoint, waypoint, Gloucester I read back
   `[{destination_index: 1, track_slot: 23}, {destination_index: 2, track_slot: 24}]`,
   and the reversed route reports its single waypoint at index 1 as well. The
   `track_waypoints` key is written only when the list is non-empty
   (`crates/rt3ctl/src/boot_cmd.rs:609-615`), so the station-only report keeps
   exactly its previous keys. `saved_current_destination` is the save's own
   stored value, read verbatim from the route record
   (`crates/rt3-kit/src/rail.rs:160-168`) and validated against the
   destination count; the report states that it is saved metadata indexed into
   the complete destination list, which is what the code does.

5. **Compatibility is exact.** I built the merge base `c86983ba` and compared
   its `rt3ctl` with the candidate's on the fixture. The default report, the
   default report with `--json`, the saved-route report in text and JSON, the
   saved-route report with `--saved-consist` in text and JSON, the
   `--saved-consist`-only report in text and JSON, the saved-route report with
   `--calendar --json`, and the declared `--station` report in text and JSON
   are all byte-identical in stdout and stderr with the same exit code. The
   `--saved-route`/`--station` conflict still exits 2 with the same message.
   The text-report change at `crates/rt3ctl/src/boot_cmd.rs:374-386` replaces
   one `println!` with a `print!` and a closing `println!()`, so with no
   waypoint the bytes are the same, and with a waypoint the new segment
   appears on the same line: `saved route station 1:"Bath" track 3 station
   2:"Gloucester" track 8 path_pieces 57 track_waypoints [1:23]`.

6. **The old CLI fails the waypoint regression.** With the candidate's
   `crates/rt3ctl/tests/boot.rs` applied to the merge-base tree, the new test
   fails at `crates/rt3ctl/tests/boot.rs:686` with the merge base's own
   message, "cannot start session from saved route (expected attached
   station targets in travel order on one path)", and the merge-base CLI
   refuses the waypoint copy with exit 1 and empty stdout. The change
   therefore enables something the previous build could not do, which is what
   the done-when item asks for.

7. **The report lists are parallel and cannot be misread.** `track_slots` is
   pushed only for stations (`crates/engine/src/session.rs:568`) and
   `schedule.stops` holds one stop per station, so the `zip` at
   `crates/rt3ctl/src/boot_cmd.rs:371` cannot truncate or misalign; the
   station-only case still reports `[3, 8]` and the reversed case `[8, 3]`.
   The `route.track_slots` and `route.station_slots` arrays therefore remain
   station lists, as `docs/evidence/save-entry-v1.md` now states.

## What I verified, and how

**The focused test.** `cargo test -p rt3ctl --test boot boot_runs_`, run with
the inherited `RT3_HOME` and `RT3_TRACK_SAVE`, gives 4 passed, 0 failed
(197.80 s and, after cleanup, 137.07 s): the new
`boot_runs_through_saved_track_waypoints_without_dwelling`, the pre-existing
`boot_runs_and_dwells_at_an_intermediate_saved_station`,
`boot_runs_between_saved_route_attachments` and
`boot_runs_the_fixture_save_deterministically`. This is a plain gate with no
emulator boot, so per `docs/environment.md` no capture lock was needed.

**Independent reproduction of the route variants.** Rather than rely on the
change's own byte surgery, I rebuilt the route variants myself from the
fixture's save framing in scratch copies outside the repository, using the
save's own train-route framing: a mid-route track waypoint at slot 23 (the
accepted case), at slot 1 (before the origin — refused), at slot 50 (inside
the path but out of travel order relative to the endpoint — accepted only
because it lies between the endpoints, and refused when placed as the last
destination), a waypoint as the first destination (refused), a waypoint as the
last destination (refused), two waypoints at distinct slots (accepted, with
indices 1 and 2), two waypoints at the same slot (refused, as the strict
comparison also refuses a duplicated attachment), and the reversed station
order with a waypoint (accepted). I confirmed the resolved route of each
variant through the engine's own API before relying on it.

**The engine-level facts.** I drove the engine's `Session` directly on those
scratch copies to read the schedule the run actually used, and separately
read the ordered list of track slots along the declared path so that the
path position of each waypoint slot was known rather than assumed.

**The project's own static gates.** `cargo fmt --all -- --check` is clean and
`cargo clippy --workspace --all-targets -- -D warnings` passes on the
candidate.

**The documentation.** `docs/evidence/save-entry-v1.md:126-165` describes
what the code does: attached stations at both ends, one direction along the
declared simple path, the inclusive segment between the endpoints, a five-tick
dwell at each station before the last, an intermediate waypoint that
constrains travel order and adds no dwell, `track_waypoints` reporting a
zero-based `destination_index` and a `track_slot`, and the current index as
saved metadata indexed into the complete destination list. Each of those
statements matched what I measured — 57 pieces, 1,921.556546 track-world
units, a five-tick dwell at Bath and none at the last stop, the waypoint
absent from the stop list, and the refusals above.

**Scope.** The change is confined to the saved-route path. The default
report, the declared two-station path, and the `--saved-consist` and
`--calendar` combinations are unaffected, which the byte-identical
comparisons above confirm. `save_cmd.rs` needed no change: it already
rendered track waypoints. English throughout; comments in the imperative.

**Hygiene.** The original installation and the fixture were read only; the
fixture's bytes were copied to scratch copies outside the repository and the
originals were never written. The working tree is clean apart from the
untracked `.opencode/` directory that was already present; my scratch
worktrees, scratch binaries and scratch saves were removed. No original game
bytes appear in the change or in this record. No absolute path from this
machine is quoted in the repository content or in this record; the fixture is
referred to through the project's own environment-variable convention. The
change touches no display pipeline, so no emulator was booted and no capture
lock was needed.

The project slot records `design: none`, so the implementation review alone
decides the change. No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #120 received MiniMax-M3's round-1 AGREE on
  `bff9f7bd44ed6ee0bffa2c747791a6f70284c647`. The posted comment
  matched the completed signed review byte for byte. The only later
  PR commit added the review record.
- The synthetic route reports the waypoint at index 1 and track
  slot 23. Its start, monthly and end digests match the station-only
  run. The CLI refuses a waypoint that requires backtracking and a
  waypoint in place of the origin station.
- The old CLI and a mutation that ignores waypoint order failed
  the new assertion. Default and station-only text and JSON matched
  the merge base byte for byte.
- `make fmt clippy test` passed with all five fixture variables set
  and `RUST_TEST_THREADS=1`. All 169 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46642097459)
  and GitGuardian before the merge at `12a30784c9d25e54ca88ae83b1a3ae05839cf7c2`.

— Codex, completion coordinator
