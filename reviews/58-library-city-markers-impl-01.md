# Review — Grouped city marker library reader (#58)

- **Revision reviewed:** `16539b1e190b614e57fdc8c460fbb1c340bea629` — the head
  of pull request #122, `Expose grouped city marker records (#58)`, base
  `b9b8f0710495f4852fbfacfc7a1efb8b57870ed0` (the merge base).
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base, which printed exactly the same two files:
  - `crates/rt3-kit/src/cities.rs`
  - `docs/evidence/gmp-cities-v1.md`
- **How the target was shown.**
  `gh pr view 122 --repo diegoami/rt3engine --json headRefOid,files` returned
  `headRefOid` `16539b1e190b614e57fdc8c460fbb1c340bea629` and the two files
  above. The local worktree is a detached checkout at the same commit —
  `git rev-parse HEAD` printed `16539b1e190b614e57fdc8c460fbb1c340bea629`
  and `git symbolic-ref -q HEAD` printed nothing — and
  `git diff --name-only b9b8f0710495f4852fbfacfc7a1efb8b57870ed0..HEAD`
  printed the same two files (stat: 229 additions, 116 deletions, one commit
  in the range). The revision held equals the named target and the file list
  equals the change's file list, so this is the right tree and not a wrong
  target.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 1 of the implementation stage.
- **Reviewer substitution (owner-directed).** `AGENTS.md:14` and `CLAUDE.md:47`
  name `opencode-go/gpt-6-luna#high` as the reviewer of each change. The owner
  selected `minimax/MiniMax-M3` through the direct MiniMax provider for this
  review, replacing the configured Luna reviewer before its verdict. The
  substitution is recorded here as the protocol requires (*Fallback*,
  `PRINCIPLES.md`); the assignment table in `AGENTS.md` is unchanged by this
  review, because amending a harness file is its own change and takes its own
  review. The invariant the table protects still holds: the implementer is
  `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of a different
  family.

## Environment

- `RT3_HOME` — the read-only Railroad Tycoon 3 installation behind the
  environment variable (`docs/environment.md`). It was never written to.
- The optional save fixtures (`RT3_SAVE`, `RT3_CONTROL_SAVE`,
  `RT3_CONTROL_SAVE_2`, `RT3_TRACK_SAVE`) were not supplied; the change
  touches no save path.
- No emulator or oracle was booted, so no capture lock was needed
  (`docs/environment.md`, *Conventions*).
- No original game bytes appear in this record, and no absolute path outside
  the repository is published here.

## What the change does

Two files, both in the change's file list:

1. `crates/rt3-kit/src/cities.rs` — the per-city marker walk that the base
   revision kept as a test-only helper (`walk_city_markers`) becomes a
   public library reader, `cities::read_markers`, together with two public
   types, `CityMarker` and `CityBehavior`. The reader returns one group per
   active base city, in record order, carrying the saved city slot, the three
   raw length-prefixed fields, the position anchor, the following three
   floats, and the nested behavior records with their saved slots, keys and
   values. The base `cities::read` is untouched. A new synthetic test
   `reads_grouped_city_markers_and_rejects_bad_frames` covers the reader
   directly, and the install-backed test
   `reads_all_shipped_city_marker_streams` now runs through the public
   reader instead of the removed helper.
2. `docs/evidence/gmp-cities-v1.md` — a new "Library marker reader" section
   describing the reader's checks and the two checks that cover it.

## Verification

### Target and gates

- `cargo test -p rt3-kit cities::tests` with the inherited `RT3_HOME` →
  **exit 0**, 4 passed, 0 failed:
  ```
  test cities::tests::reads_all_shipped_city_collections ... ok
  test cities::tests::reads_all_shipped_city_marker_streams ... ok
  test cities::tests::reads_grouped_city_markers_and_rejects_bad_frames ... ok
  test cities::tests::reads_sparse_city_slots_and_raw_labels ... ok
  test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 80 filtered out
  ```
  The city suite is 4 tests, up from 3 at the base revision.
- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy -p rt3-kit --all-targets -- -D warnings` → exit 0.
- The five-fixture workspace gates and the two red mutations named in the
  brief are the coordinator's, not this review's; the focused city scope above
  is green on the reviewed revision.

### The reader against the original test walker

The change's central risk is that promoting the walker to library code
changes its behaviour. I diffed the two parsers condition by condition and
checked each equivalence rather than assuming it.

