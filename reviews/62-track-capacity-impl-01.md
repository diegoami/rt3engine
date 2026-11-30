# Review — PR #94, large shipped track collections (#62), round 1

- **Revision reviewed:** `3fb4d55fb4a7fad6903a6f79cabf83c778d04673` — the head of
  pull request #94 (`fix/62-track-capacity`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 94 --repo diegoami/rt3engine --json headRefOid,files`, matched the
  local diff exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `crates/rt3-kit/src/sparse.rs`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 94 --repo diegoami/rt3engine --json
  headRefOid,files` reported `headRefOid =
  3fb4d55fb4a7fad6903a6f79cabf83c778d04673` and the three files above. The
  detached worktree's `HEAD` is that same sha (`git rev-parse HEAD`), and
  `git diff --name-only $(git merge-base origin/main HEAD)..HEAD` printed the
  same three files (stat: 133 insertions, 8 deletions, across
  `crates/rt3-kit/src/rail.rs`, `crates/rt3-kit/src/sparse.rs`,
  `docs/evidence/rail-v1.md`). The revision held equals the named target and
  the file list equals the change's file list, so this is the right tree.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` through the direct MiniMax provider, replacing
  the configured Luna reviewer before its verdict. The substitution is recorded
  here as the protocol requires (*Fallback*, `PRINCIPLES.md`); the assignment
  table in `AGENTS.md` is unchanged by this review, because amending a harness
  file is its own change and takes its own review. The invariant the table
  protects still holds: the implementer is `zai-coding-plan/glm-5.3` (GLM family)
  and this reviewer is of a different family.

## What the change does

The track section is a sparse blob collection whose five largest shipped maps
were previously rejected by the shared sparse reader's 1,024-slot limit. The
change gives the track reader its own two limits and leaves every other sparse
reader on the shared defaults:

- `crates/rt3-kit/src/sparse.rs` — the two hard-coded limits in
  `parse_candidate` become parameters (`max_capacity`, `trailer_scan_bytes`),
  and a new `read_with_limits` carries them. The existing `read` now calls
  `read_with_limits(bytes, spec, MAX_SLOTS, TRAILER_SCAN_BYTES)`, so the
  default path is unchanged.
- `crates/rt3-kit/src/rail.rs` — `track()` switches to `read_with_limits` with
  `TRACK_MAX_SLOTS = 6_500` and `MAX_TRACK_TRAILER_BYTES = 112_280`
  (`+ size_of::<u32>()`, the four-byte ending tag).
- `docs/evidence/rail-v1.md` — a dated "Track capacity correction" section
  records the measured bounds, the five-map table and the reproduce command.

## Verification

### The two section-specific limits are real and exactly calibrated

The trailer search is `window[..limit].windows(4).position(|w| w == tag)` with
`limit = window.len().min(trailer_scan_bytes)` (`crates/rt3-kit/src/sparse.rs:150-152`).
The tag therefore occupies `window[pos..pos+4]`, so a trailer payload of *P*
bytes is found only when `P + 4 <= trailer_scan_bytes`. The budget is thus
inclusive of the ending tag exactly as the change states, and the
`MAX_TRACK_TRAILER_BYTES + size_of::<u32>()` term is what makes a 112,280-byte
payload reachable.

I re-derived the boundary through the production reader (a scratch crate
outside the candidate, `/tmp/rt3-62-capacity-review/probe`; the candidate was
not modified), not only through the test's own helper:

```text
cap=6499 trailer=112280 -> ACCEPT
cap=6500 trailer=112280 -> ACCEPT
cap=6501 trailer=112280 -> REJECT
cap=6500 trailer=112279 -> ACCEPT
cap=6500 trailer=112281 -> REJECT
```

So 6,500 slots and 112,280 trailer bytes are accepted and either limit
exceeded by one is refused, which is what the pull request's "Done when" and
the evidence record claim.

### The new assertions were made to fail before they were believed

