# Review — Run intermediate saved station stops (issue #62, PR #119), implementation review, round 01

- **Revision reviewed:** `7abcbd24d1fb50d04572305c72f8400728d75bde` — the head
  of pull request #119, branch `feat/62-multistop-saved-route`.
- **Target proof.** `gh pr view 119 --repo diegoami/rt3engine --json
  headRefOid,files` reports head
  `7abcbd24d1fb50d04572305c72f8400728d75bde` and this file list:

  ```text
  crates/engine/src/session.rs
  crates/rt3ctl/src/boot_cmd.rs
  crates/rt3ctl/tests/boot.rs
  docs/evidence/save-entry-v1.md
  ```

  The detached `HEAD` under review is that same commit (`git rev-parse HEAD` →
  `7abcbd24d1fb50d04572305c72f8400728d75bde`). `git diff --name-only
  d6f6ae9d37489c8e330646ffe891334e2b748126..HEAD` printed exactly those four
  files, the same set and the same per-file line counts as the pull request's
  list (`session.rs` +59 −41, `boot_cmd.rs` +16 −17, `tests/boot.rs` +127 −0,
  `save-entry-v1.md` +15 −8). The revision held equals the named target and the
  file list equals the change's file list, so this is a review of the named
  change and not of a wrong tree. Every finding below names a file in that
  list.
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base `d6f6ae9d37489c8e330646ffe891334e2b748126`:
  - `crates/engine/src/session.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
- **Reviewer:** MiniMax-M3 (`minimax/MiniMax-M3`), owner-directed — a different
  model family from the implementer (`zai-coding-plan/glm-5.3`), as the
  assignment rule requires.
- **Mode:** OpenCode (`AGENTS.md`), implementation stage. The project slot
  records `design: none`, so this review alone decides the change.

## What the change does

`rt3ctl sim boot --saved-route` previously accepted only a saved route of
exactly two station targets and ran from the first to the second. The change
lifts the two-stop limit to any number of station targets and makes the run
visit each of them in route order.

- `crates/engine/src/session.rs:522-588` rewrites `saved_route_path` to
  collect every destination, reject any non-station target or missing
  attachment, require the attachment points to be strictly monotonic along the
  declared path, and build a `Schedule` with one `Stop` per destination.
- `crates/engine/src/session.rs:89` widens `SavedRouteStart::track_slots` from
  `[u32; 2]` to `Vec<u32>` so the attachment list matches the stop list.
- `crates/engine/src/session.rs:280-281` and `:296-299` keep `DeclaredStart`
  as the first and last stop, which is the declared-two-station shape the
  default report uses.
- `crates/rt3ctl/src/boot_cmd.rs:589-612` reports the full stop list under
  `route` and removes the stale two-station `declared` fields; `:369-378`
  prints every stop in the text report.
- `crates/rt3ctl/tests/boot.rs:523-648` adds the focused regression.

## Findings

No blocking finding remains, and no non-blocking finding is recorded; the
notes below are the verification record, not defects.

1. **Strict travel order is enforced, and it is enforced in the right
   direction for a reversed route.** `crates/engine/src/session.rs:553-564`
   reads the first and last attachment points, derives `forward` from their
   order, and rejects the route unless every consecutive pair is strictly
   increasing (forward) or strictly decreasing (reversed). Because the
   comparison is strict, a route naming the same attachment twice is refused
   as well; I confirmed that with a scratch copy whose two destinations both
   named the same station, which the CLI refuses with exit code 1.

2. **Reverse path rebasing is correct — the distance index is right in both
   directions.** `crates/engine/src/session.rs:571` reads
   `segment.cumulative[point.abs_diff(first)]`. `Path::between_points`
   (`crates/engine/src/movement.rs:116-128`) reverses both `pieces` and
   `points` when `first > last`, so in the reversed segment the original point
   `p` sits at segment index `first - p`, which is exactly what
   `abs_diff(first)` yields for `p <= first`; in the forward segment the
   index is `p - first`. The same expression is therefore correct in both
   directions, which is the non-obvious part of this change. I confirmed it
   numerically outside the crate over the whole index range, and confirmed it
   physically on the fixture: forward, the middle stop sits at distance
   507.362263; reversed, the same middle stop sits at 1414.194283, and
   1921.556546 − 507.362263 = 1414.194283 exactly, with `path_pieces` (57)
   and `path_length` (1921.556546) identical in both directions.

3. **The intermediate dwell is a real dwell, not a reported number.**
   `crates/engine/src/session.rs:572-576` gives every stop but the last
   `DEFAULT_DWELL_TICKS` (5, `crates/engine/src/schedule.rs:22`), and
   `Train::step` (`crates/engine/src/schedule.rs:229-237`) actually holds the
   consist at the stop for that many ticks before releasing it. Driving the
   engine over a scratch three-stop copy of the fixture outside the crate, the
   middle stop's stop record shows arrival 55 and departure 60 (a dwell of 5)
   in the forward direction, and arrival 140 and departure 145 in the
   reversed direction — the train waits, in both directions. The first stop
   likewise dwells 5 ticks before departure
   (`crates/engine/src/schedule.rs:182-188`), which matches the schedule the
   change builds.

4. **The CLI report is accurate.** `crates/rt3ctl/src/boot_cmd.rs:594-601`
   builds `route.station_slots` and `route.station_labels` from
   `session.schedule.stops` — the authoritative schedule the session actually
   ran — and `route.track_slots` from the saved attachments, so the three
   lists are in travel order and correspond to each other. `:602-605` removes
   `declared.station_slots` and `declared.station_labels`, so the saved-route
   report no longer carries the stale two-station declared pair; the text
   report is consistent, because the two-station declared line is printed only
   when `start.saved_route.is_none()` (`:345-353`) while the route line prints
   every stop (`:369-378`). I confirmed on the fixture that the three-stop
   report shows stations `[1, 3, 2]`, labels `["Bath", "Bath Service
   Tower", "Gloucester"]` and track slots `[3, 23, 8]`, that `declared` no
   longer contains a station pair, and that the `station_identity` gap keeps
   its issue number 62.

5. **Two-stop compatibility is exact.** The old code hardcoded the first
   stop at distance 0.0 and the last at the segment length; the new code
   derives both from `segment.cumulative`, which yields 0.0 and the length
   for a two-stop route, and gives the first stop 5 dwell ticks and the last 0,
   as before. I confirmed this against the merge-base build: on the two-stop
   fixture, the JSON report and the text report are byte-identical between
   `d6f6ae9` and the candidate, and on a two-stop reversed route the two
   builds also produce the same report and the same end digest
   (`7cf689ee254c543e144d19346db18f6f110bff2cbe1c6098b53234f413c2e749`), so
   the previously supported reverse case is preserved rather than changed.

6. **A route that would need to reverse is refused before any output.**
   `crates/engine/src/session.rs:556-564` rejects a non-monotonic attachment
   sequence, and `crates/rt3ctl/src/boot_cmd.rs:274-278` turns the refused
   session into exit code 1 with an empty stdout and a stderr line that names
   the requirement. I confirmed with a scratch copy whose middle destination
   lies past the last one: the CLI exits 1, writes nothing to stdout, and
   reports "cannot start session from saved route (expected attached station
   targets in travel order on one path)".