| Rule | Base walker | New reader | Equivalent? |
|---|---|---|---|
| Trailer start | `end_offset` holds `0x520a`; walk begins at `end_offset + 4` | `marker_tag(0x520a)` at `end_offset`, then the group | yes — `end_offset` is the offset *of* the tag (`cities.rs:99` leaves `off` on it), so the new form verifies the tag the old form skipped past |
| Length prefix | one byte, `>= 0x80` rejected | identical | yes |
| `0x55f1` / `0x55f2` / `0x55f3` tags | checked | checked | yes |
| Position anchor | 12 bytes at the payload head compared to `city.data[482..494]` | `payload[..12] != *city.data.get(482..494)?` | yes |
| Six marker floats | all finite | all finite | yes |
| Payload tail `u16` | must be `1` | `payload[24..26] != 1u16.to_le_bytes()` | yes |
| Nested header | `1, 34, 2, 2`; word 6 zero; four level triples `(1,0,0), (0,0,0), (0,0,0), (0,0,0)` | `words[0..4] == [1,34,2,2]`; `words[6..19] == [0, 1,0,0, 0,0,0, 0,0,0, 0,0,0]` | yes — the flattened word list is exactly the base's per-level triples, and the base's separate `header[6] == 0` is the new list's leading `0` |
| `active > capacity` | rejected | rejected | yes |
| Absence mask size | `(capacity + 8) >> 3` | `(capacity + 8) >> 3` | yes |
| Mask consistency | count of clear bits over `0..capacity` must equal `active` | consume `active` clear slots, then require no clear slot left | yes — I brute-forced both predicates over every capacity 0–8, every mask byte pattern and every `active`; **0 mismatches** |
| Nested stride | 34 bytes | 34 bytes | yes |
| Terminator | `0x520b` | `marker_tag(0x520b)` | yes |
| Nested name | NUL-terminated in the first 30 bytes, nonempty | `entry[..30].iter().position(...)` plus `end == 0` rejected | yes — the check moved from the base *test* into the reader |
| Behavior value | finite f32 in the last 4 bytes | finite f32, checked in the reader | yes — also moved from the base test into the reader |

So the reader is a faithful promotion: every rule the walker enforced is
still enforced, and the two rules that used to live in the test body (name
nonempty and ASCII, value finite and in range) now live in the library code,
where they belong.

### The framing, re-derived independently from the bytes

I did not reuse the candidate's reader to check the candidate's reader. I
wrote a separate read-only Python sweep that parses the city collection and
the whole marker trailer from scratch, and re-derived every figure the
change and the evidence document assert, across all 43 shipped maps:

| Claim | Independent result |
|---|---|
| 43 shipped maps | 43 |
| 3,726 marker groups, one per active city | 3,726; per map, the group count equals the map's active city count, for all 43 maps |
| 26,865 nested records | 26,865 |
| nested capacities from 2 to 90 | min 2, max 90 |
| groups whose nested capacity is divisible by eight | 114 |
| the walk lands on `0x520b` exactly in every map | lands on `0x520b` in all 43 |
| nested header `1, 34, 2, 2` with word 6 zero and only level 0 active | holds in all 3,726 |
| clear bits of the absence mask equal the nested active count | equal in all 3,726 |
| first length-prefixed field is nine ASCII bytes beginning `Marker` in every group | length 9 in all 3,726; prefix `Marker` in all 3,726 |
| the other two fields are empty | empty in all 3,726 |
| the marker's three floats are byte-identical to the base city's `+482/+486/+490` | identical in all 3,726 |
| the marker's following three floats are zero | zero in all 3,726 |
| the payload tail `u16` is `1` | `1` in all 3,726 |
| every nested name is nonempty NUL-terminated ASCII | holds in all 26,865 |

Every figure the change asserts is reproduced from the raw bytes.

### The saved slot association

This is the part the change newly *exposes*, so I checked it on its own
rather than only through the totals.

- **City slot.** The reader walks `collection.records` in order and stamps
  each group with `city.slot`, the sparse slot the base collection recorded.
  The base collection assigns slots by iterating `0..capacity` and skipping
  absent bits (`cities.rs:81-97`), so the nth record is the nth *clear* slot
  in increasing order — and the reader consumes marker groups in the same
  record order, so group *n* is the city of slot *n*. My independent sweep
  confirms the per-map equality of group count and active city count for all
  43 maps, and the shipped-map test asserts `marker.city_slot == city.slot`
  per group (`cities.rs:496`).
- **Behavior slot.** The reader enumerates the nested mask's clear slots in
  increasing order (`cities.rs:221`) and assigns the nth to the nth nested
  record — the same convention the base outer parser uses. Over the corpus
  the assigned nested slots run 1..25 and are always `< capacity`. The
  synthetic test asserts slot `2` for a nested capacity of 8 with mask
  `[0xfb, 0xff]`, whose only clear slot is 2 — correct.
- **This association is load-bearing.** Replacing the saved city slot with
  its ordinal index makes the shipped-map test go red (`left: 0, right: 1`),
  and enumerating all nested slots instead of only the clear ones makes both
  new tests go red. The PR body's own "ordinal-city-slot mutation" claim is
  reproduced.

