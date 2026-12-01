# Review — saved route return legs (#62), implementation round 01

**Revision covered:** `d07b56b0f71b6b9d54764c5f6127f457d58953dd` (detached local
HEAD on `feat/62-saved-route-reversals`, merge base
`55397660de285cff73b5cd1f28f2533373a066a8`).

**Target:** diegoami/rt3engine PR #121, "Join saved route return legs (#62)".

**File list checked and how it was obtained.** Remote head and file list from
`gh pr view 121 --repo diegoami/rt3engine --json headRefOid,files`; local
revision from `git rev-parse HEAD`; file list from
`git diff --name-only 55397660de285cff73b5cd1f28f2533373a066a8..HEAD`.
The two lists agree exactly (same six paths, same order):

| path | change | remote additions/deletions |
|---|---|---|
| `crates/engine/src/movement.rs` | modified | +46 / −6 |
| `crates/engine/src/session.rs` | modified | +21 / −16 |
| `crates/engine/tests/movement.rs` | modified | +15 / −0 |
| `crates/rt3ctl/src/boot_cmd.rs` | modified | +1 / −1 |
| `crates/rt3ctl/tests/boot.rs` | modified | +112 / −7 |
| `docs/evidence/save-entry-v1.md` | modified | +16 / −10 |

The remote `headRefOid` equals the detached local HEAD, and the remote
`baseRefOid` equals the stated merge base, so the local tree is the PR head and
not a stale or divergent checkout. The working tree carries no modification to
any tracked file; the only untracked entry is the reviewer's own
`.opencode/` directory, which is not part of the change.

**Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), OpenCode mode (subagent).
MiniMax was owner-directed for this change; the configured Luna assignment is
overridden.

**Mode note.** The reviewer ran only the two focused tests named in the brief.
The five-fixture workspace gates, the default byte comparison and the red
duplicated-endpoint mutation are held by the coordinator and were not repeated
here; no fixture search and no emulator boot was performed.

---

## Findings

### 1. Leg concatenation and distances — verified, no finding

`Path::through_points` (`crates/engine/src/movement.rs:132-167`) joins the
legs in anchor order. For a forward leg (`from < to`) it appends
`self.pieces[from + 1..=to]`, i.e. the inclusive far end of the leg; for a
backward leg (`from > to`) it appends `self.pieces[to..from]` reversed, i.e.
also ending exactly on the far anchor (`crates/engine/src/movement.rs:157-163`).
The anchor's joined-path offset is therefore always the last element appended
(`offsets.push(points.len() - 1)`, `crates/engine/src/movement.rs:164`), which
is what `session.rs` indexes `segment.cumulative` with
(`crates/engine/src/session.rs:599`).

The joined point list carries the turn point **once**. Recomputing the unit
test's path by hand (`points = [[0],[2],[5],[9]]`, anchors `[1,3,0]`) gives the
joined points `[[2],[5],[9],[5],[2],[0]]`: the shared endpoint `[9]` appears a
single time and the reversal is expressed by the point direction changing, not
by a duplicated point. Cumulative distances recompute to
`[0.0, 3.0, 7.0, 11.0, 14.0, 16.0]`, matching the assertion at
`crates/engine/tests/movement.rs:245`.

The reverse branch appends `from - to` points and the forward branch
`to - from` points, so the reserved length
`1 + Σ|leg|` (`crates/engine/src/movement.rs:140-146`) is exact, and the
`checked_add`/`try_reserve_exact` failure paths return `None` rather than
panicking.

Distances are re-derived from the joined points in `from_ordered_points`
(`crates/engine/src/movement.rs:169-182`), so the joined path's cumulative
distances are the geometric length of the concatenated legs, not a sum of
per-leg lengths computed independently. The PR's own distance assertion —
`session.path.length()` within 1e-8 of `2.0 * outbound`
(`crates/rt3ctl/tests/boot.rs:732-733`) — is the property that a return leg
over the same pieces covers the same distance outbound, and it holds.