## What I verified, and how

**The focused test.** `cargo test -p rt3ctl --test boot boot_runs_`, run
twice with the inherited `RT3_HOME` and `RT3_TRACK_SAVE`, gives 3 passed, 0
failed both times (107.74 s and 121.01 s): the new
`boot_runs_and_dwells_at_an_intermediate_saved_station`, the pre-existing
`boot_runs_between_saved_route_attachments`, and
`boot_runs_the_fixture_save_deterministically`. This is a plain gate with no
emulator boot, so per `docs/environment.md` no capture lock was needed.

**Independent reproduction of the fixture variants.** Rather than rely on the
change's own byte surgery, I rebuilt the three route variants myself from the
fixture's save framing, in scratch copies outside the repository: a
three-stop route (Bath → Bath Service Tower → Gloucester), its reverse
(Gloucester → Bath Service Tower → Bath), and a non-monotonic route whose
middle stop lies past the last. I confirmed each variant's resolved station
and attachment slots with `rt3ctl save inspect --routes` before using it, so
the variants I exercised are the ones the change claims to handle.

**The digest comparison the test makes.** The new test compares the CLI's
`end.state_sha256` with the digest of a session it drives itself
(`crates/rt3ctl/tests/boot.rs:621-622`). I reproduced that comparison
outside the crate and it holds: the CLI's end digest for the three-stop
variant equals the engine session's digest after the horizon is stepped out.
The monthly digests also diverge from month 2 onward between the two-stop
and three-stop runs, which is what one expects if the intermediate stop
actually changes the run rather than only being reported.

