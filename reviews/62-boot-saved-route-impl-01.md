# Review — PR #118, boot between saved station attachments on request (#62), round 1

- **Revision reviewed:** `3a38807a398f17740f93493aed5cf413aa3949f3` — "Boot
  between saved station attachments on request (#62)", the head of pull request
  #118.
- **Files checked** — the pull request's file list, from
  `gh pr view 118 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/engine/src/movement.rs`
  - `crates/engine/src/session.rs`
  - `crates/engine/tests/movement.rs`
  - `crates/rt3ctl/src/boot_cmd.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/tests/boot.rs`
  - `docs/evidence/save-entry-v1.md`
- **How the target was shown.** `gh pr view 118 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  3a38807a398f17740f93493aed5cf413aa3949f3` and exactly the seven files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `3a38807a398f17740f93493aed5cf413aa3949f3`), and
  `git diff --name-only c55530ce9a9b6f04846d1d8348ff3c10efb0d7d2..HEAD` printed
  the same seven files. The named base `c55530ce9a9b6f04846d1d8348ff3c10efb0d7d2`
  is the direct parent of the reviewed revision ("Record completion of saved
  route inspection"), so the diff is the whole change. The revision held equals
  the named target and the file list equals the change's file list, so this is
  the right tree. Every finding below names a file from that list.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; the project slot records `design: none`, so
  the implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** The project slot names
  `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  directed this review to MiniMax-M3, so I judged the change as an independent
  reviewer from a different model family than the implementer
  (`zai-coding-plan/glm-5.3`), which is the invariant the process protects. I
  did not take part in the implementation and hold no context from it.

## What the change does

An opt-in `--saved-route` mode on `rt3ctl sim boot` that starts a run at the
first saved station of the save's single train route and stops at the second,
using the saved station→track attachments instead of declared `--station`
arguments:

- `crates/engine/src/movement.rs` — a new `Path::between_points(first, last)`
  that takes the **inclusive** segment between two point indices in travel
  order, reversing the piece and point vectors when the segment runs opposite
  the declared path order, and a private `Path::from_ordered_points` that
  rebuilds the cumulative distances. `Path::from_graph` now shares that helper.
- `crates/engine/src/session.rs` — a new `Session::from_save_with_saved_route`,
  a `SaveConsistMode` enum, a `SaveStart.saved_route` field carrying the
  attachment slots and the saved current-destination index, and a private
  `saved_route_path` that resolves the saved route, crops the path and builds
  the two-stop schedule. `start_from_save` now takes `Option<[(usize, &str); 2]>`
  and takes the declared station slots and labels from the resulting schedule.
- `crates/rt3ctl/src/boot_cmd.rs`, `crates/rt3ctl/src/main.rs` — the
  `--saved-route` flag, its conflict with `--station`, the opt-in text and JSON
  `route` object, and the saved-route refusal message.
- `crates/engine/tests/movement.rs`, `crates/rt3ctl/tests/boot.rs` — the crop
  unit test and the end-to-end boot test.
- `docs/evidence/save-entry-v1.md` — the new *Optional saved route* section and
  the revised divergence bullet.

## What I verified

### Two saved station targets

`crates/engine/src/session.rs:526-539` resolves the save's routes with
`resolved_train_routes(&save.trains, &save.stations, &save.track)` and then
matches the destination list against exactly one pattern: two entries, both
`ResolvedTrainDestination::Station`, each with `track_slot: Some(..)`. The
`[route] = routes.as_slice()` binding at line 527 refuses a save with more or
fewer than one train, and the two-element destination pattern refuses a route
with three or more destinations, a single destination, or a direct track
waypoint (the `Track` variant). A station with no attached track fails the
`Some(..)` pattern. So "a single train with exactly two station targets" is
enforced structurally, not by a runtime count.

I confirmed the resolution on the populated save with a scratch program that
called the library directly: one route, `current_destination = Some(1)`, and
destinations Bath (station slot 1, track slot 3) then Gloucester (station slot
2, track slot 8) — matching the values the CLI test pins and the values
`docs/evidence/save-entry-v1.md` states.

### Attachment-to-path mapping

`crates/engine/src/session.rs:540-545` maps an attachment slot to a path
position with

```rust
path.pieces.iter().position(|&piece| save.track.records[piece].slot == slot)
```

The index is sound because `Path::from_graph` is fed `TrackGraph::from_collection
(&save.track)`, which builds `graph.pieces` by iterating `track.records` in
order (`crates/rt3-kit/src/rail.rs:432-445`), so a graph piece index is the
record index in `save.track.records`, whose sparse `slot` is the database slot
the station's attachment names. The lookup is by database slot, not by
position, and `position` returns the first match.

I derived the mapping independently: the declared path has 61 pieces and the
attachment for track slot 3 sits at path position **2** and the attachment for
track slot 8 at path position **58**, both interior. The cropped segment is
therefore positions 2..=58 inclusive — **57** pieces, which is the
`path_pieces 57` the test and the evidence record state, and the 1,921.557
units the record quotes (the run reports 1921.556546040941).

### The inclusive travel-order segment

`crates/engine/src/movement.rs:116-128` uses `first.min(last)..=first.max(last)`
— a closed range, so both endpoints are kept — and reverses the pieces and
points when `first > last`, so the segment's travel order always begins at the
attachment that was passed first. The unit test asserts the closed range
directly (`pieces [7, 3, 11, 5]` between indices 1 and 3 yields `[3, 11, 5]`)
and asserts that a degenerate `first == last` and an out-of-range index both
return `None`.

The stop labels follow the saved destination order, not the path order: the
stops are built as `[(from, 0.0, DEFAULT_DWELL_TICKS), (to, length, 0)]`
(`crates/engine/src/session.rs:548-560`) where `from` and `to` are
`destinations[0]` and `destinations[1]`. I checked the correspondence in both
directions with a scratch program that ran the same `between_points` call the
engine makes:

- forward order (the populated save: Bath at position 2, Gloucester at 58) —
  the segment starts at track slot 3 and ends at track slot 8, and stop[0]
  (Bath) and stop[1] (Gloucester) match those physical points;
- reverse order (Gloucester first, so `point(first) = 58 > point(last) = 2`) —
  the segment is reversed and starts at track slot 8 and ends at track slot 3,
  and stop[0] (Gloucester) and stop[1] (Bath) again match those physical
  points.

So the reversal keeps every stop label on its own attachment in both
directions, and the evidence record's sentence "including routes that travel
opposite the declared path order" holds. The `Schedule::new` validation
(`crates/engine/src/schedule.rs:91-109`) is then applied to the cropped
segment's own length, with the first stop at 0.0 and the last at that length,
so the schedule can only be built for a segment whose endpoints are its own.

One limit worth naming, not a finding: the populated save exercises only the
forward direction, since its route is stored Bath-then-Gloucester and Bath sits
earlier on the declared path. The reverse direction is covered by the crop
unit test and by the reasoning above, not by an end-to-end saved-route run on
a real save.

### Actual runtime use

The cropped path is not report-only. `crates/engine/src/session.rs:270-277`
shadows the full path with the cropped segment before the `SaveStart` is built,
and line 314 stores it as the session's `path`; the player's and competitor's
trains are built from `self.path.clone()` (lines 334 and 399), so the consist
travels the 57-piece segment. The run's own digests show the difference: the
default run's start digest is `ccaa6a2a…` and its end digest `f29f3e81…`,
while the `--saved-route` run's are `defbb608…` and `90d70979…`. The engine's
`station_identity` gap is likewise rewritten only in saved-route mode
(`crates/rt3ctl/src/boot_cmd.rs:607-612`), from "the slots, labels and stop
distances are declared" to "saved names and track attachments place stops at
declared piece origins".

### Opt-in report semantics

The flag is off by default and changes nothing else. `add_saved_route`
(`crates/rt3ctl/src/boot_cmd.rs:591-613`) returns immediately when
`start.saved_route` is `None`, so the default JSON has no `route` key at all.
With the flag on, the JSON gains a `route` object carrying `station_slots`
(`[1, 2]`), `station_labels` (`["Bath", "Gloucester"]`), `track_slots`
(`[3, 8]`), `saved_current_destination` (`1`), `path_length` and `path_pieces`
(`57`) — and the `declared` block's `station_slots` and `station_labels` are
removed, because in this mode those two values are read from the save rather
than declared by the command. The text output makes the same distinction: the
`station …:… station …:…` pair is printed only when `start.saved_route.is_none()`
(`crates/rt3ctl/src/boot_cmd.rs:341-352`), and a `saved route station … track
…` line is printed instead when the route is in use.

The saved current destination is reported, not obeyed, and the evidence record
says so plainly: "The current index is saved metadata. The simulation begins at
the first listed station." I confirmed that `current_destination` is the index
into the route's own destination list
(`crates/rt3-kit/src/rail.rs:161-168`), matching how `rt3ctl save inspect
--routes` reports it, and the run's value is `1` — the second destination.

The two modes are mutually exclusive by construction: `--saved-route` with any
`--station` is refused during parsing with exit status 2 and empty stdout
(`crates/rt3ctl/src/boot_cmd.rs:132-136`), and `stops` is `None` only when
`boot.saved_route` is set (line 209), so the declared and saved paths never
mix.

### Default compatibility

I built the merge base `c55530ce9a9b6f04846d1d8348ff3c10efb0d7d2` in a scratch
worktree outside the candidate and compared the two release binaries on the
populated save across every pre-existing flag combination:

```text
IDENTICAL (rc=0): []
IDENTICAL (rc=0): [--json]
IDENTICAL (rc=0): [--calendar]
IDENTICAL (rc=0): [--saved-consist]
IDENTICAL (rc=0): [--json --calendar --saved-consist]
IDENTICAL (rc=1): [--station 1:Bath --station 2:Gloucester]
IDENTICAL (rc=1): [--station 1:Bath --station 2:Gloucester --json]
```

stdout and stderr are byte-identical and the exit status matches in all seven
cases, so the default output is unchanged by this change. The default JSON
still carries `declared.station_slots`, still carries the original
`station_identity` gap cause, and carries no `route` key.

The one default-path edit that could have changed output is
`crates/engine/src/session.rs:292-298`, where `declared.station_slots` and
`declared.station_labels` now come from `schedule.stops[..].station` instead
of the `stops` argument. `Schedule::between` sets those fields to exactly the
slot and label it was given (`crates/engine/src/schedule.rs:123-124`), and it
fails outright when the slot does not exist in the station collection, so the
two sources agree — confirmed by the byte-identical comparison above.

### Refusals

A save whose route cannot be resolved refuses the opt-in run before any report
is emitted: `Session::from_save_with_saved_route` returns `None`, and
`crates/rt3ctl/src/boot_cmd.rs:274-278` prints `cannot start session from
saved route (expected two distinct attached station targets on one path)` and
exits 1 with empty stdout. I exercised this on a scratch copy of the populated
save with the first station record's saved slot patched to the absent
sentinel, which is the patch the shipped test makes at
`parsed.trains.end_offset + 8 + 0x29`. I confirmed that offset lands on the
first station record's slot field (the bytes there are the slot `1`, and the
record's own links decode to station slot 1 / track slot 3), that the patched
save still parses, and that `resolved_train_routes` then returns `None` — so
the refusal is for the route, not for an unrelated parse failure. The same
patched save still boots normally in the default mode, which is the shipped
test's last assertion and which I confirmed independently.

The `has_path` gate at `crates/rt3ctl/src/boot_cmd.rs:202-208` runs before the
saved-route branch, so a save whose track yields no path is refused in both
modes.

### The evidence record's claims

`docs/evidence/save-entry-v1.md`'s new *Optional saved route* section states
the flag's requirements, the conflict with `--station`, the Bath/Gloucester
station slots 1 and 2 on track slots 3 and 8, the 57-piece segment, the
1,921.557 units, the JSON `route` object's contents, that the current index is
saved metadata, and that a malformed route or missing attachment prevents an
opt-in run before it emits a report. Each of these reproduces against the code
and the data, as traced above. The section's claim that the segment is taken
"in the saved station order, including routes that travel opposite the
declared path order" is the one I checked hardest, and it holds in both
directions.

The revised divergence bullet ("The default run declares two station labels
and uses the full path endpoints. The optional saved route uses saved
attachments as described above.") matches the code. The usage line in
`crates/rt3ctl/src/main.rs` and the reproduction block in the evidence record
both list `--saved-route`.

### The tests

I ran exactly the two focused tests the brief names, with the inherited
`RT3_HOME` and `RT3_TRACK_SAVE`:

- `cargo test -p engine --test movement crops_and_rebases_a_path_in_either_direction`
  — **1 passed; 0 failed**.
- `cargo test -p rt3ctl --test boot boot_runs_between_saved_route_attachments`
  — **1 passed; 0 failed**.

Both fixture variables were set in the inherited environment, so the boot
test ran against the real populated save rather than skipping. `cargo clippy
--all-targets` is clean on the reviewed tree with no warnings.

## Findings

None.

Every claim of the new evidence section reproduces against the real code and
against the data I re-derived independently: the single train route, the two
station targets with their saved names, station slots and attachment slots, the
attachment-to-path mapping at path positions 2 and 58 of a 61-piece declared
path, the inclusive 57-piece segment and its 1,921.557-unit length, the
attachment-to-label correspondence in both travel directions, the runtime use of
the cropped path (shown by the differing start and end digests), the opt-in
report shape with its `declared` adjustment, and the byte-identical default
output. The refusals happen on the documented conditions and before any report
is printed. The change stays inside the seven files of the pull request's file
list.

## Scope discipline

The change is confined to the seven files in the pull request's file list. The
five-fixture workspace gates, the default byte comparison and the red
full-path mutation are the coordinator's; I ran only the two focused tests
named in the brief and did not duplicate them. The scratch worktree and the
scratch programs I used to re-derive the path positions were outside the
candidate and are removed; the reviewed tree is unmodified
(`git status --porcelain` shows only the untracked `.opencode/`). `RT3_HOME`
was read only and never written to, no emulator or oracle was booted, and no
original game bytes appear in this record or in the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #118 received MiniMax-M3's round-1 AGREE on
  `3a38807a398f17740f93493aed5cf413aa3949f3`. The posted comment
  matched the final signed review byte for byte. The only later
  PR commit added the review record.
- The populated-save test pins the 57-piece segment between Bath and
  Gloucester on track slots 3 and 8, the saved current index, and the
  actual start and end digests. The path test checks both travel
  directions and rebases cumulative distances.
- The CLI checks verify flag composition, the conflicting station
  argument, and refusal of a broken saved route before report output.
  The old CLI and a mutation using the full path failed the new test.
- Default boot text and JSON matched the merge base byte for byte.
  `make fmt clippy test` passed with all five fixture variables set
  and `RUST_TEST_THREADS=1`. All 167 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46610733366)
  and GitGuardian before the merge at `d01a9fc9d9491be6d96242f2e018e3256cdd3a36`.

— Codex, completion coordinator
