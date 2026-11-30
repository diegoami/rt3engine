# Review — PR #92, measured track footprints (#62), round 2

- **Revision reviewed:** `828430e013cd448a6be3d2ecbe3ede2dd6a493d6` — the head of
  pull request #92 (`re/62-track-footprint-evidence`), base `main`.
- **Files checked** — the pull request's file list, from
  `gh pr view 92 --repo diegoami/rt3engine --json headRefOid,baseRefName,state,files`,
  matched the local diff exactly:
  - `crates/rt3-kit/src/rail.rs`
  - `docs/evidence/rail-v1.md`
  - `reviews/62-track-footprint-impl-01.md`
- **How the target was shown.** `gh pr view 92 --repo diegoami/rt3engine --json
  headRefOid,baseRefName,state,files` reported `headRefOid =
  828430e013cd448a6be3d2ecbe3ede2dd6a493d6`, `baseRefName = main`,
  `state = OPEN` and the three files above. The detached worktree's `HEAD` is
  that same sha (`git rev-parse HEAD`), and `git diff --name-only
  0f0d941..828430e` printed the same three files (stat: 520 insertions, 1
  deletion). The revision held equals the named target and the file list
  equals the change's file list.
- **Reviewer:** MiniMax-M3 — display name **MiniMax-M3**, model id
  **`minimax/MiniMax-M3`**.
- **Tool that ran me:** OpenCode (this session, `minimax/MiniMax-M3`).
- **Mode:** OpenCode change review; project slot `design: none`, so the
  implementation review alone decides. Round 2 of the implementation stage.
- **Reviewer substitution (owner-directed), carried over from round 1.**
  `AGENTS.md:14` and `CLAUDE.md:47` name `opencode-go/gpt-6-luna#high` as the
  reviewer of each change. The owner selected `minimax/MiniMax-M3` through the
  direct MiniMax provider, replacing the configured Luna reviewer before its
  verdict. The substitution is recorded here as the protocol requires
  (*Fallback*, `PRINCIPLES.md`); the assignment table in `AGENTS.md` is
  unchanged by this review, because amending a harness file is its own change
  and takes its own review. The invariant the table protects still holds: the
  implementer is `zai-coding-plan/glm-5.3` (GLM family) and this reviewer is of
  a different family. This is the owner's chosen direct MiniMax reviewer
  following PR #91.

## What this round re-reviews

Round 1 covered `8d2224aa3b84a7878a6acc1d3b854c0365c46aba` and BLOCKed on one
finding: `docs/evidence/rail-v1.md:44-46` — the record's "Open" list still named
offsets the change had just measured, and named them wrongly
("The piece orientation/endpoint fields at `+24` … `+60`").

