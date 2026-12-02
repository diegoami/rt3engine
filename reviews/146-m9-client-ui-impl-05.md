# PR #146 implementation review, round 5

Revision covered is `860086e14e0b7a9d1cf9464581389abeec74a809` on
`docs/134-client-ui`. Both `gh pr view 146 --json headRefOid,files` and
`git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `ecde1451d9a3298a9cf5ebf1e28635494c5f7637`. The PR file list
and `git diff --name-only ecde1451d9a3298a9cf5ebf1e28635494c5f7637..HEAD`
returned the same six paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-01.md`
- `reviews/146-m9-client-ui-impl-02.md`
- `reviews/146-m9-client-ui-impl-03.md`
- `reviews/146-m9-client-ui-impl-04.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through `codex exec` as an
external process. Mode is Claude Code, implementation review, `design: none`.
The PR comment records the owner's decision to fix round 4 and require a clean
round 5 before merging. GitHub already showed the PR as merged when I checked
this revision. The shared checkout moved to another branch after the initial
target proof. I rechecked the file list against the pinned SHA, which is the
revision this record covers.
[Round 4 owner decision](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356372381) ·
[PR #146](https://github.com/diegoami/rt3engine/pull/146)

## Round 4 findings at this revision

14. **non-blocking, resolved.** One optional month horizon now drives the
    clock and monthly economy. `SetHorizon {months}` extends both and replays
    at the recorded tick before the first step past the previous bound. The
    test explicitly requires the economy month to advance past the old bound
    and checks that an unbounded session advances at every month boundary.
    A clock-only extension of the two bounds in
    `crates/engine/src/session.rs:349` would fail this check. G12 and the edited
    #147 carry the shared bound and logged order. #147 also explicitly checks
    economy progress and resumed tick, month and digest after extension.
    (`docs/m9-client-ui.md:515`, `docs/m9-client-ui.md:526`,
    `docs/m9-client-ui.md:636`, `docs/m9-gaps.md:313`.)
    [#147](https://github.com/diegoami/rt3engine/issues/147)

15. **non-blocking, resolved.** The snap target is outside the polygon, and
    every segment still goes through the crossing check. The synthetic example
    distinguishes the clear approach from a segment that reaches the station's
    east target through its footprint from the west.
    (`docs/m9-client-ui.md:362`, `docs/m9-client-ui.md:426`,
    `docs/m9-client-ui.md:468`.)

## Findings on the current design

16. **blocking. Define how a saved train's movement position maps to the
    rendered track.** The design projects world `[x, y, z]` onto the map using
    `x` and `z`, draws saved track from the measured corner quads, and uses the
    session's movement position to draw the train along the track centre line
    (`docs/m9-client-ui.md:108`, `docs/m9-client-ui.md:188`,
    `docs/m9-client-ui.md:198`). Current movement interpolates the legacy
    origin tuple from `+12/+16/+20`. Its first two components are the
    horizontal anchor and its third is the first corner's first component
    (`crates/rt3-kit/src/rail.rs:429`, `crates/engine/src/movement.rs:103`,
    `crates/engine/src/movement.rs:265`, `docs/evidence/rail-v1.md:128`).
    In a scratch run using the existing path and movement code on the
    populated save, interpreting the start position as world `[x, y, z]`
    puts the train **83.1 terrain cells** away from the centroid row of its
    own track piece. Both graphs can agree on every join and still have this
    coordinate error (`docs/m9-client-ui.md:353`). Define the conversion for
    saved-train positions and directions using the horizontal anchors or
    corner-derived centre lines, and check that a train at a known position
    projects onto its saved track. This affects C4 on the original-save
    flow. The C4 synthetic hash can pass with correctly formed synthetic
    world points while the saved train still draws off the rails.

17. **non-blocking. Scope refusal assertions to the triggering state.**
    The inventory says every section 4 refusal leaves the tool in
    `TrackDrafting`, but the first click can be refused for `InWater` before
    any draft exists. Assert the appropriate state for start and commit
    failures. Both cases already require the named reason and no order.
    (`docs/m9-client-ui.md:395`, `docs/m9-client-ui.md:411`,
    `docs/m9-client-ui.md:628`.)

18. **non-blocking. Bound the observed zero-rotation components to the
    checked corpus.** G1 says the X and Z components are “always zero.”
    The evidence reports the exact zero counts for the 2,044 shipped markers.
    The reader checks the rotation components for finiteness. Qualify the
    statement to the checked corpus so a later implementation keeps all
    three decoded components available.
    (`docs/m9-gaps.md:50`, `docs/evidence/gmp-building-markers-v1.md:39`,
    `docs/evidence/gmp-building-markers-v1.md:46`.)

19. **non-blocking. Clarify the source of G12's priority.** The tracking
    entry attributes both `re` and `p1` to #134. The issue requires `re` for
    every gap and asks for priorities against milestone claims. G12's `p1`
    label reflects its C3 dependency. (`docs/m9-gaps.md:321`.)
    [#134](https://github.com/diegoami/rt3engine/issues/134)

## Verification

- Read #134, #8, #62, #107–#112, #135–#145, the edited #147 and the PR
  discussion. The local `gh` commands for the issue bodies and comments
  could not reach the API. The GitHub connector supplied those records.
  #135–#145 match G1–G11 and #147 matches G12. All twelve are open and
  carry `re`. G1–G3 and G12 carry `p1`, and G4–G11 carry `p2`.
  The design covers #134's screens, modes, interactions, layering,
  orientation, accessibility and test inventory. It records a disposition
  for each of the five UX issues and references the owner-only mockups.
  I verified the reference.
  The private images were unavailable for inspection. GitHub reports the PR
  merged and #134 closed. The no-blocking-finding requirement is unmet at
  this revision.
  [#134](https://github.com/diegoami/rt3engine/issues/134)
- The diff leaves the canonical claims and decision 0005 intact. Section 10
  lists the adjustments as owner decisions for a separate reviewed change.
  C1 retains independent heading corroboration and a fixture test. C2
  retains a presentation-free core and exact order and refusal tests. C3
  retains the session digest, timed replay, transactional persistence and
  perturbation and fault-injection checks. C4 retains the public synthetic
  golden, sensitivity tests and Windows hash and screenshot, with the
  saved-train mapping in finding 16 still open. C5 retains whole-segment
  footprint validation and session replay. C6 retains the owner's native
  Windows play acceptance and leaves the starting save to the owner.
- Reproduced #135 and #137 in scratch space, using the installation read-only
  and supplying the save by absolute path. The station results were 205
  linked records, 202 matches modulo π, 103 modulo 2π, two in the opposite
  sense and 96.4 units maximum anchor separation. The building-type probe
  found 8 empty grids, 161 with value 1 alone, 1 with values 1/2/3 and 20
  with values 1/4. The documents identify both as probes. The `Data/2D`
  archive listing also matched G9's four extension counts and its 110 of
  111 descriptor-stem matches. All cited `.win` filenames were present.
  No emulator or oracle was started.
- All 35 local Markdown links and anchors resolved, and `git diff --check`
  passed. The diff contains Markdown only. I found no original assets,
  machine-specific paths or verbatim install language strings of 14 or more
  characters in the two design documents. Original UI text references use
  string IDs.
- Formatting, Clippy, the install-backed evidence check and the evidence
  skip regression passed in a scratch copy. The install-free workspace
  run reported 178 passing tests, with fixture-dependent checks self-skipped.
  Three install-backed observer HTTP tests failed to start the listener.
  A direct TCP socket probe returned `Operation not permitted` in the
  sandbox.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.

## Merge record (implementer's note, not a completion note)

This is history, not a completion note: `reviews/README.md` reserves that
section for a clean round, and no round of #146 ended clean.

PR #146 merged at `27ac59845b712c8f36b4bda5b145908f08b55dac` (head
`860086e14e0b7a9d1cf9464581389abeec74a809`) at 2026-12-02T19:33:57Z, while
this round was running, on the
[owner's order](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356374003)
(19:33:54Z). The CI `check` run listed for that head started at 19:34:03Z
and finished green at 19:34:25Z, after the merge.

#134's done-when at the merge:

- interface design doc: `docs/m9-client-ui.md`, sections 1–10, met;
- gaps register with method, effort and blocking level against C1, C4 and
  C5: `docs/m9-gaps.md`, G1–G12, met;
- one `re` issue per gap: #135–#145 (G1–G11) and #147 (G12), met;
- dispositions of #107–#111: design section 8, met;
- mockups outside Git: the owner-only artifact the design links, met;
- proposed claim adjustments listed for the owner, not applied: design
  section 10, met;
- an independent fresh-context review with no blocking finding: **not met**.
  This round ended with blocking finding 16.

That result stands for #146. This round's findings 16–19 follow the defect
path in [#149](https://github.com/diegoami/rt3engine/issues/149), fixed by
the change that adds this file, under its own review; that review closes the
follow-up and does not change #146's result.

— Claude Opus 5.5 (claude-opus-5-5), implementer
