# Review — PR #105, decode station database links (#62), round 1

- **Revision reviewed:** `e91d04f473d50ea0167b010886d04ba431ea8141` — the head of
  pull request #105 (`feat/62-station-links`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 105 --repo diegoami/rt3engine --json headRefOid,files`, matched
  the local diff exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/gmc-save-v1.md`
  - `docs/evidence/rail-v1.md`
- **How the target was shown.** `gh pr view 105 --repo diegoami/rt3engine
  --json headRefOid,baseRefName,state,files` reported `headRefOid =
  e91d04f473d50ea0167b010886d04ba431ea8141`, `baseRefName = main`,
  `state = OPEN` and the three files above. The detached worktree's `HEAD` is
  that same sha (`git rev-parse HEAD`), and
  `git diff --name-only $(git merge-base origin/main HEAD)..HEAD` printed the
  same three files (stat: 235 insertions, 8 deletions; merge base
  `530f8d96a95c82bb68bfb46952014527d3db26c2`, which is also `origin/main`).
  The revision held equals the named target and the file list equals the
  change's file list. Every finding below names a file from that list.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and
  `CLAUDE.md:47` name `opencode-go/gpt-6-luna#high` as the reviewer of each
  change. The owner directed MiniMax-M3 through the direct MiniMax provider,
  replacing the configured Luna reviewer before its verdict; the protocol
  requires the substitution to be recorded here (*Fallback*,
  `PRINCIPLES.md`). The assignment table in `AGENTS.md` is unchanged by this
  review, because amending a harness file is its own change and takes its own
  review. The invariant the table protects still holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family.

## What this round covers

The change adds two library accessors and the evidence that establishes them:
`rt3_kit::rail::station_links` and `rt3_kit::rail::track_station_slot`,
reading the station record's own slot (`+0x00`), building slot (`+0x04`) and
attached track slot (`+0x08`), and the track record's reverse station slot
(`+0x222`); plus `docs/evidence/rail-v1.md`'s new *Station database links*
section and a dated correction in `docs/evidence/gmc-save-v1.md` that
supersedes the earlier reading of the values 3, 8 and 23 as type-like.

I verified the claims against the real code and against the installation, by
re-deriving the measurements with my own parsers rather than by trusting the
record. The candidate tree was not modified; the mutations below were run in
scratch copies outside it, now removed.

## Verification

### The target and the file set