### 2. Station reversal and dwell — verified, no finding

The reversal is encoded in the path geometry (points reverse direction at the
turn) while the distance along the joined path stays strictly increasing, so
`Movement::step_until`'s clamp `limit.clamp(self.distance, self.path.length())`
(`crates/engine/src/movement.rs:239`) never has to move the consist backwards
and `Movement::stopped` is never set at the turn. The turn is an ordinary
intermediate stop, so `Schedule::new`'s strictly-increasing-distance rule
(`crates/engine/src/schedule.rs:100-103`) is satisfied and the train rests and
departs again.

The dwell is correct at the turn: `terminal` is the joined path's last point
(`crates/engine/src/session.rs:593`) and the turn station's offset differs from
it, so the turn station receives `DEFAULT_DWELL_TICKS` while only the final
station receives `0` (`crates/engine/src/session.rs:600-604`). The test
observes the five-tick dwell at the turn station directly
(`crates/rt3ctl/tests/boot.rs:743-746`), and the intermediate-station dwell
case still passes unchanged.

### 3. Strict ordering of waypoints per leg — verified, no finding

`crates/engine/src/session.rs:578-589` checks each station-to-station leg. The
leg's direction is `points[from].cmp(&points[to])`; an `Equal` direction is
refused, and every consecutive pair inside `points[from..=to]` must compare
equal to that direction. Because `cmp` is used, a waypoint repeating a path
index is `Equal` and therefore rejected: the ordering is strict, not merely
non-decreasing.

Checked against the four cases that matter, by hand-computing the same
expression over `points` indexed by destination:

- forward leg, waypoint inside the leg → accepted;
- forward leg, waypoint beyond the leg's far end → refused;
- backward leg, waypoint inside the leg (decreasing path index) → accepted;
- backward leg, waypoint outside the leg's span (either side) → refused.

The refusal for an out-of-travel-order waypoint inside a leg remains covered
end to end by the pre-existing backtracking-waypoint case
(`crates/rt3ctl/tests/boot.rs:820-826`), which still refuses with exit code 1
and no stdout.

### 4. Return completion and default compatibility — verified, no finding

Return completion is checked by the new test: the run finishes
(`report["end"]["finished"] == true`), the train's trip count reaches 1
("the return trip must finish", `crates/rt3ctl/tests/boot.rs:751`), the joined
path starts and ends at the same point
(`crates/rt3ctl/tests/boot.rs:731`), and the CLI's final state digest equals
the digest of an independently stepped engine session
(`crates/rt3ctl/tests/boot.rs:753`).

Default compatibility is preserved on both axes:

- *Path geometry.* For a single-leg route `through_points([a,b])` reproduces
  `between_points(a,b)` exactly — verified by recomputing both for a forward
  pair and for a reversed pair: identical piece lists and identical cumulative
  arrays in both cases.
- *Observable output.* The fixture run's hard-coded `state_sha256`
  (`f29f3e81…`, `crates/rt3ctl/tests/boot.rs:163-165`) is unchanged by this
  revision and still matches, and the two-station waypoint run still asserts
  that `start`, `monthly` and `end` equal the station-only run
  (`crates/rt3ctl/tests/boot.rs:809-811`).