### The position cross-check

- The reader compares the marker's first twelve payload bytes to the base
  city's `+482..+494` as raw bytes (`cities.rs:172`), so the check is exact
  rather than a float comparison with a tolerance.
- The offset is the one the evidence document claims: my sweep confirms the
  equality in all 3,726 records, and the mutation of the offset to 484 or to
  478 makes both new tests go red.
- The synthetic fixture builds the base blob's `+482..+494` from the same
  `position` array it writes into the payload (`cities.rs:380-387`), so the
  fixture's anchor is a real anchor rather than a coincidence; the negative
  at `cities.rs:452` flips one byte of the base blob's anchor and is refused.
- Dropping the cross-check from the reader entirely makes the synthetic test
  go red, so the check is discriminating.

### The isolated wrong-framing negatives

To show the new assertions are load-bearing rather than merely green, I made
a **separate copy** of the revision in a scratch directory (the reviewed tree
was never edited) and applied one isolated defect at a time to
`crates/rt3-kit/src/cities.rs`. In every case the new assertions went red
and the two pre-existing city tests stayed green:

| Isolated defect | New tests | Pre-existing tests | Message |
|---|---|---|---|
| reader anchor offset `482..494` → `484..496` | FAILED | passed | `city-marker framing or coordinate mismatch` |
| reader anchor offset `482..494` → `478..490` | FAILED | passed | `city-marker framing or coordinate mismatch` |
| nested record stride `34` → `33` | FAILED | passed | `Tutorial_1.gmp: city-marker framing or coordinate mismatch` |
| nested mask `(capacity + 8) >> 3` → `(capacity + 7) / 8` | FAILED | passed | `Alternate USA.gmp: city-marker framing or coordinate mismatch` |
| nested mask-consistency check removed | FAILED | passed | `extra active slot` |
| nested slots: all slots instead of clear-only | FAILED | passed | `city-marker framing or coordinate mismatch` |
| terminator `0x520b` → `0x520c` | FAILED | passed | `city-marker framing or coordinate mismatch` |
| `0x520a` tag check at `end_offset` removed | FAILED | passed | `city-marker framing or coordinate mismatch` |
| position-anchor cross-check removed from the reader | FAILED | passed | `mismatched city anchor` |
| saved city slot replaced by its ordinal index | FAILED | passed | `left: 0, right: 1` |

Two of these are worth calling out. The mask-size mutation fails on
`Alternate USA.gmp` — the map carrying a nested capacity divisible by eight —
which confirms the extra-mask-byte case is genuinely exercised rather than
merely asserted. The mask-consistency mutation is caught by the synthetic
test's own "extra active slot" negative, which confirms the reader's
replacement for the base's `clear != active` rule is really tested and not
merely equivalent on the corpus.

The scratch copies were restored and re-run green before they were deleted;
the reviewed tree was never modified (`git status --porcelain` in the reviewed
tree shows only the pre-existing untracked `.opencode/`, and `git diff HEAD`
is empty).

### The base reader is unchanged

The diff's removed lines are confined to the test-only `walk_city_markers`
helper and its call site. `read`, `parse_candidate`, `CityCollection`,
`CityRecord`, `CITY_BLOB_BYTES`, `LABEL_OFFSET` and `LABEL_BYTES` are
untouched, so the collection reader that `rt3ctl::map_cmd`, `engine::world`,
`engine`'s tests and `rt3_kit::save` depend on keeps its exact behaviour.
The new reader is additive: `crates/rt3-kit/src/lib.rs:38` already publishes
`pub mod cities;`, so `read_markers` is reachable without touching a
manifest, and nothing outside `cities.rs` calls it yet — which is the point
of the change.

## Findings

No blocking finding remains. Three observations are recorded as
**non-blocking**; none is a defect in the change as proposed, and none
requires a change to it.