Confirmed as described above. The change is confined to the three files in the
pull request's file list; `git diff --name-only
$(git merge-base origin/main HEAD)..HEAD -- crates/engine crates/rt3ctl` prints
nothing, and no file outside `crates/rt3-kit/src/rail.rs` references
`station_links`, `track_station_slot` or `StationLinks`. The new surface is
additive library API with no engine or CLI path behind it.

### The fixture-backed gate

`cargo test -p rt3-kit rail::tests` with the inherited `RT3_HOME` and
`RT3_TRACK_SAVE`: **13 passed; 0 failed; 0 ignored; 0 measured; 66 filtered
out** (71.6 s), including `rail::tests::decodes_station_links_and_missing_slots`,
`rail::tests::reads_all_track_sections_from_the_populated_fixture` and
`rail::tests::reads_station_framing_in_shipped_maps`.

`cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --
-D warnings` are clean. `cargo test --workspace` is green on this revision
(79 rt3-kit tests plus the other crates' suites). One earlier run showed
`cities::tests::reads_all_shipped_city_marker_streams` failing on
`read Coast to Coast.gmp`; that is a read error on a 26 MB file under parallel
load on the installation mount, not a defect of this change — the same test
passes in isolation on this revision and in the full workspace run, and the
base revision passes it too. The full fixture-backed workspace gates and the
GitHub workflow check are tracked separately and are not repeated here.

### The measurements, re-derived independently

I wrote my own parsers for the fixed station collection (tags `0x332a` /
`0x4a9d`, 1,549-byte records) and the sparse track collection (tags `0x32cf` /
`0x38a5`), and re-derived every number the record states:

- **222 station records** in the nine populated shipped maps, matching the
  per-map counts the test already pins (8 + 1 + 54 + 23 + 14 + 1 + 38 + 20 +
  63 = 222), plus **3** in the populated save: **225 forward links** in total.
- **218 have matching reverse links** (215 in the shipped maps, 3 in the
  save) and **seven do not**, all seven in War Effort. The affected
  station–track pairs are exactly `(1, 3)`, `(2, 171)`, `(3, 399)`,
  `(4, 484)`, `(5, 609)`, `(7, 1507)` and `(8, 2667)`, and each of the seven
  points to an **occupied** track slot, as the record says.
- The save's station/building/track triples are exactly `(1, 511, 3)`,
  `(2, 512, 8)` and `(3, 513, 23)`; the first three words of each save station
  record are `[1, 511, 3]`, `[2, 512, 8]` and `[3, 513, 23]`.
- Every station record in the corpus points to an occupied building slot and
  an occupied track slot: zero missing building slots and zero missing track
  slots across the 222 shipped records.
- The station slot values are **distinct** in every collection, and they equal
  the collection's mask order exactly. The test's mask derivation
  (`mask_end = end_offset - 1549 * links.len()`, then `(capacity + 8) >> 3`
  bytes) lands on the real mask: I confirmed the derived mask position equals
  the parser's own mask position for all nine maps and for the save.
- The station slot equals the record's **ordinal** in every collection except
  Greenland Growing, whose 15 gaps (24, 25, 57–69) are exactly the mask's
  absent slots within `1..70`. That is what `docs/evidence/rail-v1.md`'s
  "The station slot is stored independently of its index in the active
  records" and "The gaps agree with the collection's absence mask" claim, and
  it holds.

### The sentinel

The `-1` sentinel is established on the **track attachment**, in both
directions:

- The station record's `+0x08` track slot is `-1` for an absent attachment.
  Of the 18,697 shipped track records, **18,482 carry `-1` at `+0x222`** and
  **none carries zero**.
- No `-1` word occurs anywhere in the 222 shipped station records, and the
  station slot and building slot are never zero. The reverse field is
  therefore the only place the sentinel is observable in the shipped corpus,
  which is consistent with the code's treatment: the sentinel is preserved
  (`Option<u32>` for the station's track slot, `Option<Option<u32>>` for the
  reverse field) and a zero slot is rejected as invalid.

`track_station_slot`'s contract — `Some(None)` for the stored sentinel,
`None` for a missing field or an invalid zero slot — is documented at
`crates/rt3-kit/src/rail.rs:116-120` and is what the code does
(`crates/rt3-kit/src/rail.rs:121-136`). A forward link may exist on a station
record while the reverse link is absent; the seven War Effort cases are
exactly that, and they are asserted by value and order, so a new or moved
absent reverse link anywhere in the corpus would fail the test.

### The executable

The record's address-level claims check out against the installation's
`RT3.exe`:

- `0x480227` `mov %eax,(%esi)` writes the station slot at `+0x00`;
  `0x480221` `mov %ecx,0x4(%esi)` writes the building slot at `+0x04`.
- `0x48027f` `call 0x518140` looks the building up in the database global
  `0x62b26c`, the same global the loader uses at `0x444467` (after the
  `0x3315` tag at `0x44441e`). The constructor's `0x480276` branch skips
  that lookup when the slot is zero, matching "Database lookup rejects slot
  zero".
- `0x480475` `mov %eax,0x8(%esi)` stores the selected track slot, and
  `0x480472`/`0x480478` compare it against `-1` and skip the lookup when it
  is; otherwise `0x480481` calls the shared lookup and `0x48048b` calls
  `0x48abc0`.
- `0x48abc4` `mov %eax,0x222(%ecx)` writes the station slot to the track
  record's `+0x222` field.
- `0x518140` checks the slot against the capacity and then tests the absence
  mask bit (`shr $0x3` / `and $0x7` / `shl` / `and` / `test`), as the record
  states.
- The allocation wrapper at `0x481390` allocates the slot, resolves it through
  the same shared lookup and calls the constructor `0x480210` with it
  (`0x4813bd`).

### The negative controls

The pull request's two negative controls reproduce. In scratch copies of the
checkout, outside the candidate:

- Wrong building offset (`slot_word(bytes, 4)` → `slot_word(bytes, 0)`):
  `left: Some(StationLinks { station_slot: 7, building_slot: 7, track_slot:
  None })` against `right: Some(StationLinks { station_slot: 7, building_slot:
  45, track_slot: None })` — the record's stated output.
- Sentinel treated as malformed (dropping the `u32::MAX` arm of
  `decode_optional_slot`): `left: None` against `right: Some(StationLinks {
  station_slot: 7, building_slot: 45, track_slot: None })` — the record's
  stated output.

Both land on the revision under review, and both are caught by new assertions
rather than by pre-existing ones. A wrong reverse offset (`0x222` → `0x226`)
is likewise caught by the new synthetic test (`left: None` against `right:
Some(Some(7))`).

### The evidence correction

`docs/evidence/gmc-save-v1.md` adds a **dated correction** rather than
rewriting the superseded sentence, which is the convention the repository's
records follow (`PRINCIPLES.md`, *Rules apply going forward*). The corrected
claim is right: the values 3, 8 and 23 are the three save stations' attached
track slots, as my re-derivation shows, and not type-like values. The
correction keeps the still-open items open — "The trailer data groups' payload
meanings remain open" — and it drops only "Record field meanings … remain
open", which this change does settle for these fields.

### Scope

The change stays in the parse layer. `docs/evidence/rail-v1.md`'s *Remaining
questions* list is narrowed correctly: "station-to-path links" becomes
"station positions", with a pointer to the new section and an explicit
"Mapping that attachment to a simulation stop remains open". The pull
request's scope note matches the code: nothing in this change touches
simulation stop placement, and no station name or position is claimed. The
diff contains no absolute path and no original bytes; the two documents are
prose findings records, not generated artifacts, so editing them by hand is
what `docs/evidence/README.md` requires.

## Findings

1. **non-blocking** — `crates/rt3-kit/src/rail.rs:531-537`: the shipped-map
   check that a station's building slot is occupied
   (`buildings.records.iter().any(|building| building.slot == link.building_slot as usize)`)
   does not discriminate a wrong building offset. In every populated map the
   station slots (1…N) also happen to name occupied building slots — in
   Tutorial_2 all 20 of them do, and in War Effort all 63 — so reading the
   building slot from the wrong offset still satisfies the assertion and
   `rail::tests::reads_station_framing_in_shipped_maps` stays green under
   that mutation (verified). The change's claim that wrong offsets fail the
   new assertion still holds, because the synthetic test and the populated
   save's exact-triples assertion both catch it; the shipped-map assertion
   simply carries less weight than it appears to. A check that the building
   slot differs from the station slot, or that pins the building slot
   sequence per map, would make the map-level assertion discriminating too.

2. **non-blocking** — `crates/rt3-kit/src/rail.rs:47-48`: the doc comment on
   `station_links` says only "Decodes the station record's forward links.
   Slots are database indices." It does not say what the outer `None` means
   (a malformed record: a short record, a zero slot, or a `-1` on the station
   or building slot), nor that the track slot's inner `None` is the stored
   `-1` sentinel. `track_station_slot`'s comment at
   `crates/rt3-kit/src/rail.rs:116-120` states exactly these three things for
   its own signature; the forward accessor, whose `Option<Option<u32>>` is
   folded away, should say as much for callers.

3. **non-blocking** — `docs/evidence/rail-v1.md:231-232`: "The two attachment
   fields use `-1` for an absent link." On the natural reading — the station
   record's attached track slot and the track record's reverse station slot —
   this is accurate and matches the executable and the data. A reader could
   instead take the building slot as the second attachment field; that slot
   never carries `-1` in the corpus, and the executable resolves it through
   the shared lookup rather than an explicit sentinel check, so the record
   would read more precisely if it named the two fields the sentinel is
   actually observed on.

## Verdict

The three findings are non-blocking: none of them makes the change wrong, and
none of them is necessary to fix for the change as proposed — they sharpen
assertions and documentation rather than the decoding itself. The decoding is
correct against the executable and against the data I re-derived, the
sentinel and zero-slot rules are right, the fixture evidence is exact, the
negative controls reproduce, and no engine or CLI path changes. The change
also stays inside the scope its record claims.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #105 received MiniMax-M3's round-1 AGREE on
  `e91d04f473d50ea0167b010886d04ba431ea8141`. The posted review matched
  the signed record byte for byte, and only that record was added after
  the reviewed revision.
- The corpus and populated save resolved all 225 station records to
  occupied building and track slots. The checks verify saved slot IDs
  against mask order, the fixture's three exact triples, and the seven
  absent reverse links in War Effort.
- Synthetic records cover the attachment sentinel, short input and the
  invalid zero slot. Reading the wrong building offset or treating the
  sentinel as malformed caused the regression to fail.
- All five fixture variables were set for `make fmt clippy test`.
  All 155 Rust tests passed, the committed default reports reproduced,
  and the shell regression printed `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46492989575)
  and GitGuardian before the merge at `ec0bb539428ac2d9ae35a084855c3797c6407ad1`.

— Codex, completion coordinator
