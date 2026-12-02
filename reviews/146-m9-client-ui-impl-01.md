# PR #146 implementation review

Revision covered is `b14c54efed13b80dcfb394dc1b168e2cbb1f6b9a` on
`docs/134-client-ui`. The two files checked are `docs/m9-client-ui.md` and
`docs/m9-gaps.md`. `gh pr view 146 --json headRefOid,files` and
`git rev-parse HEAD` returned the same revision. `git merge-base origin/main
HEAD` returned `ecde1451d9a3298a9cf5ebf1e28635494c5f7637`, and
`git diff --name-only ecde1451d9a3298a9cf5ebf1e28635494c5f7637..HEAD`
returned exactly the PR's two paths.

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol)), run through `codex exec` as an
external process. Mode is Claude Code, implementation review, `design: none`.

## Findings

1. **blocking** — Specify an end-to-end build and dispatch path that works
   with the starting save. `docs/m9-client-ui.md:305` allows snapping to a
   station's attached piece, and `docs/m9-client-ui.md:343` proposes joining
   that new path to the graph. Both passenger stops on the fixture attach to
   interior pieces (`docs/evidence/rail-v1.md:407`). An extra edge on either
   interior piece creates a degree-three node, which
   `crates/engine/src/movement.rs:67` rejects. A free-standing path can also
   pass every listed build rule without connecting any stops. S10 nevertheless
   offers arbitrary stops and the inventory expects
   `AssignSchedule{stops, dwell}` (`docs/m9-client-ui.md:357`,
   `docs/m9-client-ui.md:440`). The current order takes only `dwell_ticks`
   and gets both stops from the built track's endpoints
   (`crates/engine/src/orders.rs:81`, `crates/engine/src/orders.rs:161`).
   Spell out the supported topology, how selected stops and the train bind to
   it in the logged order, and what the UI refuses when there is no route.
   Include a sequence that builds usable track and then dispatches over it.
   Separate the saved route from the player's declared schedule in S6
   (`docs/m9-client-ui.md:204`).

2. **blocking** — The tool state machine leaves a free-end build without a
   specified touch completion and gives a single click two meanings.
   `docs/m9-client-ui.md:279` advances the draft on “release/click”,
   while `docs/m9-client-ui.md:319` uses a click to add a vertex and reserves
   completion for a double click or release on a snap target. The input
   bindings at `docs/m9-client-ui.md:265` give touch no equivalent for
   finishing away from a snap target. Define which event adds a vertex, which
   commits, and how touch and keyboard users reach Commit. The C2 sequence at
   `docs/m9-client-ui.md:436` should exercise that same contract.

3. **blocking** — Save and replay omit elapsed play from the interaction
   contract. `docs/m9-client-ui.md:291` says the log reproduces the session
   digest, and `docs/m9-client-ui.md:367` advances the clock through Play and
   Step without specifying how tick advancement is reproduced. Quit asks
   about “unsaved orders” at `docs/m9-client-ui.md:379`, so a player who
   saves, runs a trip without a new build or dispatch, and quits may lose that
   progress without a prompt. Define how replay obtains deterministic tick
   progression and how Quit detects unsaved changes to checkpointed state.
   The immediate digest comparison at `docs/m9-client-ui.md:443` is a UI
   check. Link it to the separate C3 resumed-versus-uninterrupted digest and
   interrupted-write checks in `docs/milestones.md:341`.

4. **blocking** — Apply corroboration to the orientation supported by the
   evidence. `docs/m9-client-ui.md:155` makes all footprints dashed before
   C1 and all solid with a front notch after it. C4 requires a declared tag
   for each still-unverified orientation (`docs/milestones.md:356`), and
   C1 explicitly lets track and station fields remain open
   (`docs/milestones.md:327`). G1's experiment concerns a representative
   building and G2 still has three off-axis cases
   (`docs/m9-gaps.md:77`, `docs/m9-gaps.md:105`). Keep the tag on any
   orientation outside the corroborated scope and preserve the independent
   extent label. Qualify “parallel to its track” at
   `docs/m9-client-ui.md:171` as a measured, per-object relation with
   exceptions. At `docs/m9-client-ui.md:452`, describe the turning sense as
   supported by the probe. Section 10 correctly leaves the proposed claim
   wording for the owner.