The change of behaviour is deliberate and is the change's stated aim: the
pre-change whole-route monotonicity rule was replaced by a per-leg rule, so a
route whose middle stop sat past the destination is now a legitimate two-leg
route with a reversal at the intervening station rather than a refusal. The
removed refusal assertion in `crates/rt3ctl/tests/boot.rs` and the updated
prose in `docs/evidence/save-entry-v1.md:151-153` ("a reversal within a leg
prevents an opt-in run") describe the new rule consistently, and the refusal
message at `crates/rt3ctl/src/boot_cmd.rs:276` still matches its wording. The
stderr wording remains asserted by the pre-existing test at
`crates/rt3ctl/tests/boot.rs:518`.

### 5. Checked and found sound — the leg slice cannot panic

The leg check slices `points[from..=to]` where `from`/`to` are **destination
indices** (`crates/engine/src/session.rs:579-583`). A `RangeInclusive` slice
whose start exceeds `end + 1` panics, so this line was examined closely for a
reachable panic. It is not reachable: `stations` is built by pushing
`(station, destination_index)` while iterating `route.destinations` with
`enumerate()` (`crates/engine/src/session.rs:543`, `567-568`), so the stored
destination indices are strictly increasing and every consecutive pair
satisfies `from < to`. The slice is therefore always a valid forward range,
and every stored index is below `points.len()` because `points` receives one
entry per destination (`crates/engine/src/session.rs:576`). The `Equal`
direction is rejected before the slice is taken
(`crates/engine/src/session.rs:582`). Recorded as a checked non-issue rather
than a finding.

### 6. `from_ordered_points` now fallible — non-blocking

`Path::from_ordered_points` returns `Option<Self>` instead of `Self`
(`crates/engine/src/movement.rs:169`), so `Path::from_graph` can now return
`None` where it previously could not
(`crates/engine/src/movement.rs:112`). The only new failure mode is
`try_reserve_exact` on the cumulative vector, i.e. allocation failure. This is
benign — an out-of-memory session start is refused rather than aborting — and
it does not affect any behaviour the change claims. Noted for the record only.

### 7. Coverage note — non-blocking

The new engine unit test covers the forward, backward, zero-leg and
out-of-bounds anchor cases
(`crates/engine/tests/movement.rs:236-249`), and the CLI test covers the
return leg, the turn dwell, the on-leg waypoint, the doubled distance, the
completed trip, the digest match and the same-piece refusal. No test
separately exercises the "waypoint out of travel order **on a backward leg**"
refusal, although the shared per-leg check covers it and the forward-leg
variant of the same refusal is tested at `crates/rt3ctl/tests/boot.rs:820-826`.
This is a gap in specificity, not a defect in the implementation; it does not
require a change to approve.

---

## Focused checks run

Both commands named in the brief were run in the review tree with the
inherited `RT3_HOME` and `RT3_TRACK_SAVE` environment:

```
cargo test -p engine --test movement joins_return_legs_without_duplicating_the_shared_endpoint
  → test joins_return_legs_without_duplicating_the_shared_endpoint ... ok
  → test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out

cargo test -p rt3ctl --test boot boot_runs_
  → boot_runs_a_saved_return_leg ... ok
  → boot_runs_and_dwells_at_an_intermediate_saved_station ... ok
  → boot_runs_between_saved_route_attachments ... ok
  → boot_runs_the_fixture_save_deterministically ... ok
  → boot_runs_through_saved_track_waypoints_without_dwelling ... ok
  → test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out
```

A build of both affected packages completes with no warning and no error. No
further workspace suite, fixture search or emulator boot was performed; the
coordinator holds those.

## Blocking findings

None.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #121 received MiniMax-M3's round-1 AGREE on
  `d07b56b0f71b6b9d54764c5f6127f457d58953dd`. The posted comment
  matched the final signed review byte for byte. The only later
  PR commit added the review record.
- The Bath–Gloucester–Bath scratch route dwells at Gloucester,
  visits the return waypoint, and completes a return trip. Its
  joined path visits 113 pieces and covers twice the outbound
  distance. The CLI's end digest matches the exercised session.
- The joined-path test checks the shared endpoint and rebased
  distances. A duplicated endpoint makes it fail. The old command
  refuses the valid return route. The current command refuses a
  zero-length station leg and a waypoint requiring backtracking.
- Default and outbound-only text and JSON matched the merge base
  byte for byte. `make fmt clippy test` passed with all five fixture
  variables set and `RUST_TEST_THREADS=1`. All 171 Rust tests passed,
  the committed evidence reproduced, and the shell regression
  printed `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46651348174)
  and GitGuardian before the merge at `f59f2e870a1567d85f4d2c5c9c2912a2b6612c49`.

— Codex, completion coordinator
