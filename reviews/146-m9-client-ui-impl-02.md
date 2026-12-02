# PR #146 implementation review, round 2

Revision covered is `bb9bdfe4a754060cbf0e2cd02a5e6195b4ee2169` on
`docs/134-client-ui`. Both `gh pr view 146 --json headRefOid,files` and
`git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `ecde1451d9a3298a9cf5ebf1e28635494c5f7637`.
`git diff --name-only ecde1451d9a3298a9cf5ebf1e28635494c5f7637..HEAD`
and GitHub returned the same three paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), run through `codex exec` as an
external process. Mode is Claude Code, implementation review, `design: none`.

## Round 1 findings at this revision

1. **blocking, remains open.** S6 separates the saved route from the running
   schedule (`docs/m9-client-ui.md:221`). The design now rejects junctions
   and loops, and binds the train and ordered station slots in dispatch
   (`docs/m9-client-ui.md:326`, `docs/m9-client-ui.md:425`). The success case
   still fails its own validation. It snaps to the station's building anchor
   and commits `[A, V, B]` (`docs/m9-client-ui.md:333`,
   `docs/m9-client-ui.md:434`), but any segment that intersects a building
   footprint triggers `CrossesFootprint` (`docs/m9-client-ui.md:394`).
   For a synthetic station whose footprint encloses its anchor, A→V
   necessarily intersects the interior. Exempting the exact endpoint would
   leave part of the segment inside the footprint. Define a declared legal
   connection point outside the station footprint and use it in the success
   case and the station-to-chain association. If the populated save is used
   for C6, spell out how extending its existing line and dispatch fit into
   one sequence. The description at `docs/m9-client-ui.md:347` lists them as
   separate possibilities.

2. **blocking, remains open.** Free-end completion now has explicit touch and
   keyboard paths (`docs/m9-client-ui.md:287`, `docs/m9-client-ui.md:317`).
   The raw event contract at `docs/m9-client-ui.md:270` has no normalized
   click or double-click event or timing input, and the state machine acts on
   the first click immediately. At a snap target the first click commits and
   leaves the tool drafting from the new end. The second click in the required
   double-click sequence (`docs/m9-client-ui.md:437`) then targets that new
   draft. Away from a snap target the first click adds a vertex, leaving the
   double-click vertex behavior unspecified. Specify which layer recognizes
   the gesture and how it yields exactly one commit with the intended
   vertices. Exercise both cases in the C2 input sequence.

3. **blocking in round 1, resolved for forward play.** Order ticks and the
   checkpoint tick reconstruct the elapsed ticks between orders and after the
   last one. Quit now checks tick as well as order count
   (`docs/m9-client-ui.md:457`, `docs/m9-client-ui.md:470`).
   The toast is a UI check and the independent C3 checks are cited
   (`docs/m9-client-ui.md:473`, `docs/m9-client-ui.md:543`). Finding 10
   addresses the newly exposed reset case.

4. **blocking in round 1, resolved.** Orientation provenance is per object and
   limited to the evidence's scope. Station alignment is reported with
   exceptions, and extent retains its own badge
   (`docs/m9-client-ui.md:157`, `docs/m9-client-ui.md:172`,
   `docs/m9-client-ui.md:180`). The probe supports the turning sense and
   leaves the front open. Section 10 keeps the claim wording as an owner
   proposal (`docs/m9-client-ui.md:547`).

5. **blocking, remains open for G12.** G5 and #139 now cover both signals and
   depots, keep their status open, and give a method
   (`docs/m9-gaps.md:186`). #147 gives G12 its own tracking, method and effort.
   It has only `p1`, and the register calls this a deliberate exception
   (`docs/m9-gaps.md:309`). #134 explicitly includes the AI schedule gap and
   requires a new `re` issue per gap. The PR reply explains the
   classification without an owner signature, and #134 has no comments
   recording an exception. Apply the requested label or record the
   owner's decision to except G12.

6. **non-blocking in round 1, resolved.** The C4 row cites the committed public
   synthetic scenario, golden comparison, independent footprint/track/train
   changes, non-skipping test and Windows hash and live-window evidence. The
   table defers to the full claim (`docs/m9-client-ui.md:528`,
   `docs/m9-client-ui.md:541`).

7. **non-blocking, partly resolved.** The triangle sampler, median origin step,
   point-level water rule and corner offsets now match their cited evidence
   or are explicitly declared (`docs/m9-client-ui.md:133`,
   `docs/m9-client-ui.md:188`, `docs/m9-client-ui.md:393`,
   `docs/m9-gaps.md:159`). Specify that the graph over measured corners
   at `docs/m9-client-ui.md:333` is a proposed input to the declared path
   model. The current production graph reads the origin triple
   `+12/+16/+20` (`docs/evidence/rail-v1.md:128`). The measured corner-edge
   result agrees on the populated fixture, but neither establishes that the
   two graph algorithms agree in general nor specifies which graph to use
   for snapping and dispatch.

8. **non-blocking, partly resolved.** G3 and the edited #137 distinguish
   the checked blob length from the probe's four-bit interpretation
   (`docs/m9-gaps.md:121`, `crates/rt3-kit/src/typed.rs:176)). The map
   rotation controls no longer imply a step size (`docs/m9-client-ui.md:117`).
   G9 correctly counts 111 descriptors and 110 corresponding DDS groups
   and marks the heading hypothesis, but G1 still says **each** descriptor
   has four variants (`docs/m9-gaps.md:84`, `docs/m9-gaps.md:252`).
   A local archive-table count reproduced 111, 110 and 110 matching stems.
   Align G1's quantifier and keep the descriptor-to-texture relation at
   the filename-match level until the descriptor is read.