The change's central claim is a pair of limits. I checked that the new tests
actually detect a break in each direction, by mutating the constants in a
scratch copy and restoring the file afterwards (the candidate was left
byte-identical to `HEAD`; `git diff --quiet HEAD` is clean).

- `TRACK_MAX_SLOTS` 6,500 → 6,501: `rail::tests::enforces_track_slot_and_trailer_limits`
  **FAILS** — "accepted 6501 slots and 112280 trailer bytes".
- `MAX_TRACK_TRAILER_BYTES` 112,280 → 112,281: the same test **FAILS** —
  "accepted 6500 slots and 112281 trailer bytes".
- `MAX_TRACK_TRAILER_BYTES` 112,280 → 112,279 (one too tight): **two** tests
  fail — the boundary test and the fixture test ("maps/War Effort.gmp: track
  collection"). The limit is calibrated on the measured value, not merely
  permissive.
- Dropping the `+ size_of::<u32>()` term from the scan budget: the same two
  tests fail. The term is load-bearing and the fixture check catches its
  removal.

Each mutation was reverted from a copy taken before the mutations;
`git status --porcelain` afterwards shows only the untracked `.opencode/`
directory, so the reviewed tree is exactly the revision named above.

### Defaults preserved

- `crates/rt3-kit/src/sparse.rs:5` — `const MAX_SLOTS: usize = 1024;` is
  byte-identical to the base revision (`git show aff9438:…/sparse.rs`).
- `crates/rt3-kit/src/sparse.rs:7` — the former inline `64 * 1024` is now the
  named `TRAILER_SCAN_BYTES: usize = 64 * 1024;`, the same value.
- `read` passes exactly those two values into `read_with_limits`, so the
  default path is the base behaviour.
- Only `rail::track` (`crates/rt3-kit/src/rail.rs:74`) uses
  `read_with_limits`. `events.rs:18`, `buildings.rs:10` and `rail::cars`
  (`crates/rt3-kit/src/rail.rs:40`) still call the default `sparse::read`.
- `crates/rt3-kit/src/fixed.rs` is untouched; its own 64 KiB trailer scan is
  independent.

The diff of `sparse.rs` against the base is mechanical: `MAX_SLOTS` becomes the
`max_capacity` parameter and `64 * 1024` becomes the `trailer_scan_bytes`
parameter, with no other change to the parse logic. Raising the shared
`MAX_SLOTS` to 4,096 makes `sparse::tests::rejects_bad_counts_wrong_blob_length_and_oversized_capacity`
fail ("accepted capacity over the slot limit"), so the default really is
guarded by the pre-existing test rather than merely unchanged in the source.

### The fixture test and the measured table

`rail::tests::reads_large_track_collections_from_shipped_maps` asserts, for
each of the five maps, the capacity, the active-record count and the trailer
length. I re-derived all fifteen numbers independently from the installation
through the production reader:

```text
Japan Trembles.gmp:    capacity=2000 records=1533 trailer=37575
Poland.gmp:            capacity=2000 records=1666 trailer=9648
Southern Pacific.gmp:  capacity=2500 records=2055 trailer=13910
Greenland Growing.gmp: capacity=6000 records=5626 trailer=49331
War Effort.gmp:        capacity=6500 records=6269 trailer=112280
```

Every value matches the table in `docs/evidence/rail-v1.md:159-165` exactly,
and each is the largest observed value in its column, which is the stated
basis for the two limits. I also confirmed the ending tag occurs **once** in
each of the five maps, at exactly the trailer length, so the trailer length is
the payload before the tag and not an artefact of an earlier coincidental tag.

Across all 41 shipped maps the track reader now parses every one; the 36
smaller maps have capacity 1,000 and are within the former limit, so nothing
that parsed before stopped parsing. No shipped map regressed.

### Documentation

- `docs/evidence/rail-v1.md:148` — the section is a dated correction
  ("Correction dated 2026-11-30"), matching the record's existing convention
  for the 2026-11-30 footprint correction.
- It states the two bounds, names War Effort as reaching both, and states the
  two facts that a reader needs to reproduce the behaviour: that the trailer
  search includes the four-byte ending tag, and that other sparse collections
  keep the 1,024-slot limit and the 64 KiB window. Both statements are true
  of the code as written (verified above).
- The measured table matches my independent re-derivation, and the reproduce
  command (`cargo test -p rt3-kit rail::tests` with `RT3_HOME`) is the command
  I ran.
- The preamble link at `:10` and the cross-reference at `:116` resolve: every
  in-file anchor in the record (`#measured-track-footprint-correction`,
  `#remaining-questions`, `#track-capacity-correction`) matches a heading.
- The superseded statement at `:113-116` was rewritten rather than left
  contradicting the new section — the old text asserted the reader accepted
  only the five footprint maps, which is no longer true. The rewrite keeps the
  historical fact ("At the time of the footprint check") and points to the
  current bounds.

### Gates run on this revision

- `cargo test -p rt3-kit rail::tests` with `RT3_HOME` set: **10 passed; 0
  failed; 0 ignored; 0 measured; 63 filtered out** — both new tests green
  (`reads_large_track_collections_from_shipped_maps`,
  `enforces_track_slot_and_trailer_limits`) and the eight pre-existing rail
  tests unaffected, including the footprint corroboration test
  `corroborates_track_footprints_in_shipped_maps`, which exercises the track
  reader on the five small maps.
- `cargo test -p rt3-kit sparse::tests` with `RT3_HOME` set: **3 passed; 0
  failed; 0 ignored; 0 measured; 70 filtered out** — the default-limit
  coverage the evidence record cites is present and green.
- `cargo test -p rt3-kit`: **73 passed; 0 failed** — no other reader regressed.
- `cargo fmt --all -- --check`: clean. `cargo clippy -p rt3-kit --all-targets
  -- -D warnings`: clean.
- The full workspace gates, the fixture-backed evidence run and GitHub CI are
  tracked separately by the coordinator; I did not duplicate them. For the
  record, CI on this head is green (`gh pr checks 94`).
- No emulator or oracle was booted, so no capture lock was needed
  (`docs/environment.md`); `RT3_HOME` was read only and never written to.

## Findings

None.

The two section-specific limits are real, exactly calibrated at the measured
values, and independently re-derived in both directions. The shared defaults
for every other sparse reader are preserved and remain guarded by the
pre-existing test. The boundary and fixture tests are real tests that fail
when the bounds are broken in either direction. The documentation is dated,
states the reproduce command, and its measured table matches what the
installation actually contains.

## Scope discipline

The change is confined to the three files in the pull request's file list. The
limits are section-specific and do not relax any other reader. The change
claims only the structural read of track collections; the original junction
routing and station links remain open in #62, as the pull request's "Scope"
note states, and the evidence record keeps them open
(`docs/evidence/rail-v1.md:124-125`).

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- All five previously rejected shipped maps parsed with the measured slot
  counts, record counts and trailer lengths. The read-only census of the
  candidate found 18,697 track records across all 43 maps.
- A complete synthetic collection passed at 6,500 slots and 112,280 trailer
  bytes. Separately increasing either bound by one made the rejection
  assertion fail in a scratch copy.
- The dated rail evidence records both measured bounds and names the
  fixture and synthetic checks. The default slot guard remains covered by
  the sparse-reader regression.
- The fixture-backed gates passed with all five variables set, 147 tests
  green and the evidence artifacts reproduced. GitHub CI passed on the
  review-record head (run `46347170237`).
- PR #94 merged as `15affb1be1c63fe2bfb8c90ec852fdd0b2616ed2` after
  MiniMax-M3's first-round AGREE on `3fb4d55`. Issue #62 remains open.

— Codex, completion coordinator