Since round 1's revision the only change is `828430e` ("Mark superseded rail
questions and list the remaining ones"), which touches
`docs/evidence/rail-v1.md` only (+17/−3). `git diff 8d2224a..828430e --
crates/rt3-kit/src/rail.rs` is empty — the production reader and the tests are
byte-identical to what round 1 reviewed, and `reviews/62-track-footprint-impl-01.md`
entered the diff when the round-1 record was committed to the branch (this
repository's convention). So this round re-reviews the documentation rework and
its interaction with the already-reviewed content.

## The rework

`828430e` renames `## Open` to `## Open in the original v1 record` and adds a
dated preamble plus a new `### Remaining questions` subsection under the
2026-11-30 correction:

- `docs/evidence/rail-v1.md:42` — `## Open in the original v1 record`
- `docs/evidence/rail-v1.md:44-46` — "The 2026-11-30 correction supersedes the
  first two bullets about blob layout. See [remaining questions](#remaining-questions)
  for the current status of those fields and the station link."
- `docs/evidence/rail-v1.md:115-122` — the new `### Remaining questions` list.
- `docs/evidence/rail-v1.md:124-125` — "The engine's declared graph uses the
  values at `+12/+16/+20`. The first two form the anchor and the third is the
  first corner's first component."

## Verification of the rework

### The round-1 finding is resolved

The harm the round-1 finding identified was that "a reader reaching it from the
'Proven layout' section is told that offsets measured on the day of the
correction are still unknown". That no longer holds:

1. The section heading scopes the bullets explicitly as the **original v1
   record's** open questions (`docs/evidence/rail-v1.md:42`), and the dated
   preamble states which of them the correction supersedes
   (`docs/evidence/rail-v1.md:44-46`).
2. The authoritative current status is stated in one place,
   `### Remaining questions` (`docs/evidence/rail-v1.md:115-122`), which the
   preamble links to by anchor.
3. A scan of the whole record for sentences asserting a measured offset is
   unknown, undetermined or unmeasured returns **none** — the only mentions of
   `unknown` are the corrected ones at `docs/evidence/rail-v1.md:117-120`,
   which name the genuinely open items.

This is the fix round 1 described as sufficient ("A dated correction line under
the list, as the rest of the record does, would satisfy it"), and it is also
what the record convention requires (`PRINCIPLES.md`, *Rules apply going
forward*: "a record that is corrected after the fact says so, keeps its original
text, and is signed by whoever corrects it"). The original bullets are retained
verbatim, so the round-1 record's quotes of them still match the file and are
not falsified.

### The genuinely open items remain open

Every item round 1 required to be kept is present in the current section
(`docs/evidence/rail-v1.md:117-122`): the exact axis semantics of the corner
components and "any separate orientation field"; the `-131072` sentinel at
`+68`; station positions and the station-to-path link. The rework also keeps
"the original junction routing … open" (`:121-122`), which the round-1 record
verified as the correct boundary, and it adds no new claim that the data
supports.

### The new claims are correct (independently re-derived)

The rework introduces two factual assertions not present in round 1's reviewed
text, so I re-derived both from the fixture rather than trusting the record.
I did this in a scratch copy of the checkout outside the candidate
(`/tmp/rt3-scratch-sentinel`, now removed); the candidate was not modified.

- **"`-131072` sentinel observed at `+68`"** (`docs/evidence/rail-v1.md:120`).
  Reading the 61 track blobs of the populated save through the production
  reader, the little-endian f32 at blob offset `+68` is `-131072.0`
  (`0xc8000000`) in **61 of 61** records. Correct.
- **"The corner triples occupy `+20` through `+64`"**
  (`docs/evidence/rail-v1.md:117`). The four triples start at `+20/+32/+44/+56`
  and each is three f32 (`+0/+4/+8`), so the last corner's third component
  lands at `+64`. Correct. In slot 1 the raw words are `+20`=15871.682 (X),
  `+24`=79.52087, `+28`=8247.199 (Z), `+32`=15904.985, `+36`=79.52087,
  `+40`=8247.430, `+44`=15905.216, `+48`=77.741005, `+52`=8214.126,
  `+56`=15871.912, `+60`=77.741005, `+64`=8213.896 — which is exactly the
  round-1 finding's point that `+24`…`+60` are corner components, not
  orientation or endpoint fields.

### No new defect introduced

- **No wrong claim.** The new `docs/evidence/rail-v1.md:124-125` says the
  engine's declared graph uses `+12/+16/+20`, the first two being the anchor
  and the third the first corner's first component. The production reader reads
  exactly that: `TRACK_ORIGIN_OFFSET = 12` with a 12-byte f32 triple
  (`crates/rt3-kit/src/rail.rs:104`, `:140-146`). This agrees with the round-1
  record, which established the production `origin` triple as
  `(X, Z, X-of-corner-0)`.
- **No broken link or anchor.** Every in-file anchor in
  `docs/evidence/rail-v1.md` resolves: `#measured-track-footprint-correction`
  (line 8) and the new `#remaining-questions` (line 45) both match a heading;
  the relative link `gmc-save-v1.md` (line 16) exists beside the record. The
  renamed heading `## Open in the original v1 record` has no inbound anchor,
  so the retitle breaks nothing.
- **No contradiction with the correction section.** The correction's table
  (`docs/evidence/rail-v1.md:69-72`) and the new bullet agree on the offsets;
  the bullet now states the measured extent (`+20` through `+64`) rather than
  contradicting it.
- **No contradiction with the production reader**, as above.
- **No contradiction with the round-1 record.** Round 1's recorded facts
  (offsets `+20/+32/+44/+56`, the anchor matching the corners' mean in
  components 0 and 2, the 60 exact links, the five-map table, the junction
  boundary) are untouched and are consistent with the reworked text.
- **The record's own signature line** (`docs/evidence/rail-v1.md:143`) is
  unchanged and still credits the implementer and the shipped-map verification;
  the rework adds no signature claiming authorship of the record beyond that,
  which is correct for a documentation amendment to the implementer's own
  record.

### Gates re-run on this revision

- `cargo test -p rt3-kit rail::tests -- --nocapture` with `RT3_HOME` and
  `RT3_TRACK_SAVE` set: **8 passed; 0 failed; 0 ignored; 0 measured; 62
  filtered out** — the same result round 1 recorded, with both fixture-backed
  tests green. `crates/rt3-kit/src/rail.rs` is byte-identical to round 1's
  revision, so this is a confirmation, not a re-derivation of the measurements.
- The full workspace gates and CI remain tracked independently by the
  coordinator, as in round 1. No emulator or oracle was booted, so no capture
  lock was needed; `RT3_HOME` was read only and never written to.

## Findings

None. The round-1 blocking finding is resolved by `828430e`, and the rework
introduces no new defect.

## Scope discipline

The change is confined to the three files in the pull request's file list, and
this round's work touched only `docs/evidence/rail-v1.md`. Since round 1's
revision the only code-affecting change is the documentation rework, so the
round-1 record's verified facts stand unchallenged and are not re-derived here
beyond the two new claims above. The junction-routing boundary is still stated
correctly in the record.

— MiniMax-M3 (minimax/MiniMax-M3), reviewer
AGREE

## Completion

- The save check matched all 60 shared edges across 61 pieces. It recovered
  both joins between runs and verified that pieces 0 and 9 have degree 1.
- The five shipped maps corroborated the footprint offsets in 1,548
  records, including the 600-byte variant. The check counted three-piece
  edges in East Coast, USA, Rhodes Unfinished and Tutorial_2.
- The evidence record distinguishes the measured geometry from original
  junction routing and marks the historical open questions that the new
  measurements supersede.
- The fixture-backed local gates passed with 144 tests and no evidence
  drift. GitHub CI passed on the review-record head (run `46343129229`).
- PR #92 merged as `a50cadb8ff424643e9ec1086ce19e8e289ffa3f8` after
  MiniMax-M3's second-round AGREE on `828430e`. Issue #62 remains open.

— Codex, completion coordinator