9. **non-blocking in round 1, resolved.** G6 links to both destination sections,
   and G10 includes #144's placeholder-count check
   (`docs/m9-gaps.md:206`, `docs/m9-gaps.md:275`).

## New findings

10. **blocking.** Define what Reset does to the joined log and checkpoint.
    The client offers Reset at the horizon, but the stated replay contract
    only advances from boot to successive `at_tick` values
    (`docs/m9-client-ui.md:450`, `docs/m9-client-ui.md:457`).
    The observer Reset returns the clock to zero and resets economy, company
    and train state (`crates/rt3ctl/src/observe_cmd.rs:451`,
    `crates/engine/src/session.rs:328`). With an order at tick 30 followed
    by Reset and a save at tick 0, the stated replay would have to step from
    30 back to 0. Define either a new session and log on Reset or a replayable
    reset transition, with a matching save/resume check.

11. **blocking.** Specify how the session digest distinguishes different
    accepted builds and schedules. The replay check promises that the
    digest verifies the rebuilt session, but G12's digest change only adds
    the two AI next-start counters
    (`docs/m9-client-ui.md:322`, `docs/m9-gaps.md:300`,
    `docs/m9-gaps.md:305`). The current canonical text hashes the
    clock, companies, active train snapshots and economy, with no player
    track geometry or assigned route
    (`crates/engine/src/session.rs:453`, `crates/engine/src/session.rs:489`).
    Two different accepted paths saved at the same tick before dispatch
    can therefore have the same digest even after adding both counters.
    Specify that the joined session digest distinguishes this order-derived
    state, and give the replay check a case that would catch a dropped or
    changed build before the train moves. The C3 hash remains the session
    snapshot digest.

12. **blocking.** Remove localized payload from G5.
    The inline label for `RT3.lng` 3319 in `docs/m9-gaps.md:190` matches
    the installed text. Keep the ID and the industry type key, and describe
    what they identify in the register's own words. The project requires
    original UI strings to be referenced by ID only
    (`docs/m9-client-ui.md:29`, `docs/m9-gaps.md:275`).

13. **non-blocking.** S5 omits the station alignment and its provenance even
    though the orientation rule says S5 shows it
    (`docs/m9-client-ui.md:180`, `docs/m9-client-ui.md:220`).
    Include the alignment and the open or declared state in the panel
    inventory so the implementation and its tests have the same target.

## Verification

Read #134, the PR replies, #8, #62, #107–#112, #135–#145 and #147.
The eleven G1–G11 issues are open, carry `re`, and match the register's gap
IDs, topics and priorities. The edited #139 and #137 match the signal/depot
and blob-layout dispositions above. #147 is open and matches G12's method
and C3 priority. GitHub lists #134 as the closing issue and reports the
`check` job successful.

The design covers the requested screens, panels, input, rendering,
accessibility and architecture, and section 8 dispositions all five UX
issues. Section 10 leaves the adjustments for the owner. The three-file
diff leaves `docs/milestones.md` untouched. The layered 2D product view,
native Windows target, Linux CPU gate and later 3D layer match decision 0005.
The owner-only mockup is referenced. Its contents were unavailable for
inspection. The clean-review and merge items in #134 remain pending.
All 32 local Markdown links and anchors resolve.
`git diff --check` passed. The diff contains no game assets or
machine-specific paths. Finding 12 records the localized text.

Reproduced both read-only probes from scratch outside the repository. #135,
with the private save passed by absolute path, reported 205 linked records,
zero skips, 202 matches modulo π, 103 modulo 2π, two for the opposite sense
and a 96.4-unit maximum anchor separation. #137 reported 8 empty grids,
161 with value 1 alone, 1 with values 1/2/3 and 20 with values 1/4. These
are scoping observations. The independent heading correlation and mask
semantics remain open. No emulator or oracle was started. I relied on the
reported PR CI for the repository gates.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Six blocking findings remain.
