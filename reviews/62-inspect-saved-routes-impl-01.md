# Review — PR #117, resolved saved routes on explicit inspection (#62), round 1

- **Revision reviewed:** `75f33987ce286bfa381900280e5731366ad6c4d9` — "Expose
  resolved saved routes on explicit inspection (#62)", the head of pull request
  #117 (`feat/62-inspect-saved-routes`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 117 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff from the merge base exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `crates/rt3ctl/src/main.rs`
  - `crates/rt3ctl/src/save_cmd.rs`
  - `crates/rt3ctl/tests/save_consist.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 117 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  75f33987ce286bfa381900280e5731366ad6c4d9` and exactly the six files above.
  The detached worktree's `HEAD` is that same sha (`git rev-parse HEAD` →
  `75f33987ce286bfa381900280e5731366ad6c4d9`), and
  `git diff --name-only 079add674454b536259410fdf3b97423bf4f56da..HEAD` printed
  the same six files (361 insertions, 18 deletions). The merge base of that
  revision and `HEAD` is `079add674454b536259410fdf3b97423bf4f56da` itself
  ("Record completion of saved station name inspection"), so the diff is the
  whole change. The revision held equals the named target and the file list
  equals the change's file list, so this is the right tree. Every finding
  below names a file from that list.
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

A library resolver and an opt-in CLI view for the routes saved in an original
save:

- `crates/rt3-kit/src/rail.rs` — a new public `ResolvedTrainRoute<'a>` /
  `ResolvedTrainDestination<'a>` pair and `resolved_train_routes(trains,
  stations, track)`, which combines the saved train destination trailer with
  the station and track databases. The existing `station_links` is refactored
  to share a new private `station_track_slot` helper, with no change of
  behaviour.
- `crates/rt3ctl/src/main.rs` and `crates/rt3ctl/src/save_cmd.rs` — a new
  `--routes` flag on `rt3ctl save inspect`, a text renderer and a JSON
  `routes` array.
- `crates/rt3ctl/tests/save_consist.rs` — the CLI check for the new view, the
  refusal case, and the empty-train case.
- `docs/evidence/rail-v1.md` and `docs/evidence/gmc-save-v1.md` — the
  evidence and the cross-reference.

## What I verified

### The saved database slot resolution

The station's own saved slot is read at station record `+0x00`
(`crates/rt3-kit/src/rail.rs:67-72`, `station_slot`), and the destination's
saved slot is the `u16` at trailer entry `+0x29`
(`crates/rt3-kit/src/rail.rs:190-194`). `resolved_train_routes` matches the
two by value, requires the match to be unique, and refuses on a second
matching record (`crates/rt3-kit/src/rail.rs:232-240`).

I re-derived the corpus numbers with a scratch program that parses the
destination entries, the kind bit and the station attachments from the raw
bytes itself, using only the collection readers for the section offsets:

```text
shipped-map destinations total=55 station_kind=55 track_kind=0
  station with occupied track=55 station without attachment=0 unresolvable=0
```

So the shipped maps hold exactly **55** destination slots, all of station kind,
each naming a unique station whose attached track slot is occupied. This
reproduces `docs/evidence/rail-v1.md`'s "The corpus check resolves the 55
shipped-map station destinations and their track attachments" exactly, and it
matches the round-one record of PR #106, which measured 55 shipped-map station
slots independently.

The station name comes from the record's own name field
(`crates/rt3-kit/src/rail.rs:57-65`), and a station record that is short, has
no slot, or has no name terminator fails resolution rather than yielding a
half-resolved destination.

### Route order

`resolved_train_routes` maps over `train_routes(trains)` in order
(`crates/rt3-kit/src/rail.rs:256-269`), and `train_routes` emits one route per
active train in record order, reading each train's frame from the trailer in
that same order (`crates/rt3-kit/src/rail.rs:150-201`). The route count
therefore equals the active train count and the destinations keep their saved
route order. I confirmed this across the corpus: in all six shipped maps with
active trains the resolved route count equals the active train count, and the
per-train destination kinds and current indices are as the saved records hold
them (for example War Effort's five trains each carry an empty route and no
current destination). The `current_destination` is the saved non-negative
index into that route's own destination list, and it is always in range
(`crates/rt3-kit/src/rail.rs:163-171`).

The populated save's route resolves in the saved order — Bath (station slot 1,
track slot 3) then Gloucester (station slot 2, track slot 8) — with the
current destination at index 1, which is the second destination.

