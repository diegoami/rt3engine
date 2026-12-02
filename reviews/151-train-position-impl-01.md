# PR #151 implementation review, round 1

Revision covered is `5e7f6404101f11c8180a0c678483df620af02b01` on
`docs/149-train-position`. Both `gh pr view 151 --json headRefOid,files`
and `git rev-parse HEAD` returned this SHA. `git merge-base origin/main HEAD`
returned `6700d39b7a81874d47dd2ff673bd9a174baab158`. The PR file list and
`git diff --name-only 6700d39b7a81874d47dd2ff673bd9a174baab158..HEAD`
returned the same three paths.

- `docs/m9-client-ui.md`
- `docs/m9-gaps.md`
- `reviews/146-m9-client-ui-impl-05.md`

Reviewer is GPT-6.2 Sol (`gpt-6.2-sol`), working in a fresh Codex session as
an external reviewer. Mode is Claude Code, implementation review, `design: none`.
[PR #151](https://github.com/diegoami/rt3engine/pull/151) ·
[Issue #149](https://github.com/diegoami/rt3engine/issues/149)

## PR #146 round 5 findings at this revision

16. **blocking, partly resolved.** The coordinate correction is right.
    `TrackGraph::from_collection` reads `+12/+16/+20`, and `Path::from_graph`
    and `Movement::position` preserve and interpolate that tuple. The rail
    evidence establishes `+12/+16` as the horizontal anchor and `+20` as the
    first corner's first component. The proposed world polyline keeps the
    train's reference point on track when the anchors are inside convex quads
    and the quads share the chosen edge. Each leg then lies inside its own
    quad. In scratch, the populated save had all 60 consecutive movement
    pairs sharing an edge and all 61 quads convex with their anchors inside.
    Reading the legacy point as world coordinates displaced the full-path
    start by 83.1 terrain cells. The legacy distance can still supply the
    segment fraction without changing simulation timing. Findings 20 and 21
    cover the remaining design and regression-test defects.
    (`docs/m9-client-ui.md:198–229`, `crates/rt3-kit/src/rail.rs:398–445`,
    `crates/engine/src/movement.rs:103–112`, `crates/engine/src/movement.rs:264–295`,
    `docs/evidence/rail-v1.md:65–111`, `docs/evidence/rail-v1.md:128–130`.)

17. **non-blocking, resolved.** A refused start leaves `TrackIdle` with no
    draft. A refused vertex leaves the draft without that vertex. A failed
    commit keeps the draft editable and unchanged. Each check still requires
    the named reason and zero appended orders.
    (`docs/m9-client-ui.md:424–443`, `docs/m9-client-ui.md:659`.)

18. **non-blocking, resolved.** G1 limits the zero X/Z observation to the
    2,044 markers in the 18 non-empty shipped collections. It preserves all
    three components and specifies how the client handles non-zero X or Z.
    (`docs/m9-gaps.md:50–57`, `docs/evidence/gmp-building-markers-v1.md:37–47`.)

19. **non-blocking, resolved.** G12 assigns `p1` because C3 depends on it and
    attributes only the universal `re` requirement to #134. GitHub lists
    both labels on #147. (`docs/m9-gaps.md:329–334`.)
    [#134](https://github.com/diegoami/rt3engine/issues/134) ·
    [#147](https://github.com/diegoami/rt3engine/issues/147)

## Findings on the current design and record

20. **blocking. Specify the saved-train snapshot contract and the cases where
    it cannot supply a centre line.** The design says the snapshot supplies
    both ordered piece IDs and the fraction. Today's observer train JSON
    exposes one graph piece index, cumulative distance, the legacy tuple and
    status. The movement path and its cumulative lengths can supply the new
    fields internally, but the client cannot get them from that JSON today.
    At the terminal distance the existing position function returns the last
    piece alone. Separately, the graph uses proximity and record order. It
    never tests shared edges. A scratch two-piece chain with unit half-width
    squares and centres ten units apart was accepted and has no shared edge.
    Specify the new snapshot inputs and their identity mapping to saved
    quads, the terminal pose, and the declared drawing behavior when the
    pair has no usable shared edge or an anchor is outside its quad. This
    requires a design correction here. Issue #149 assigns the engine work to
    C4/C5 implementation.
    (`docs/m9-client-ui.md:208–219`, `crates/rt3ctl/src/observe_cmd.rs:477–491`,
    `crates/engine/src/movement.rs:35–41`, `crates/engine/src/movement.rs:264–285`,
    `crates/rt3-kit/src/rail.rs:449–486`, `crates/rt3-kit/src/rail.rs:500–510`.)

21. **blocking. Make the fixture-free C4 regression distinguish the legacy
    projection at the asserted fraction.** The inventory requires the two
    third components to differ individually from the anchor `z`. Their
    average can still equal the midpoint's `z`. With squares centred at
    `(10, 10)` and `(12, 10)`, and first-corner x values 9 and 11,
    `Movement::position` at half distance projects to `(11, 10)` under the
    old rule, exactly the expected midpoint. In the scratch probe, moving
    both squares to `z = 100` kept the old result at `(11, 10)` and put the
    correct midpoint at `(11, 100)`. Specify disambiguating fixture values
    and exercise the saved-train projection from movement state through the
    normal rendering path. For the install-backed case, name
    `RT3_TRACK_SAVE` as the second fixture input, as in the existing tests.
    The docs-only fix can put the assertion in the inventory now.
    (`docs/m9-client-ui.md:660`, `crates/engine/src/movement.rs:279–295`,
    `crates/engine/tests/session.rs:237–251`.)

22. **blocking. Preserve #146's historical done-when in the merge record.**
    The note correctly records the failed clean-review criterion at merge.
    The next sentence says a clean review of #149 meets that criterion.
    A clean review of #151 covers a different revision and closes the
    follow-up. It cannot change the result for #146. This is a material
    change to the criterion under `PRINCIPLES.md` (*Completion*).
    `reviews/README.md:42–48` also reserves the Claude-mode completion
    section for a clean round, which #146 never had. Keep the signed
    round 5 copy and record the owner-ordered merge and follow-up as history,
    with a direct link to the order and the actual timing of CI.
    (`reviews/146-m9-client-ui-impl-05.md:144–168`.)
    [#134 done-when](https://github.com/diegoami/rt3engine/issues/134) ·
    [Owner order](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356374003)

## Verification

- GitHub and the local merge parents confirm that #146 merged at
  `27ac59845b712c8f36b4bda5b145908f08b55dac` with head
  `860086e14e0b7a9d1cf9464581389abeec74a809` at 19:33:57 UTC, three seconds
  after the owner's order was recorded. Round 5 was posted at 19:43:32 UTC.
  The copied review matches the posted text through its verdict. The PR's
  reported local gate results agree with the note. The hosted run for the
  same head passed Format, Clippy and Test, with 178 passed and zero failed
  in the job log and the install-backed evidence check skipped. The hosted
  run was created at 19:33:59 UTC and finished after the merge.
  [PR #146](https://github.com/diegoami/rt3engine/pull/146) ·
  [Round 5](https://github.com/diegoami/rt3engine/pull/146#issuecomment-7356623735) ·
  [CI run](https://github.com/diegoami/rt3engine/actions/runs/46953367402)
- The #150 line wrap preserves the text. `docs/milestones.md` is unchanged.
  All 38 local Markdown targets and anchors in the three files resolved,
  and `git diff --check` passed. The repository diff adds no machine-specific
  paths, verbatim install text or original game assets. The PR #151
  description separately includes a machine-specific install path in its
  gate excerpt and should use `RT3_HOME` without expanding it.
  [PR #151](https://github.com/diegoami/rt3engine/pull/151)
- I used a scratch copy for the movement and rail probe, with the populated
  save read-only. I did not start an emulator or oracle. For the full gates
  on this Markdown-only revision I used the hosted check.
  [PR #151 CI](https://github.com/diegoami/rt3engine/actions/runs/46965711591/job/143765939797)

— GPT-6.2 Sol (gpt-6.2-sol), reviewer
Blocking findings remain.
