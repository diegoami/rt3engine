# PR #146 implementation review, round 4

Revision covered is `65e582f248e4176f103bb361e183c5b4c7860d86` on
`docs/134-client-ui`. Both `gh pr view 146 --json headRefOid,files` and
`git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `ecde1451d9a3298a9cf5ebf1e28635494c5f7637`. The PR file list
and `git diff --name-only ecde1451d9a3298a9cf5ebf1e28635494c5f7637..HEAD`
returned the same five paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-01.md`
- `reviews/146-m9-client-ui-impl-02.md`
- `reviews/146-m9-client-ui-impl-03.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through `codex exec` as an
external process. Mode is Claude Code, implementation review,
`design: none`. The PR comment records the owner's decision to fix the
round-three blocker and hold this round before merging.
[Owner decision and dispositions](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7351783659)

## Round 3 findings at this revision

10. **non-blocking, resolved for persistence and replay.** Extend horizon now
    appends `SetHorizon {ticks}` at the current tick. Replay applies it at
    that tick before stepping further, the checkpoint records the horizon in
    force, and Quit sees the increased order count. The inventory tests both
    an immediate Quit prompt and save, quit and resume beyond the old bound.
    G12 and the edited #147 carry the order and replay requirement.
    Finding 14 covers the separate effect on continued play.
    (`docs/m9-client-ui.md:512`, `docs/m9-client-ui.md:552`,
    `docs/m9-client-ui.md:626`, `docs/m9-gaps.md:318`.)
    [#147](https://github.com/diegoami/rt3engine/issues/147)

11. **non-blocking, resolved in the two examples.** The synthetic success
    case requires both segments to clear both station polygons and gives a
    crossing counterexample. The rotated-footprint check compares against
    the same rectangle at heading zero. Finding 15 covers conflicting
    wording elsewhere in the design.
    (`docs/m9-client-ui.md:464`, `docs/m9-client-ui.md:619`.)

12. **non-blocking, resolved.** G5 now links to the rail infrastructure
    section for the inner tag `0x396d` and 36-byte stored records. The
    evidence table confirms both, and G5 keeps #62 as investigation history.
    (`docs/m9-gaps.md:184`, `docs/evidence/gmc-save-v1.md:128`.)

13. **non-blocking, resolved.** The edited #135 and #143 agree with G1
    and G9. There are four DDS filename matches for 110 of 111 descriptor
    stems. Both issues limit the association to filenames and treat
    heading-dependent selection as a hypothesis.
    (`docs/m9-gaps.md:84`, `docs/m9-gaps.md:256`.)
    [#135](https://github.com/diegoami/rt3engine/issues/135) ·
    [#143](https://github.com/diegoami/rt3engine/issues/143)

## Findings on the current design

14. **blocking. Extend horizon must also keep the economy advancing.**
    The design raises the tick bound and allows play without a horizon by
    default (`docs/m9-client-ui.md:512`, `docs/m9-client-ui.md:523`).
    The current session derives its tick bound from `rules.months` and
    separately stops monthly economy updates at that same month count
    (`crates/engine/src/session.rs:183`, `crates/engine/src/session.rs:356`).
    In a scratch test I booted the existing synthetic one-month session,
    stepped to tick 50, raised only `horizon_ticks` to 100 and stepped
    again. Tick 100 reported month 1. A two-month control at tick 100
    reported month 2. Repeating the extension at tick 50 produced the same
    canonical session text, so the proposed tick and digest equality at
    `docs/m9-client-ui.md:626` would pass with a frozen economy. Define
    how the monthly economy and its displayed date advance in extended
    and unbounded play. Carry that behavior through G12 and #147, and
    assert an economy month advances beyond the old bound in the extension
    check as well as verifying the replay digest
    (`docs/m9-gaps.md:313`).

15. **non-blocking. Remove the unconditional footprint statement from
    the connection-point rule.** It says a path ending at a connection
    point “never triggers `CrossesFootprint`” even though its own example
    correctly refuses a segment that approaches an east connection from
    the west through the station. The whole-segment validation rule and
    test already give the intended behavior. State that the point is
    outside the polygon and that every segment still goes through the
    crossing check (`docs/m9-client-ui.md:362`, `docs/m9-client-ui.md:424`,
    `docs/m9-client-ui.md:471`).

## Verification

- Read #134, the PR discussion, #8, #62, #107–#112 and all twelve gap issues.
  #135–#145 match G1–G11 and #147 tracks G12. All are open and labelled
  `re`. G1–G3 and G12 carry `p1`, and G4–G11 carry `p2`. GitHub lists
  #134 in the PR's closing references. The documents cover the interface,
  gap methods and priorities, all five UX dispositions and the proposed
  claim adjustments. Section 3 references the owner-only mockups as
  requested. I could verify the reference. The private images were
  unavailable for inspection. The clean-review and merged deliverables
  in #134 remain pending.
  [#134](https://github.com/diegoami/rt3engine/issues/134)
- The diff leaves the canonical milestone claims and decision 0005 intact.
  The design preserves C1's independent editor or oracle correlation,
  C2's presentation-free core and exact order tests, C4's integer CPU
  golden and native Windows check, C5's crossing refusal and digest replay,
  and the owner's native Windows C6 session. The C6 starting save remains
  an owner choice. C3's transactional and replay checks remain in scope,
  with finding 14 affecting the continuation behavior. Section 10 lists
  the proposal changes for a separate, owner-decided review.
- Reproduced #135 and #137 in scratch space with a read-only installation
  and the private save supplied by absolute path. The station probe
  returned 205 linked records, zero skips, 202 matches modulo π, 103
  modulo 2π, two in the opposite sense and a 96.4-unit maximum anchor
  separation. The building-type probe returned 8 empty grids, 161 with
  value 1 alone, 1 with values 1/2/3 and 20 with values 1/4. The documents
  mark these measurements as probes. A read-only inventory of `Data/2D`
  confirmed the four file-type counts in G9 and the 110 of 111 filename
  groups. No emulator or oracle was started.
- All 35 local Markdown links and anchors resolved, and
  `git diff --check` passed. The diff contains Markdown only. I found
  no machine-specific paths or original game assets. A scan of both
  design documents against the installed language table found no verbatim
  original string of 14 or more characters. The original UI text
  references use string IDs.
- Ran the gates' underlying commands in a scratch copy because `make`
  was unavailable. Formatting, Clippy, the install-backed evidence
  check and the evidence skip regression passed. The workspace test run
  hit three observer tests that require a listening socket. A direct
  loopback bind returned `Operation not permitted`. All other tests
  passed, including the six integration suites and the doctest run
  executed separately after the workspace command stopped. No hosted
  check run surfaced for the target revision.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains.
