# Review — PR #92, measured track footprints (#62)

- **Revision reviewed:** `8d2224aa3b84a7878a6acc1d3b854c0365c46aba` — the head of
  pull request #92 (`re/62-track-footprint-evidence`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 92 --repo diegoami/rt3engine --json headRefOid,files`, matched the
  local diff exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 92 --repo diegoami/rt3engine --json
  headRefOid,baseRefName,files` reported `headRefOid =
  8d2224aa3b84a7878a6acc1d3b854c0365c46aba` and the two files above. The
  detached worktree's `HEAD` is that same sha, and
  `git diff --name-only 0f0d941..8d2224aa3b84a7878a6acc1d3b854c0365c46aba`
  printed the same two files (stat: 237 insertions, 0 deletions). `gh pr diff 92
  --name-only` printed the same two files again. The revision held equals the
  named target and the file list equals the change's file list. The diff has no
  deleted lines and both hunks are inside `mod tests`
  (`@@ -244,6 +244,54 @@ mod tests {`, `@@ -426,4 +474,118 @@ mod tests {`), so
  no production code changed.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` through the direct MiniMax provider for this
  follow-up review, replacing the configured Luna reviewer before its verdict.
  The substitution is recorded here as the protocol requires (*Fallback*,
  `PRINCIPLES.md`); the assignment table in `AGENTS.md` is unchanged by this
  review, because amending a harness file is its own change and takes its own
  review. The invariant the table protects still holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family. This is the owner's chosen direct MiniMax reviewer following PR #91.

## Environment

- `RT3_HOME` — the Railroad Tycoon 3 installation (read-only throughout; it was
  never written to).
- `RT3_TRACK_SAVE` — `b1.gms`, taken from the original checkout's
  `review-tmp/saves/` working area (gitignored), per `RT3_REVIEW_SOURCE`. The
  absolute path is not published here.

No emulator or oracle was booted, so no capture lock was needed
(`docs/environment.md`: plain cargo gates and evidence checks need no lock).
The fixture's SHA-256 was `2a8f6e72…` before and after the runs, and
`$RT3_HOME/RT3.exe` was `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`
(2,330,624 bytes) after the objdump runs. No original game bytes and no
absolute path outside the repository appear in this record. The candidate
checkout was not edited; the two scratch copies used for the negative runs live
outside it.

## What the change does

1. `crates/rt3-kit/src/rail.rs` — inside the test module only: a `PieceCorners`
   helper that reads an anchor pair at blob `+12/+16` and four three-component
   corners at `+20/+32/+44/+56`, a `horizontal_center_error` that compares the
   anchor against the corners' ground-plane centre, and two new fixture-backed
   tests — `decodes_piece_corner_geometry_from_the_populated_fixture` and
   `corroborates_track_footprints_in_shipped_maps`.
2. `docs/evidence/rail-v1.md` — a "Measured track footprint correction" section
   recording the measured offsets, the executable call path, and the
   shipped-map corroboration table, linked from the top of the record.

## Verification

### Target and gates

- `cargo test -p rt3-kit rail::tests -- --nocapture` with `RT3_HOME` and
  `RT3_TRACK_SAVE` set: **8 passed; 0 failed; 0 ignored; 0 measured; 62
  filtered out** — both new tests green.
- The same command with `RT3_HOME` and `RT3_TRACK_SAVE` unset self-skips both
  new tests and reports 8 passed, so CI stays green
  (`docs/environment.md`: "CI self-skips them when unset").
- `cargo fmt --all -- --check` clean; `cargo clippy -p rt3-kit --all-targets --
  -D warnings` clean.
- PR CI `check` and GitGuardian Security Checks: SUCCESS. `closingIssuesReferences`
  is empty, matching the body ("Advances #62", junction routing left open).

### Independent re-derivation (not using the parser)

I re-implemented the sparse-collection framing in Python from
`crates/rt3-kit/src/sparse.rs` and re-derived every number in the evidence
record from raw bytes. All of them reproduce:

- **Populated save** — 61 records, every blob 599 bytes. The anchor at
  `+12/+16` equals the corners' mean in components 0 and 2; the maximum
  deviation over all 61 records is **0.0010918300671385692** (the record says
  0.001092), and every record is below 0.002. Matching corner 0/1 against the
  reversed corner 3/2 on other pieces yields exactly **60** links, equal to the
  expected set `{consecutive within 0..5, 5..10, 10..61} ∪ {(4,10), (60,5)}`;
  the only degree-1 pieces are **0 and 9**.
- **Shipped maps** — record counts, blob sizes and three-piece edge counts all
  match the table exactly: Dutchlantis 50/599/0, East Coast, USA 555/599/2,
  Eastern Canada 36/599/0, Rhodes Unfinished 75/600/1, Tutorial_2 832/599/2.
  The five record counts sum to **1,548**, as the record states. The maximum
  ground-plane deviation is 0.001007, 0.001381, **0.002184**, 0.001953 and
  **0.002013** respectively — so the record's "within 0.003 units" is the
  correct threshold for the maps, and the save's stricter 0.002 is correct
  (only the save is asserted below 0.002). The version words in the map
  headers are 9701 for the four current maps and 9609 for Tutorial_2, as
  tabulated.
- **The five over-ceiling maps** — exactly five shipped maps have a track
  collection above the reader's 1,024-slot limit: Japan Trembles (2000),
  Poland (2000), Southern Pacific (2500), Greenland Growing (6000) and War
  Effort (6500); all five carry version 9701. The record's "five other shipped
  version-9701 maps … capacities of 2,000–6,500" is exact.
- **Axis order** — the corners' component 1 ranges 5.0–1220.9 across the six
  fixtures while components 0 and 2 are map-scale coordinates, consistent with
  component 1 being elevation and with the anchor's two components being
  ground-plane (X, Z). The production `origin` triple at `+12/+16/+20` is
  therefore (X, Z, X-of-corner-0) — a mixed triple, which is exactly what the
  correction says when it states the original layout wrongly grouped `+20`
  with `+12/+16`.

### Executable provenance (read-only)

`objdump -d --no-show-raw-insn` on `$RT3_HOME/RT3.exe` confirms every address
the record names:

- `0x493be0`: seeks `0x38a5` at `0x493bf7`, **calls `0x518680` at `0x493c10`**,
  then seeks `0x38a6` at `0x493c19` — so the generic collection reader runs
  before the base records end.
- `0x493c7e`: **calls `0x48dcf0`** inside the per-piece loop; the trailer end
  tag `0x38a7` is sought at `0x493cd1`, after it. `0x48dcf0` reads a
  length-prefixed string list, consistent with the record's own description of
  the trailer as 3D model names. So the record's correction — that the original
  description attributed the base record read to the trailer routine — is
  right.
- `0x489e90`: **calls `0x5394b0` at `0x489f0f`** with four destinations at
  `esi+0x12/+0x1e/+0x2a/+0x36`.
- `0x5394b0`: copies four triples from in-memory offsets **`0x14`, `0x20`,
  `0x2c`, `0x38`** (each 12 bytes: +0, +4, +8) — decimal 20, 32, 44, 56, which
  coincide with the measured serialized offsets. The record says exactly this
  and adds that "the measurements establish the blob layout independently of
  the in-memory copy", which is the honest framing.

### Negative: one offset shift (scratch copy, candidate untouched)

In a scratch copy of the checkout I changed the first corner offset from 20 to
24 (`crates/rt3-kit/src/rail.rs:286`). The run reproduced the pull request's
quoted output exactly:

```text
slot 1: centroid error 4387.724902402251
test rail::tests::decodes_piece_corner_geometry_from_the_populated_fixture ... FAILED
maps/Dutchlantis.gmp, slot 1: track center must match the corners
test rail::tests::corroborates_track_footprints_in_shipped_maps ... FAILED
test result: FAILED. 6 passed; 2 failed; 0 ignored; 0 measured; 62 filtered out
```

The pull request's body quotes the same two failure lines and the same
"6 passed; 2 failed; 0 ignored; 0 measured; 62 filtered out" counts (its
"finished in 3.41s" against my 2.71s is wall-clock only). The assertion was
made to fail before it is made to pass, on the revision under review.

The two assertions are complementary, not redundant. In a second scratch copy
I mutated the expected three-piece edge count for Dutchlantis from 0 to 1 and
the map test went red on its own:

```text
assertion `left == right` failed: maps/Dutchlantis.gmp: count of edges shared by three track pieces
  left: 0
 right: 1
```

Separately, I checked in Python that the link assertion has independent teeth:
perturbing any single piece's corner offset away from 20/32/44/56 drops the
exact-link count from 60 to 59 even where the centroid assertion would also
fire. The map's triple-edge check, the save's link check and the save's
centroid check each fail on their own.

### Junction routing is not established by this data

I confirmed the record keeps this boundary and does not overclaim:

- The five maps contain exactly **5** edges shared by three pieces (East Coast,
  USA: pieces 51/52/141 and 380/381/456; Tutorial_2: 28/29/446 and
  264/265/323; Rhodes Unfinished: 11/12/55). In each, one piece presents the
  shared edge as its front edge `(0,1)` and two present it as their back edge
  `(2,3)`. That establishes which pieces touch at a point; it says nothing
  about which way the game routes a train through the junction.
- The record says so in its own words: "Edges shared by three pieces require
  further evidence to determine original junction routing" and "The original
  junction routing, station positions and station-to-path links remain open."
- The pull request body says the same ("Junction routing, station positions,
  and the station-to-path link remain open in #62"), and it closes no issue.
- The new test asserts only the *count* of three-piece edges per map. It does
  not assert a route, a switch position or a direction of travel, and the
  production `TrackGraph` is untouched, so no routing semantics enter the
  engine from this change.

The save's 60 exact links and degree-1 endpoints 0 and 9 are footprint
geometry, and the record presents them as such.

### Not checked, and why

- **Full local gates and CI** — tracked independently by the coordinator, as
  the assignment states. I ran the targeted fixture suite, fmt, clippy and the
  static and scratch checks above; I did not run `make test` across the
  workspace or reproduce CI.
- **The oracle / emulator path** — out of scope; nothing was booted and no
  capture lock was taken.
- **The 36 shipped maps not in the table** — the reader covers the five
  fixture maps; the other 31 version-9701 maps have no track records at all
  (active count 0) or exceed the 1,024-slot ceiling. The record says this.
- **Whether `0x489e90` is the serializer or the loader** — the record claims
  only that `0x489e90` calls `0x5394b0`, which the disassembly confirms; it
  makes no claim about that function's direction, and I did not need to.

## Findings

1. **blocking** — `docs/evidence/rail-v1.md:44-46` — the record's "Open" list
   still names offsets this change has just measured, and names them wrongly.
   The list reads:

   > - The axis order and meaning of the three origin components.
   > - The piece orientation/endpoint fields at `+24` … `+60` and the
   >   `-131072` sentinel.

   The correction added at `docs/evidence/rail-v1.md:59-86` establishes that
   `+20/+32/+44/+56` are the starts of four three-component corners, so
   `+24`, `+36`, `+48` and `+60` are those corners' second components and
   `+28`, `+40`, `+52` and `+64` their third. I confirmed this directly from
   the fixtures: in `b1.gms` slot 1 the bytes are `+20`=15871.6816 (X),
   `+24`=79.5209, `+28`=8247.1992 (Z), `+32`=15904.9854, `+36`=79.5209,
   `+40`=8247.4297, `+44`=15905.2158, `+48`=77.7410, `+52`=8214.1259,
   `+56`=15871.9121, `+60`=77.7410, `+64`=8213.8965. The bytes in the range the
   bullet calls "piece orientation/endpoint fields" are therefore corner
   components, not orientation or endpoint fields — the bullet is not merely
   imprecise, it is contradicted by the section this same change adds to the
   same file. The "axis order and meaning" bullet is likewise now measured
   for these offsets (component 1 is elevation: 5.0–1220.9 across the six
   fixtures while components 0 and 2 are map-scale coordinates; the anchor's
   two components are the ground-plane X and Z).

   The correction's own supersession is only the generic link at
   `docs/evidence/rail-v1.md:8-9` ("revises the original record below"). The
   "Proven layout" paragraph it actually contradicts is named explicitly in the
   correction ("The original layout grouped `+20` with `+12/+16` as an origin
   triple"); the "Open" list is not named anywhere, so a reader reaching it
   from the "Proven layout" section is told that offsets measured on the day of
   the correction are still unknown. That is the change's own stated aim —
   "Record the measured track-piece footprint offsets" — left half-done, in the
   file under review.

   The fix is small and stays inside this change: update the "Open" list so
   it no longer claims `+24 … `+60` are unknown orientation/endpoint fields,
   keeping the genuinely open items (the semantic reading of the corner
   components and orientation, the `-131072` sentinel at `+68`, the station
   positions and the station-to-path link). A dated correction line under the
   list, as the rest of the record does, would satisfy it; the list is the
   better place.

## Scope discipline

The change is confined to the two files in the pull request's file list, and
the one finding above names a file in that list. Every added line in
`crates/rt3-kit/src/rail.rs` is inside the test module, and no production
behaviour changed. The change does what it says: it records the measured
footprint offsets, the executable call path, and the fixture checks, and it
carries no unrelated cleanup. The junction-routing boundary is stated
correctly in the record, in the pull request body, and in the code, which
asserts only geometry.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
BLOCK
