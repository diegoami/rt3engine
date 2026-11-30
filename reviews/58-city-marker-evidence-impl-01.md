# Review — Per-city marker framing and coordinate anchors (issues #58, #8)

- **Revision reviewed:** `3491f23fd9ef291c6632b0baf94ac29f87fa5df9` — the head of
  pull request #93, branch `re/58-city-marker-evidence`, base `origin/main` at
  `0f0d94145189748b9e6b950b576fbd69e2f90e26` (the merge base).
- **Files checked** — the pull request's file list, matched against the local
  diff from the merge base, which printed exactly the same two files:
  - `crates/rt3-kit/src/cities.rs`
  - `docs/evidence/gmp-cities-v1.md`
- **How the target was shown.** `git rev-parse HEAD re/58-city-marker-evidence
  origin/re/58-city-marker-evidence` printed
  `3491f23fd9ef291c6632b0baf94ac29f87fa5df9` three times, so the local
  detached worktree's `HEAD`, the local branch head and the origin branch head
  are the same commit. `git merge-base origin/main HEAD` gave `0f0d941`, and
  `git diff --name-only 0f0d941..3491f23` printed the two files above (stat:
  215 insertions, 11 deletions, one commit in the range). The revision held
  equals the named target and the file list equals the change's file list, so
  this is the right tree and not a wrong target.
  - The remote of this checkout is a local path, not a GitHub host, so
    `gh pr view 93` cannot resolve (`none of the git remotes configured for
    this repository point to a known GitHub host`). The pull request's head
    and file list were therefore taken from the local branch and the merge-base
    diff, which is the alternative the protocol allows when a pull request
    cannot be queried. The branch name and the commit subject both name the
    change the record covers.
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
  `RT3_CONTROL_SAVE_2`, `RT3_TRACK_SAVE`) were not supplied for this
  change; the change touches no save path, and the fixture-backed save
  checks self-skip without them.
- No emulator or oracle was booted, so no capture lock was needed
  (`docs/environment.md`, *Conventions*). Plain cargo gates and read-only
  sweeps need no lock.
- No original game bytes appear in this record, and no absolute path outside
  the repository is published here.

## What the change does

Two files, both in the change's file list:

1. `crates/rt3-kit/src/cities.rs` — the test module gains a shared
   `installed_map_paths` helper (lifted out of the pre-existing
   `reads_all_shipped_city_collections`), a new `walk_city_markers` forward
   walk over the per-city marker stream between the city collection's `0x520a`
   end tag and the `0x520b` terminator, and a new install-backed test
   `reads_all_shipped_city_marker_streams` that runs the walk over all 43
   shipped maps and asserts 3,726 marker groups and 26,865 nested records.
2. `docs/evidence/gmp-cities-v1.md` — a dated "Per-city marker stream
   correction" section with the provenance addresses, the measured framing
   layout, the city-coordinate cross-check, and the reproduction commands.

## Verification

### Target and gate sweep

- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` → exit 0.
- `cargo test --workspace` with `RT3_HOME` set → **exit 0**, 69 tests in the
  `rt3-kit` suite and 0 failed anywhere in the workspace. The city suite is 3
  tests, up from 2:
  ```
  test cities::tests::reads_sparse_city_slots_and_raw_labels ... ok
  test cities::tests::reads_all_shipped_city_marker_streams ... ok
  test cities::tests::reads_all_shipped_city_collections ... ok
  ```
- `sh tools/evidence.sh check` with `RT3_HOME` set → exit 0, no evidence
  drift. (The script runs under `set -u`, so the optional save variables must
  be *exported* — an unexported `RT3_TRACK_SAVE` aborts the script at
  `tools/evidence.sh:221`. I confirmed the same abort at the base revision
  `0f0d941`, so it is a pre-existing property of the script, not of this
  change, and `tools/evidence.sh` is not in the change's file list.)
- The install-backed checks self-skip without `RT3_HOME`, as the project slot
  describes, so CI is not relaxed by this change.

### The framing, re-derived independently from the bytes

I did not reuse the candidate's walk. I wrote a separate read-only sweep in
Python, parsing the city collection from scratch, and re-derived every
framing quantity the document asserts. Across the 43 shipped maps:

| Claim in `docs/evidence/gmp-cities-v1.md` | Independent result |
|---|---|
| 43 shipped maps | 43 |
| 3,726 marker groups, one per active city | 3,726; per map, the group count equals the map's active city count, for all 43 maps |
| 26,865 nested records | 26,865 |
| nested capacities from 2 to 90 | min 2, max 90 |
| the walk lands on `0x520b` exactly in every map | lands on `0x520b` in all 43 |
| clear bits of the absence mask equal the nested active count | equal in all 3,726 groups |
| 114 groups with capacity divisible by eight | 114 |
| first length-prefixed field is nine ASCII bytes beginning `Marker` in every group | length 9 in all 3,726; prefix `Marker` in all 3,726 |
| the other two fields are empty | lengths 0 and 0 in all 3,726 |
| nested header `1, 34, 2, 2`, then capacity, active, 0 | `(1, 34, 2, 2)` in all 3,726; header[6] = 0 in all 3,726 |
| level triples `(1,0,0), (0,0,0), (0,0,0), (0,0,0)` | exactly that in all 3,726 |

Every figure in the document is reproduced.

### The framing, re-derived independently from the original executable

The document's provenance is checkable, and I checked it address by address in
`RT3.exe` with `objdump` and a PE-section parse:

- `0x00421510` (the city DB reader) seeks `0x5209` (`0x421527`), reads the
  collection through `0x518680` (`0x421540`), seeks `0x520a` (`0x421549`),
  then loops `0x421566`–`0x4215af` once per active city and dispatches
  `call *0x40(%eax)` (`0x421597`) before seeking `0x520b` (`0x4215bc`). This
  is exactly the document's "ends the fixed collection at `0x520a` and
  dispatches once per active city through vtable slot `+0x40`".
- The city wrapper's vtable at `0x005c9a28`: slot `+0x40` → `0x0041f5c0`,
  slot `+0x48` → `0x00455870`. Both as documented.
- `0x0041f5c0` calls the marker reader `0x00455fc0` (`0x41f5f3`), then
  initializes and reads the nested fixed collection with `0x00518b90`
  (`0x41f61b`) and `0x00518680` (`0x41f62f`) — the generic collection reader
  the city collection itself uses, as the document says.
- `0x00455fc0` reads tag `0x55f1` (`0x456005`), then makes **three** calls to
  the length-prefixed blob reader `0x531380` (`0x456025`, `0x456032`,
  `0x45603f`), then tag `0x55f2` (`0x456046`), then calls through vtable slot
  `+0x48` (`0x456097`), then tag `0x55f3` (`0x4560a4`). The document's layout
  matches the reader instruction for instruction.
- The one-byte length rule: `0x531380` compares the length byte against
  `0x7f` and branches to a two-byte continuation path above it
  (`0x5313c1: cmp $0x7f,%al; ja 0x5313cb`). The candidate rejects a length
  byte `>= 0x80` (`cities.rs:175`), which is exactly the single-byte path the
  original reader takes, and the document's "observed lengths below `0x80`" is
  true (the observed length is 9, or 0).
- The nested record stride: `0x41f615: push $0x22` passes 34 as the record
  size to the collection initializer, which `0x518570` stores and the read path
  multiplies by the slot index. 34 bytes per nested record is confirmed from
  the binary, and the document's `34 × nested active record bytes` matches.
- The nested absence-mask size: the generic collection reader computes it as
  `mov 0x14(%esi),%edx; add $0x8,%edx; shr $0x3,%edx`
  (`0x5187b4`–`0x5187bc`) and then reads that many bytes (`0x5187c1`/
  `0x5187c7`). That is `(capacity + 8) >> 3` — exactly the formula the
  candidate uses for the nested collection at `cities.rs:233`. The per-slot
  bit test at `0x5187f3`/`0x5187ff` (`and $0x7` / `shr $0x3`) and the "bit set
  means absent" polarity match `cities.rs:236` and the pre-existing outer
  parser at `cities.rs:82`.
- `0x00455870` (slot `+0x48`) reads **six** consecutive four-byte values via
  `0x531150` (`push $0x4` six times), passes the **first three** to
  `0x0052e8b0` (`0x455915`), which stores them at `+0x4b`, `+0x4f`, `+0x53` —
  three consecutive object fields — and passes the **last three** to
  `0x00530720` (`0x4558ff`), which stores them at `+0x1e2/+0x1e6/+0x1ea`.
  Both halves of the document's coordinate sentence are confirmed from the
  binary.

### The coordinate anchor, independently

- The first three f32 values after `0x55f2` are byte-identical to the
  blob's `+482/+486/+490` group in **all 3,726** records.
- This is not an artifact of zero data: all 3,726 triples are non-zero, and
  they take 2,929 distinct values, with 2,141 distinct first components
  (315 … 92,934) and 2,812 distinct second components. They are continuous
  world positions, which is what "a position anchor" claims.
- The offset 482 is the *only* universally valid anchor. Searching every
  905-byte blob for a 12-byte group equal to the marker's gives offset 482 in
  3,726 records, and offsets 254 and 382 in a 2,630-record subset where the
  same triple recurs. 482 is the unique always-present choice, which is the
  one the candidate makes.
- The last three f32 values are zero in all 3,726 groups, as the document says.

### The isolated wrong-offset and wrong-stride negatives

The new assertion had to be shown to fail when the framing is wrong, not
merely to pass on the shipped maps. I made a **separate copy** of the
revision in a scratch directory (the reviewed tree was never edited) and
applied one isolated defect at a time to `crates/rt3-kit/src/cities.rs`. In
every case the new test went red and the two pre-existing city tests stayed
green, so it is the new assertion that catches the defect:

| Isolated defect | New test | Pre-existing tests | Message |
|---|---|---|---|
| coordinate offset `482..494` → `484..496` | FAILED | passed | `Tutorial_1.gmp: city-marker framing or coordinate mismatch` |
| coordinate offset `482..494` → `478..490` | FAILED | passed | `Tutorial_1.gmp: city-marker framing or coordinate mismatch` |
| nested record stride `34` → `33` | FAILED | passed | `Tutorial_1.gmp: city-marker framing or coordinate mismatch` |
| nested mask `(capacity + 8) >> 3` → `(capacity + 7) / 8` | FAILED | passed | `Alternate USA.gmp: city-marker framing or coordinate mismatch` |
| walk consumes only one group per map | FAILED | passed | `Tutorial_1.gmp: city-marker framing or coordinate mismatch` |

Two of these are worth calling out. The mask mutation fails on
`Alternate USA.gmp` — the map carrying a nested capacity divisible by eight —
which confirms the extra-mask-byte case is genuinely exercised rather than
merely asserted. The short-circuit mutation confirms the walk is load-bearing:
it must consume one group per active city and still land exactly on `0x520b`,
which is what stops the loop from being vacuous.

The scratch copy was restored and re-run green before it was deleted; the
reviewed tree was never modified (`git status --porcelain` in the reviewed
tree shows only the pre-existing untracked `.opencode/`, and `git diff HEAD`
is empty).

### What a passing check would have caught

Had the framing been wrong, the walk would have stopped on the wrong tag or
the wrong length, on the coordinate group not matching, on a nested header
that does not decode, on an absence mask whose clear-bit count disagrees with
the declared active count, or on a `0x520b` that is not where the walk
arrives — and the test would have gone red naming the map, as the table above
shows for five different ways of being wrong. Had the *coordinate* anchor been
placed at the wrong blob offset, the byte comparison would have failed. Had
the nested record size or the mask size been wrong, the walk would have
desynchronised and failed to land on `0x520b`.

## Findings

No blocking finding remains. Two observations are recorded as
**non-blocking**; neither is a defect in the change as proposed, and neither
requires a change to it.

1. **non-blocking** — `crates/rt3-kit/src/cities.rs:359` — `groups +=
   collection.records.len();` counts the records the *parser* found, not the
   marker groups the *walk* consumed. Since `walk_city_markers` iterates once
   per record and returns `None` on any framing failure, the number of
   successfully walked groups is structurally equal to `collection.records.len()`,
   so `assert_eq!(groups, 3_726)` at `:361` restates the pre-existing
   assertion at `:338` rather than adding independent evidence. The
   substantive content of the new check is that the walk *succeeds* and lands
   on `0x520b` in every map, and that is genuinely new — the short-circuit
   mutation above shows it. The document's "3,726 marker groups — exactly one
   per active city, matching every map's city active count" is true; I
   confirmed the per-map equality for all 43 maps independently. Worth
   knowing that the *number* is not what the new assertion adds. No change
   required.

2. **non-blocking** — `docs/evidence/gmp-cities-v1.md:142` — the `Open` list
   still carries "Per-entry virtual-read data between `0x520a` and `0x520b`",
   which the new section at `:63` explicitly says it answers ("The original
   open item below named an unparsed region between `0x520a` and `0x520b`"),
   and the next open item, "City coordinates, population, industries and
   relationships to other map object collections", now overlaps with the
   position anchor the new section establishes. The list was carried over
   unchanged from the base revision. This does not mislead a reader, because
   the new section scopes its own remainder precisely — "Axis calibration,
   population, the remaining marker fields, and the nested records' roles
   remain open" (`:119`) — which is consistent with, and finer-grained than,
   the `Open` items. The project's convention elsewhere in this directory
   (`docs/evidence/gmp-format-v1.md`) is to cross-reference the section that
   closed an open item; that tidiness is missing here. It is a documentation
   follow-up, not a defect in the claim. No change required.

## Not checked, and why

- **The pull request's body and its `Closes` lines.** No GitHub host is
  configured for this checkout, so `gh pr view 93` cannot be run. The
  protocol's four-part body requirement and the closing-issue references
  therefore could not be inspected. The revision and its file list were
  established from the local branch and the merge-base diff instead, as
  recorded above.
- **GitHub CI on the pull-request head.** No remote host, so no run could be
  read. The local gates that CI runs — fmt, clippy and the workspace unit
  suite — were all run and are green.
- **The gameplay meaning of the marker's fields and of the nested records.**
  The change does not claim it: the document leaves "the remaining marker
  fields, and the nested records' roles" open, and this review confirms only
  the framing and the coordinate anchor, which is what the change asserts.
- **Axis calibration of the position anchor.** Explicitly out of the change's
  scope and left open by the document.
- **Any oracle or emulator boot.** Out of scope for a change that touches no
  display pipeline; nothing was booted and no capture lock was taken.
- **The save-side path.** Untouched by this diff: neither file in the change's
  file list is on a save path.

## Scope discipline

The change is confined to the two files in the pull request's file list. Every
finding above names a file in that list. The change is necessary to its
stated aim — verifying the per-city marker framing and the coordinate anchor
for issue #58 — and carries no unrelated cleanup: it lifts one helper out of
an existing test, adds one test and one walk, and adds one dated evidence
section. No separate concern was folded in, and no behaviour outside the
reported framing was altered. The project slot records `design: none`, so
this implementation review alone decides the change.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- All 43 maps reached the closing city tag after 3,726 marker groups and
  26,865 nested records. Every marker coordinate triple matched its base
  city record byte for byte at offsets `+482/+486/+490`.
- The evidence records the per-city dispatch, marker terminator and
  34-byte nested record framing. A one-byte change to the coordinate
  offset in an isolated copy failed the marker check.
- All five fixtures were set for the local gates. The map branch passed
  143 tests. The two evidence changes together passed 145 tests and the
  evidence check. GitHub CI passed on the review-record head (run
  `46344289569`).
- Before posting the verdict, `gh pr view 93 --repo diegoami/rt3engine`
  confirmed that the GitHub head and two-file list matched MiniMax's local
  review target. PR #93 merged as `c66bab739e99385e67ab1d9dba09d2e6fec95093`
  after round-one AGREE on `3491f23`. Issues #58 and #8 remain open.

— Codex, completion coordinator