### Track waypoint and absent attachment behavior

The kind bit at trailer entry `+0x28` decides the two cases
(`crates/rt3-kit/src/rail.rs:189-197`): bit 7 clear is a station destination
whose slot is at `+0x29`, bit 7 set is a direct track waypoint whose slot is
the `u32` at `+0x2b`.

I exercised both through the real CLI on scratch copies of the populated save,
each built by patching one field of the original bytes:

| scratch case | patch | result |
|---|---|---|
| absent attachment | station 1's `+0x08` word set to the `-1` sentinel | success; `"track_slot": null`, text prints `track slot none` |
| track waypoint | first destination's `+0x28` kind bit set, `+0x2b` set to slot 3 | success; `"kind": "track"`, `"track_slot": 3`, printed first |
| absent current index | the train record's `+0x08` word set to `-1` | success; `"current_destination": null`, text prints `current destination none` |
| invalid UTF-8 name | station 1's first name byte set to `0xFF` | success; the name shows the replacement character in text and `\ufffd` in JSON |
| missing station | first destination's station slot set to `0xFFFF` | **refusal**, exit 1, empty stdout |
| unoccupied attachment | station 1's `+0x08` word set to slot 9999 | **refusal**, exit 1, empty stdout |
| unoccupied waypoint | the waypoint slot set to 9999 | **refusal**, exit 1, empty stdout |
| ambiguous station | a second station record claiming slot 1 | **refusal**, exit 1, empty stdout |

This reproduces every behavioural sentence of the new *Optional route
inspection* section: an absent current index and an absent station attachment
appear as JSON null, an absent attachment is retained rather than refused, a
missing or ambiguous station reference and a reference to an unoccupied track
slot stop resolution, and invalid UTF-8 displays as replacement characters.
The refusal happens **before** any inventory is printed — stdout is empty on
every refusal — as the section states.

The station attachment's own absent marker is the `-1` sentinel, read through
the existing `decode_optional_slot` convention
(`crates/rt3-kit/src/rail.rs:370-376`), which the change reuses unchanged
through the new `station_track_slot` helper. A zero word is rejected as
invalid, and a referenced track slot must be occupied in the track collection.

### CLI refusal and opt-in compatibility

The new view is behind `command.routes` (`crates/rt3ctl/src/save_cmd.rs:80-92`)
and is computed before any output, so a refusal exits 1 with empty stdout.
`--routes` composes with the other inspection flags: with `--routes --consist
--station-names --calendar --json` the JSON carries all four optional keys and
the route array is unchanged. An unknown option is still refused with exit
status 2, and the usage line lists `[--routes]`.

For opt-in compatibility I built the merge base (`079add674454b536259410fdf3b97423bf4f56da`)
in a scratch tree outside the candidate and compared the two binaries on both
fixtures across every flag combination that existed before this change:

```text
IDENTICAL: track fixture [--json] rc=0
IDENTICAL: track fixture [] rc=0
IDENTICAL: track fixture [--station-names --json] rc=0
IDENTICAL: track fixture [--consist --json] rc=0
IDENTICAL: track fixture [--calendar --json] rc=0
IDENTICAL: control fixture [--json] rc=0
IDENTICAL: control fixture [] rc=0
IDENTICAL: control fixture [--station-names --json] rc=0
IDENTICAL: control fixture [--consist --json] rc=0
IDENTICAL: control fixture [--calendar --json] rc=0
```

stdout and stderr are byte-identical and the exit status matches in all ten
cases, so the default output is unchanged by this change. Without `--routes`
the JSON carries no `routes` key at all; with it, the key is present. The
CLI test makes the same point at the level of the JSON document
(`crates/rt3ctl/tests/save_consist.rs:203`, comparing the `--station-names
--json` output with the `--routes --station-names --json` output after
removing the `routes` key).

An empty train collection yields an empty route list: on the control save the
JSON carries `"routes": []` and the text prints `no train routes`.

### The evidence record's remaining claims

`docs/evidence/rail-v1.md` states that "The declared boot path runs between
track slots 1 and 10 on that fixture, with the two saved attachments in its
interior." I derived the path with the engine's own rule
(`TrackGraph::from_collection` and `Path::from_graph`) and mapped the graph's
piece indices back to the save's track slots: the path covers 61 pieces, its
endpoints are track slots **1** and **10**, and the two saved attachments —
slots 3 and 8 — sit at path positions 2 and 58, both interior. The claim is
exact.