1. **non-blocking** — `crates/rt3-kit/src/cities.rs:164` and
   `crates/rt3-kit/src/cities.rs:172` and
   `crates/rt3-kit/src/cities.rs:178` — three of the reader's guards are not
   discriminating: removing the `length >= 0x80` rejection, the `u16 == 1`
   tail check, or the marker-float finiteness check, one at a time and
   without any compensating change, leaves all four city tests green. The
   shipped-map test passes because the corpus never exercises those
   conditions, and the synthetic "extended marker string" negative at
   `cities.rs:434` is satisfied by the oversized length desynchronising the
   walk, not by the guard it names. This is **pre-existing**, not a
   regression: I applied the same three mutations to the base revision's
   `walk_city_markers` and its city suite was equally green, so the change
   faithfully promotes the base behaviour and does not weaken any coverage.
   The guards themselves are correct — I confirmed the `>= 0x80` rule
   directly from the executable (`0x5313c1: cmp $0x7f,%al; ja 0x5313cb`,
   the single-byte path below `0x80` and the two-byte continuation above it),
   so this is a coverage gap in the assertions, not a wrong rule. It is
   worth knowing because the reader is now public API whose contract the
   evidence document states in prose ("the short length prefixes observed in
   the shipped maps"). Closing the gap would mean a synthetic fixture whose
   frames stay aligned when a rule is broken, which the current fixture does
   not do. No change required for this change; a follow-up may wish to.

2. **non-blocking** — `crates/rt3-kit/src/cities.rs:219` — the nested
   collection's `capacity` is read as a `u32` with no upper bound, and
   `behaviors.try_reserve_exact(active)` at `:223` therefore reserves against
   a count that is only bounded indirectly, by the presence of the nested
   records in the input. The outer collection bounds its capacity explicitly
   (`MAX_CITY_SLOTS`, `cities.rs:10`, applied at `:63`). The bound is not
   exploitable here — the `active × 34` byte block is taken with `take`
   before `try_reserve_exact` runs, so the input body bounds the record
   allocation as well as the mask; `take` refuses any read past the end of
   the buffer, and `active <= capacity` keeps the count within the block —
   but the asymmetry with the outer reader's explicit bound is worth closing
   when a caller starts feeding the reader untrusted map images. The nested
   capacity never exceeds 90 in the corpus. No change required for this
   change.

3. **non-blocking** — `docs/evidence/gmp-cities-v1.md:261` — the `Open` list
   is carried over unchanged from the base revision and still names "Per-entry
   virtual-read data between `0x520a` and `0x520b`", which the new section at
   `:239` answers, and "City coordinates, population, industries and
   relationships to other map object collections", which now overlaps with the
   position anchor the new section establishes. This does not mislead a
   reader, because the new section scopes its own remainder precisely, and
   the surrounding prose at `:263` already cross-references the sections
   that closed the other two items. The convention elsewhere in this
   directory (`docs/evidence/gmp-format-v1.md:221`) is to cross-reference the
   section that closed an open item; that tidiness is missing here. A
   documentation follow-up, not a defect in the claim. No change required.

## Not checked, and why

- **The five-fixture workspace gates and the two red mutations.** The brief
  assigns those to the coordinator. The focused scope this review was given —
  `cargo test -p rt3-kit cities::tests` under the inherited `RT3_HOME`, plus
  fmt and clippy on the touched crate — is green on the reviewed revision.
- **GitHub CI on the pull-request head.** Not run by this review; the local
  gates CI runs are green.
- **The pull request's remaining done-when items** ("All fixture-backed
  workspace gates and the GitHub workspace check pass", "MiniMax-M3 returns
  AGREE on the exact candidate"). The second is this record; the first is
  the coordinator's.
- **The gameplay meaning of the marker's fields and of the nested records.**
  The change does not claim it: the evidence document leaves the remaining
  marker fields and the nested records' roles open, and this review confirms
  only the framing, the slot association and the coordinate anchor, which is
  what the change asserts.
- **Axis calibration of the position anchor.** Explicitly out of the change's
  scope and left open by the document.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the change's
  file list is on a save path.

## Scope discipline

The change is confined to the two files in the pull request's file list.
Every finding above names a file in that list. The change is necessary to
its stated aim — exposing the grouped city marker records as a library
reader — and carries no unrelated cleanup: it promotes one test-only walker
to a public reader with two public types, adds one synthetic test, points
the existing install-backed test at the new reader, and adds one evidence
section. No separate concern was folded in, and no behaviour outside the
reported framing was altered. The project slot records `design: none`, so
this implementation review alone decides the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- PR #122 received MiniMax-M3's round-1 AGREE on
  `16539b1e190b614e57fdc8c460fbb1c340bea629`. The posted comment
  matched the completed signed review byte for byte. The only later
  PR commit added the review record.
- The library reader verifies 3,726 marker groups and 26,865 nested
  records across 43 shipped maps. The synthetic check pins sparse
  slots and fields and refuses bad masks, truncation and anchor
  mismatches. The ordinal and mask-size mutations fail the check.
- `make fmt clippy test` passed with all five fixture variables set
  and `RUST_TEST_THREADS=1`. All 172 Rust tests passed, the default
  evidence reproduced, and the shell regression printed
  `evidence skip regression passed`.

- The final pull-request head passed the [workspace check](https://github.com/diegoami/rt3engine/actions/runs/46674142063)
  and GitGuardian before the merge at `8cad1a4ac88806929bccfd3bf562ce6a12f2da71`.

— Codex, completion coordinator