5. **blocking** — The register misses two explicit pieces of #134's gap
   deliverable. G5 jumps from bridges and tunnels to ruling out signals
   (`docs/m9-gaps.md:170`). The absence of a signal keyword in the local
   language table is a search result. It cannot establish the absence of the
   interaction. Depots have no disposition, even though IDs 580 and 3319
   mention them. Record the status and method for depots and the limits of
   the signal check in G5 and #139. G12 explicitly has “no new issue”
   (`docs/m9-gaps.md:40`, `docs/m9-gaps.md:274)). #134 includes the AI
   schedule digest gap and requires a new `re` issue per gap. #112 has no
   `re` label and its acceptance covers checkpoint/log recovery rather
   than the AI schedule in the digest. Give G12 the required tracking,
   including a method and effort, or record an owner-approved exception to
   #134.

6. **non-blocking** — Complete the C4 inventory's pointers to the fixed
   checks. The C4 row at `docs/m9-client-ui.md:441` gives one golden
   comparison, and the next row changes one provenance tag. The claim also
   requires a committed synthetic scenario, independent movement of the
   footprint, track and train, a non-skipping public test, and the native
   Windows hash and live-window evidence (`docs/milestones.md:361`).
   Reference those exact checks so the inventory cannot be used as a shorter
   acceptance list.

7. **non-blocking** — Correct the terrain and track evidence attributions.
   The sampler selects one of two triangular planes
   (`docs/evidence/gmp-cities-v1.md:309`). It is not bilinear as stated at
   `docs/m9-client-ui.md:135`. The zero/NaN rule belongs to the terrain PNG,
   and the design should specify how it classifies a point in a cell with
   mixed corner values for `InWater`
   (`docs/m9-client-ui.md:335`). At `docs/m9-client-ui.md:133`, 34.2 units
   is the private fixture's median origin step, and at
   `docs/m9-client-ui.md:305` graph connectivity is declared. The library
   distinguishes that graph from the measured corner triples
   (`docs/evidence/rail-v1.md:30`, `docs/evidence/rail-v1.md:118`,
   `crates/rt3-kit/src/rail.rs:541`). At `docs/m9-client-ui.md:174` and
   `docs/m9-gaps.md:154`, give the four corner start offsets or the complete
   span through +64, and leave the original curve and junction semantics
   open as G4 does.

8. **non-blocking** — Keep the register's asset and format statements within
   their evidence. `docs/m9-gaps.md:121` should describe the dimensions and
   blob length as decoded and the four-bit sample interpretation as the
   probe's reading. `BuildingType::parse` computes and checks the length
   (`crates/rt3-kit/src/typed.rs:176)). It exposes no samples. At
   `docs/m9-gaps.md:84` and `docs/m9-gaps.md:232`, distinguish the
   four-suffix DDS sets from the `.imb` names. The local PK4 tables have
   110 complete four-variant DDS groups under the `2D` prefix and zero
   complete `.imb` groups. State the sprite-to-heading link as a hypothesis.
   At `docs/m9-client-ui.md:117`, IDs 1803/1804 identify rotation controls.
   They give no 90-degree increment. Keep the M9 north-up choice and omit
   the unsupported increment or cite a separate observation.

9. **non-blocking** — Tighten the gap cross-references.
   `docs/m9-gaps.md:190` links to *Saved consists* for the route fields and
   current index. Those are in *Train destinations* and *Resolved train
   destinations* (`docs/evidence/rail-v1.md:269`,
   `docs/evidence/rail-v1.md:395`). At `docs/m9-gaps.md:254`, carry over
   #144's placeholder-count check for localized strings. Existence alone
   misses an ID whose arguments the UI cannot supply.

## Verification

Read #134, #62, #8, #112, #107–#111 and #135–#145. The eleven linked issues
exist, are open, carry `re`, and align with the G1–G11 topics and stated
priorities. Section 8 records a disposition for all five UX issues.
Section 10 lists owner proposals only. The PR contains no changes to
`docs/milestones.md`, and GitHub lists #134 as its closing issue.
The 2D-first structure and native Windows target agree with decision 0005.
The Markdown paths and anchors resolve. The diff contains no assets,
localized string payloads or machine-specific paths. The owner-only mockup
is referenced as #134 allows. Its contents were unavailable for inspection.

The read-only #135 probe ran from a scratch Cargo project with the private
save passed by absolute path. It reported 205 linked records, zero skips,
202 matches modulo π, 103 modulo 2π, two for the opposite sense, and a
96.4-unit maximum anchor separation. The #137 probe, run from scratch with
its input glob pointed at the installation, reported 8 empty grids, 161
with value 1 alone, 1 with values 1/2/3 and 20 with values 1/4. These
reproduce the probe summaries. They leave C1's independent corroboration
and G3's format semantics open. `git diff --check` passed. The repository
build gates were not rerun for this docs-only review.

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Five blocking findings remain.
