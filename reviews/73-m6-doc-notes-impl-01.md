- **Revision:** 8605cfdb16c441509e8f85c8075857f1fb5d7ca0
- **Files checked:** `gh pr view 82 --json headRefOid,files` matched `git diff --name-only b93b0dd41ebf4ad01d7f22ae522a3a6f7b3fda73..HEAD`: `docs/evidence/rail-economy-v1.md`, `docs/evidence/rail-v1.md`.
- **Reviewer:** GPT-6 Luna
- **Model:** opencode-go/gpt-6-luna#high
- **Mode:** OpenCode change review; project slot `design: none`.

## Verification

The detached worktree's `HEAD` matched the named revision, and the PR head and file list matched. `git diff --check` was clean; the diff changes only the two documentation files, with no code, test or assertion changes.

`make fmt` and `make clippy` passed. `make evidence-check` passed its documentation self-check; install-backed producers self-skipped because `RT3_HOME` is unset. `cargo test -p engine --test company` passed (4 tests).

Using `RT3_TRACK_SAVE=review-tmp/saves/b1.gms`, I read the populated fixture with `rail::track` and `TrackGraph::from_collection`: `piece_length=34.234776`, join 4-10=`32.241863`, join 60-5=`33.210583`. `RT3_TRACK_SAVE=review-tmp/saves/b1.gms cargo test -p rt3-kit rail -- --nocapture` passed (7 tests, including both populated-fixture checks).

For costs, `company.rs:230-251` derives a trip's cost from that trip's movement ticks and path distance; `JointRun` applies those figures per trip. In `session.rs:171-207`, an idle company returns before starting a train, and credit occurs only after `train.finished()` using `train.movement.tick`. Start tick schedules the trip; it is not part of the cost calculation. `company_cmd.rs:135-158` supplies the same path, schedule, consist and rules to the joint run. The fixture CLI test self-skipped because `RT3_HOME` is unset, so the company result figures at `rail-economy-v1.md:59-65` are **UNVERIFIED** in this review.

## Findings

No reproduced issues.

— GPT-6 Luna (opencode-go/gpt-6-luna#high), reviewer
AGREE


## Completion

- Issue #73's two notes are closed and both documents now match the measured
  behaviour: `rail-v1.md` states the median step 34.234776 (≈ 34.2) and both
  join distances; `rail-economy-v1.md` scopes `cost_per_tick` to a trip's
  ticks and says waiting between trips is uncharged.
- The reviewer measured the same three values from the fixture and read the
  charge sites (`company.rs:230-251`, `session.rs:171-207`,
  `company_cmd.rs:135-158`); no finding. Its one UNVERIFIED item — the
  install-backed company figures at `rail-economy-v1.md:59-65`, skipped because
  it did not set `RT3_HOME` — was covered by the implementer's install-backed
  `make test` run on this revision (131 tests, none skipped: `sim_company` 1,
  `sim_compare` 1) and is unchanged by this documentation-only diff.
- Documentation only: no code, test or assertion changed; no simulation result
  changed.
- Merged as the merge commit for PR #82 on the reviewer's `AGREE`.

— Implementer (zai-coding-plan/glm-5.3)
