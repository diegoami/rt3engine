# PR #151 implementation review, round 2

Revision covered is `8491a6b2f2bdcb3e7cacb4518fb09e22bfef9dc0` on
`docs/149-train-position`. Both `gh pr view 151 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The PR file list and
`git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same four paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-05.md`
- `reviews/151-train-position-impl-01.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), working in a fresh Codex session as
an external reviewer. Mode is Claude Code, implementation review, `design: none`.
[PR #151](https://github.com/diegoami/rt3engine/pull/151) ·
[Issue #149](https://github.com/diegoami/rt3engine/issues/149)

The round 1 file matches its posted comment. GitHub recorded the comment
at 21:22:25 UTC, a few seconds after the fix commit was pushed. The first
posting attempt failed with a GitHub GraphQL error, per the handoff. Round
1 covers `5e7f640`; this round covers the fix at `8491a6b`.
[Round 1 comment](https://github.com/diegoami/rt3engine/pull/151#issuecomment-7359186543)

## Round 1 findings at this revision

16. **blocking in round 1, resolved.** The client now gets its horizontal
    position and heading from the saved quads. It reads `+12/+16` as world
    `(x, z)` and follows the two legs through the shared-edge midpoint. In
    each convex quad the corresponding leg joins two points inside or on
    its boundary. The movement-model fraction preserves the declared timing.
    In scratch I reproduced the 83.1-cell initial offset from projecting the
    legacy tuple on the populated full path. All 60 consecutive pairs had
    exactly one matching edge, and all 61 quads were convex with their anchors
    inside. The design and C4 inventory meet the design-side requirements of
    #149. (`docs/m9-client-ui.md:198–255`, `docs/m9-client-ui.md:686`,
    `docs/evidence/rail-v1.md:65–111`.)

20. **blocking in round 1, resolved.** The design distinguishes the observer
    fields available today from the C4/C5 snapshot contract. The new
    `path_slots`, `segment`, and `fraction` identify the leg and progress.
    `TrackGraph::from_collection` preserves record order, and saved route
    resolution already uses `save.track.records[piece].slot` to match a
    graph index to a slot. `at_end` puts the train at the last anchor and
    takes heading from the last leg. A missing shared edge, a non-convex
    quad, or an outside anchor selects the straight world-centre segment
    and displays a badge that names the reason.
    (`docs/m9-client-ui.md:212–248`, `crates/rt3-kit/src/rail.rs:429–446`,
    `crates/engine/src/session.rs:566–570`,
    `crates/engine/src/movement.rs:264–285`,
    `crates/rt3ctl/src/observe_cmd.rs:477–491`.)

21. **blocking in round 1, resolved.** I ran the specified synthetic origins
    through the current `TrackGraph`, `Path`, and `Movement` in scratch.
    At half distance the legacy projection is `(25, 10)`, 90 world units
    from the required `(25, 100)`. The proposed fixture-free assertion
    therefore catches the coordinate error. The inventory exercises the
    future normal movement-to-snapshot-to-scene path and adds terminal and
    no-shared-edge cases. It names both `RT3_HOME` and `RT3_TRACK_SAVE` for the
    populated-save assertion. (`docs/m9-client-ui.md:686`,
    `crates/engine/src/movement.rs:279–295`,
    `crates/engine/tests/session.rs:237–251`.)

22. **blocking in round 1, resolved.** The signed review matches the posted
    comment through its verdict. The separately signed merge record preserves
    #146's unmet clean-review criterion and identifies #149 as the follow-up.
    The linked owner order precedes the 19:33:57 UTC merge by three seconds.
    The hosted run was created at 19:33:59 UTC, and its `check` job ran from
    19:34:03 to 19:34:25 UTC, green after the merge. Round 5 was posted at
    19:43:32 UTC. (`reviews/146-m9-client-ui-impl-05.md:141–174`.)
    [Owner order](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356374003) ·
    [Round 5 comment](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356623735) ·
    [CI run](https://github.com/diegoami/rt3engine/actions/runs/46953367402)

## Findings on the current design and record

23. **non-blocking. Define the pose for a zero-length leg during C4/C5.**
    A scratch path with equal consecutive origins was accepted, and
    `Movement::position` already uses fraction zero when consecutive
    cumulative distances are equal. Carry that guard into the snapshot
    calculation. The scratch graph also accepted origins `(10, 100, −5)`
    and `(10, 100, 5)`. Concentric 30- and 10-unit quads with those origins
    have a nonzero legacy length, no shared edge and coincident world
    anchors. The specified fallback determines the position but has no
    direction, including at the terminal pose. Give the renderer a defined
    heading for that case. The populated save has usable shared edges, and
    neither case prevents the #149 regression from distinguishing the
    legacy projection. (`docs/m9-client-ui.md:219–223`,
    `docs/m9-client-ui.md:240–245`, `crates/engine/src/movement.rs:169–181`,
    `crates/engine/src/movement.rs:279–285`.)

## Verification

- Findings 17–19 remain resolved. The refusal inventory distinguishes
  rejected starts, vertices and commits and requires the named reason and
  zero orders. G1 limits the zero X/Z observation to the 2,044 markers in
  the 18 non-empty shipped collections and retains all three components.
  G6 keeps the original run-state decoding gap open and points to the
  declared C4 mapping. G12 attributes `p1` to the C3 dependency and `re`
  to #134. GitHub lists both labels on #147. The #150 line wrap preserves
  the text, and the canonical milestone claims are unchanged.
  (`docs/m9-client-ui.md:450–469`, `docs/m9-client-ui.md:604–613`,
  `docs/m9-client-ui.md:685`, `docs/m9-gaps.md:50–57`,
  `docs/m9-gaps.md:210–225`, `docs/m9-gaps.md:329–334`.)
  [#134](https://github.com/diegoami/rt3engine/issues/134) ·
  [#147](https://github.com/diegoami/rt3engine/issues/147)
- All 38 local Markdown targets and anchors in the changed files resolved,
  and `git diff --check` passed. The diff contains Markdown and no
  machine-specific install paths or original game assets. GitHub lists
  #149 as the PR's closing issue. The PR description still calls the
  historical merge record a completion note and expands `RT3_HOME` in
  the round 1 gate excerpt.
  [PR #151](https://github.com/diegoami/rt3engine/pull/151)
- Both scratch probes and all 17 existing rail tests passed with the save
  and installation read-only. The round 2 head's hosted check passed
  Format, Clippy and Test. The C4 snapshot-to-scene assertion is specified
  in this docs change and runs once C4 implements that path. No emulator
  or oracle was started.
  [PR #151 CI](https://github.com/diegoami/rt3engine/actions/runs/46973618421/job/143794888888)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
No blocking finding remains.

## Completion

Merged as PR #151 (merge `7717d0e`) on this clean round, closing #149.
CI `check` green on the head (https://github.com/diegoami/rt3engine/actions/runs/46976020269/job/143803568639). `make fmt`, `make clippy` and
`make test` with RT3_HOME and RT3_TRACK_SAVE set: exit 0, 182 passed and 0
failed, on the merged `main` (`02fb2da`). Done-when items met as the PR
body lists them. Left open, non-blocking, from this round: finding 23, the
pose for a zero-length leg and for coincident anchors without a shared edge,
to be defined with the C4/C5 snapshot work.

— Claude Opus 5.5 (claude-opus-5-5), implementer