The new section's cross-reference
`[optional route inspection](gmc-save-v1.md#optional-route-inspection)` resolves
to the heading "Optional route inspection", and the pre-existing anchors in
that file are untouched. The change edits prose findings records only and
touches none of the generated artifacts that `docs/evidence/README.md` lists,
so the "regenerate, never hand-edit" rule is not engaged.

### The tests

I ran exactly the two focused tests the brief names, with the inherited
fixture variables (`RT3_HOME`, `RT3_CONTROL_SAVE`, `RT3_TRACK_SAVE`):

- `cargo test -p rt3-kit decodes_train_destination_kinds_and_rejects_bad_routes`
  — **1 passed; 0 failed**.
- `cargo test -p rt3ctl --test save_consist` — **4 passed; 0 failed**
  (including `route_inspection_resolves_saved_destinations` and
  `consist_inspection_handles_a_save_without_trains`).

`cargo fmt --all -- --check` is clean and
`cargo clippy -p rt3-kit -p rt3ctl --all-targets -- -D warnings` is clean. No
manifest or lockfile changed, so no dependency was added.

I confirmed that the new assertions are load-bearing by mutating a scratch
copy of the tree outside the candidate (the reviewed tree is unmodified —
`git status --porcelain` shows only the untracked `.opencode/`). Each of the
following turns the new tests red:

| mutation | caught by |
|---|---|
| drop the ambiguous-station check in `resolved_train_routes` | the synthetic route test |
| drop the station attachment occupancy check | the synthetic route test |
| drop the track-waypoint occupancy check | the synthetic route test |
| match the station by presence instead of by its saved slot | the synthetic route test |
| report the JSON `track_slot` as always null | `route_inspection_resolves_saved_destinations` |

The CLI test's own offset arithmetic is exact: I checked that the
`save.trains.end_offset + 8 + 0x29` it patches is the first destination
entry's station slot (the entry starts after the end tag and the `0x5dc1`
inner tag, and the slot is at entry `+0x29`), and that the bytes there are the
station slot `1` with the kind byte at `+0x28` clear.

## Findings

None.

Every claim in the two evidence records reproduces against the real code and
against the data I re-derived: the 55 shipped-map station destinations and
their track attachments, the populated save's two targets with their names,
slots and track slots, the current index, and the boot path's endpoints. The
resolution rules are right in each case the change claims to handle — the
station's saved slot, the kind bit, the absent attachment, the missing,
ambiguous and unoccupied references — and the CLI refuses on exactly the
documented conditions, before printing an inventory. The default output is
byte-identical to the merge base, so the view is genuinely opt-in. The new
assertions are load-bearing, the change adds no dependency, and it stays
inside the six files of the pull request's file list.

## Scope discipline

The change is confined to the six files in the pull request's file list. It is
a parse-level read plus a read-only CLI view; the simulation keeps its
declared path and consist and no engine behaviour changes. Route execution and
the remaining record fields stay open in #62, as the evidence records keep
open. The five-fixture workspace gates and the corpus run are the
coordinator's; I ran only the two focused tests named in the brief and did not
duplicate them. `RT3_HOME` was read only and never written to, no emulator or
oracle was booted so no capture lock was needed, and no original game bytes
appear in this record or in the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #117 received MiniMax-M3's round-1 AGREE on
  `75f33987ce286bfa381900280e5731366ad6c4d9`. The posted comment
  matched the completed signed review byte for byte. The only later
  PR commit added the review record.
- The corpus resolves all 55 shipped-map station destinations. The
  populated-save CLI test pins route order, current index 1, station
  slots 1 and 2, and track slots 3 and 8. The direct path check puts
  those attachments at interior points 2 and 58 of the declared path.
- The regression covers synthetic track waypoints, missing and
  ambiguous targets, absent attachments, flag composition and empty
  output on a damaged reference. The old CLI and ordinal lookup
  mutation fail their assertions.
- Default text and JSON matched the merge base byte for byte.
  `make fmt clippy test` passed with all five fixture variables set
  and `RUST_TEST_THREADS=1`. All 165 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46572638120)
  and GitGuardian before the merge at `f6ca2274e577b0c86eaedb80d09de53b1065c671`.

— Codex, completion coordinator