**The schedule that reaches the engine.** `Schedule::new`
(`crates/engine/src/schedule.rs:91-109`) requires strictly increasing stop
distances with the first at 0.0 and the last at the path end, so the stop
list the change builds is validated by the same rule as any other schedule.
`Train::new` clones the schedule and normalizes only the last distance
(`crates/engine/src/schedule.rs:169-172`), and `Session` stores that
schedule (`crates/engine/src/session.rs:138-139`), so `session.schedule` is
the schedule the run used, and the order and length the CLI report reads are
the order and length the engine ran. The `zip` at
`crates/rt3ctl/src/boot_cmd.rs:371` cannot truncate: `stations`,
`track_slots` and `points` are each pushed once per destination in the same
loop (`crates/engine/src/session.rs:533-552`), `Schedule::new` returns `None`
rather than a shortened schedule, and `Train::new` preserves the length.

**Type change scope.** `SavedRouteStart::track_slots` becoming a `Vec<u32>`
has no consumer outside the two changed call sites
(`crates/rt3ctl/src/boot_cmd.rs:371` and `:597`); the declared two-station
path (`crates/engine/src/session.rs:272-276`) is untouched and
`crates/engine/tests/session.rs:370` still holds its `[0, 1]` expectation,
which is the declared path and not the saved-route path.

**The documentation.** `docs/evidence/save-entry-v1.md:127-133` describes
what the code does: at least two station targets on distinct occupied track
attachments, one direction along the declared simple path, the inclusive
segment between the first and last attachments, and a five-tick dwell at each
stop before the last. Each of those statements matched what I measured on the
fixture — 57 pieces, 1,921.557 track-world units, a five-tick departure
delay at the intermediate stop, the reverse station order, and the refused
reversing route (`:147-154`). The `station_identity` gap keeps its issue
number and its cause, and `add_saved_route` only rewrites that cause
(`crates/rt3ctl/src/boot_cmd.rs:606-611`).

**Scope.** The change is confined to the saved-route path. The default
report, the declared two-station path and the `--saved-consist` and
`--calendar` combinations are unaffected, which the byte-identical
two-stop comparison above confirms. English throughout; comments in the
imperative.

**Hygiene.** The original installation and the fixture were read only; the
fixture's bytes were copied to scratch copies outside the repository and the
originals were never written. The working tree is clean apart from the
untracked `.opencode/` directory that was already present, and my scratch
worktree and scratch files were removed. No original game bytes appear in
the change or in this record. No absolute path from this machine is quoted
in the repository content or in this record; the fixture is referred to
through the project's own environment-variable convention. The change
touches no display pipeline, so no emulator was booted and no capture lock
was needed.

The project slot records `design: none`, so the implementation review alone
decides the change. No blocking finding remains.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #119 received MiniMax-M3's round-1 AGREE on
  `7abcbd24d1fb50d04572305c72f8400728d75bde`. The posted comment
  matched the completed signed review byte for byte. The only later
  PR commit added the review record.
- The three-stop scratch save runs forward and in reverse. The
  engine records a five-tick dwell at Bath Service Tower, and its
  final digest matches the CLI report. Backtracking is refused
  with empty stdout. The old CLI and a zero-dwell mutation failed
  the new assertion.
- Default and two-stop saved-route text and JSON matched the base
  byte for byte. `make fmt clippy test` passed with all five fixture
  variables set and `RUST_TEST_THREADS=1`. All 168 Rust tests passed,
  the committed evidence reproduced, and the shell regression
  printed `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46635109081)
  and GitGuardian before the merge at `fb2196002ba23e629fd1e7e261a96f101215fa82`.

— Codex, completion coordinator
