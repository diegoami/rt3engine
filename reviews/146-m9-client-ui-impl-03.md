# PR #146 implementation review, round 3

Revision covered is `aef6791279405c19ad8529e15cc92683f2b09d62` on
`docs/134-client-ui`. Both `gh pr view 146 --json headRefOid,files` and
`git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `ecde1451d9a3298a9cf5ebf1e28635494c5f7637`. The GitHub file list
and `git diff --name-only ecde1451d9a3298a9cf5ebf1e28635494c5f7637..HEAD`
returned the same four paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-01.md`
- `reviews/146-m9-client-ui-impl-02.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through `codex exec` as an
external process. Mode is Claude Code, implementation review, `design: none`.

## Round 2 findings at this revision

1. **non-blocking, round 2 finding 1 resolved.** The declared station
   connection points are outside the footprint and determine chain membership
   (`docs/m9-client-ui.md:362`, `docs/m9-client-ui.md:374`). The synthetic
   sequence uses those points for the build and lists the resulting buy and
   dispatch orders. The populated-fixture sequence now extends the existing
   line, redispatches the saved train, plays, saves, quits and resumes
   (`docs/m9-client-ui.md:464`, `docs/m9-client-ui.md:485`). The starting
   scenario remains an explicit owner question. Finding 11 addresses the
   wording of the footprint check.

2. **non-blocking, round 2 finding 2 resolved.** Timestamped input drives
   a core recognizer. The second click commits the vertex already added by
   the first on open ground, or is absorbed after a snap commit. Both
   cases are in the sequences and C2 inventory
   (`docs/m9-client-ui.md:270`, `docs/m9-client-ui.md:323`,
   `docs/m9-client-ui.md:466`, `docs/m9-client-ui.md:481`,
   `docs/m9-client-ui.md:617`).

3. **non-blocking, round 2 finding 5 resolved.** #147 is open with `re`
   and `p1`. Its body covers G12's AI counters, order-derived state and
   order ticks, and explains the label. G5 and the edited #139 cover
   signals and depots, keep their status open and give the lookup method
   (`docs/m9-gaps.md:188`, `docs/m9-gaps.md:299`,
   `docs/m9-gaps.md:317`).

4. **non-blocking, round 2 finding 7 resolved.** The origin-based graph and
   the proposed corner-edge graph are described separately. The design
   requires one connectivity model for snapping, validation and movement.
   The 60-edge agreement is scoped to the populated fixture
   (`docs/m9-client-ui.md:353`, `docs/evidence/rail-v1.md:36`,
   `docs/evidence/rail-v1.md:79`, `docs/evidence/rail-v1.md:128`).

5. **non-blocking, round 2 finding 8 resolved.** G1 gives 110 of 111
   descriptors with matching DDS filenames and leaves the relationship
   and heading hypothesis open. G9 reports the same counts, which I
   reproduced from the archive tables
   (`docs/m9-gaps.md:84`, `docs/m9-gaps.md:250`). #137 still
   distinguishes checked blob framing from the probe's nibble interpretation.
   The map rotation controls specify no step size
   (`docs/m9-gaps.md:123`, `docs/m9-client-ui.md:117`).

6. **non-blocking, round 2 finding 10 resolved.** New session replaces
   in-place Reset. It starts at tick zero with a fresh log and checkpoint.
   The check requires the old checkpoint to retain its digest
   (`docs/m9-client-ui.md:508`, `docs/m9-client-ui.md:512`,
   `docs/m9-client-ui.md:616`). The separate Extend horizon action
   introduces the replay problem in finding 10 below.

7. **non-blocking, round 2 finding 11 resolved.** The proposed session
   snapshot digest covers track paths, consists, chain bindings and running
   schedules as well as the AI counters. The test distinguishes two
   same-tick builds and rejects a replay with a dropped or altered order
   before any train movement. G12 and #147 carry the same requirement
   (`docs/m9-client-ui.md:525`, `docs/m9-client-ui.md:615`,
   `docs/m9-gaps.md:311`).

8. **non-blocking, round 2 finding 12 resolved.** G5 and edited #139
   reference string 3319 by ID and use the internal building type key
   `MilitaryDepot`. The surrounding strings are described in the
   register's own words (`docs/m9-gaps.md:144`, `docs/m9-gaps.md:192`).

9. **non-blocking, round 2 finding 13 resolved.** S5 now lists the station's
   orientation provenance and its measured alignment angle. The alignment
   is declared until the G2 check lands and open when the station has no
   attached piece (`docs/m9-client-ui.md:180`, `docs/m9-client-ui.md:220`).

## Findings on the current design

10. **blocking.** Define how **Extend horizon** survives save and replay.
    The client changes the horizon in the same session
    (`docs/m9-client-ui.md:505`). The replay contract describes boot,
    timestamped orders and the final tick, and Quit only detects changed
    ticks or order count (`docs/m9-client-ui.md:517`,
    `docs/m9-client-ui.md:540`). The current session stops stepping at the
    horizon and includes that horizon in the C3 snapshot digest
    (`crates/engine/src/session.rs:348`,
    `crates/engine/src/session.rs:365`, `crates/engine/src/session.rs:467`).
    In a scratch test I booted two identical synthetic sessions with a
    horizon of 50. Changing the live horizon to 80 changed the digest at
    tick 50. After requesting 15 more ticks, the live run reached 65 while
    replay from the original boot state stopped at 50. A player can also
    extend a saved session, immediately quit and lose the change without
    a prompt. Specify the persisted horizon, how replay restores it before
    stepping past the old bound, and how the unsaved change is detected.
    Exercise save, quit and resume after an extension in the C3 design.

11. **non-blocking.** Tighten the geometry wording in the C5 examples.
    An endpoint outside a footprint does not prove that the approaching
    segment clears it. For a station at the origin with half-length 10,
    its east connection is at x = 18. A segment from x = −20 on the same
    axis reaches that connection by passing through the footprint.
    State that the synthetic success path approaches both points from
    outside and clears both polygons. The actual segment rule already
    covers the counterexample (`docs/m9-client-ui.md:362`,
    `docs/m9-client-ui.md:424`, `docs/m9-client-ui.md:464`). In the
    rotated-footprint test, name the box as the **unrotated footprint**.
    A path that clears the bounding box of the rotated footprint cannot
    hit the polygon inside it (`docs/m9-client-ui.md:607`).

12. **non-blocking.** Point G5's track-line framing statement at
    `docs/evidence/gmc-save-v1.md:122`, which records the inner tag,
    record size and five populated records. #62 lists the writer-side
    pairing as a candidate and calls out a duplicate outer tag. Keep #62
    for the investigation history (`docs/m9-gaps.md:184`).

13. **non-blocking.** Bring the sprite wording in the source issues into
    line with the register. #135 says “four variants per building,” and
    #143 describes the suffixes as sprite variants. The archive counts
    establish 110 complete DDS filename groups for 111 descriptor stems.
    The descriptor association and the heading interpretation remain open
    (`docs/m9-gaps.md:84`, `docs/m9-gaps.md:254`). Both issues otherwise
    match the gap, method and claim priority in the register.

## Verification

- Read #134 and the per-finding PR replies, the related #8, #62 and
  #107–#112, and all gap issues #135–#145 and #147. The CLI returned the
  initial PR target proof, then subsequent API calls failed. I used the
  GitHub connector to read the issues and comments and to verify the
  successful `check` run on this SHA. I could not independently refresh
  GitHub's list of automatic closing references.
  [Round 2 replies](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7347853272)
  · [CI run](https://github.com/diegoami/rt3engine/actions/runs/46897863729)
- All twelve gap issues exist, are open and carry `re`. G1–G3 and G12 carry
  `p1`, and G4–G11 carry `p2`. The register gives the requested methods,
  effort and priorities. The interface covers the screens, modes, layered
  architecture, orientation, interaction and accessibility inventory and
  dispositions all five UX issues. The mockups are referenced at
  `docs/m9-client-ui.md:256`. Their private contents were unavailable for
  inspection. The clean-review and merge items in #134 remain pending.
- The C1 editor correlation remains required. C2's input tests, C4's CPU
  golden and native Windows checks, and C5's crossing refusal and replay
  are retained. The C6 scenario remains for the owner. The design follows
  decision 0005's layered 2D-first route, native Windows target and Linux
  CPU gate. The diff leaves `docs/milestones.md` untouched. The proposed
  adjustments are reserved for the owner in `docs/m9-client-ui.md:620`.
  Finding 10 concerns the design's ability to satisfy the existing C3 claim.
- Reproduced #135 and #137 in scratch space outside the repository with
  the populated save supplied by absolute path. #135 returned 205 linked
  records, zero skips, 202 matches modulo π, 103 modulo 2π, two in the
  opposite sense and a 96.4-unit maximum anchor separation. #137 returned
  8 empty grids, 161 with value 1 alone, 1 with values 1/2/3 and 20 with
  values 1/4. The documents identify these as probes. No emulator or
  oracle was started. The installation was read-only.
- All 34 local Markdown links and anchors resolved, and `git diff --check`
  passed. The diff contains Markdown only. I found no original game assets
  or machine-specific paths. A local scan of the two documents found no
  complete installed language string of 14 characters or more. I relied
  on the PR's CI for the repository gates.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
One blocking finding remains and goes to the owner under the round-three rule.
