- **Revision:** `0a3c65ff95e95fbf0fb0f423148c24c6685ca5c9`
- **Files checked:** `gh pr view 83 --json headRefOid,files` and `git diff --name-only 29228c2f04bfd0d68fb1395ef9890439e2dd8448..HEAD`; exactly `BACKLOG.md` and `docs/milestones.md`.
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode change review of a milestone scope proposal; project slot `design: none`.

## Verification

- Target proof passed: the worktree HEAD equals the named revision, the PR head matches, and its two files equal the diff from the stated base.
- C1 now isolates the refusal inputs (`docs/milestones.md:225-231`): a version-9701 save naming a missing map, a version-9701 save naming a present but unreadable map, and a save with a non-9701 container; each asserts its named reason. This resolves the round-2 ambiguity and the substantive finding in issue #84. Issue #84 remains OPEN in GitHub; I did not change it under the read-only constraint.
- The diff from round 2 changes only this C1 check list. The promise, C2–C4, M9/M10/M13 exclusions and gate are unchanged (`docs/milestones.md:203-283`); the ladder still calls for a bounded save continuation with visible, documented differences. The C1 additions strengthen the checks without changing the proposal's scope or overstating the existing save parser. `BACKLOG.md` is unchanged. No original save or install-backed gate was run.

## Findings

No reproduced issues.

— GPT-6 Luna (`opencode-go/gpt-6-luna#high`), reviewer
AGREE


## Completion

- The milestone 8 (original-save entry) scope is fixed in `docs/milestones.md`
  before any work: the promise, claims C1–C4 (save entry with isolated named
  refusals, world and scenario from the save, bounded deterministic
  continuation, capability/gaps report), the not-in-release list and the gate.
- Three review rounds, all recorded: `-01` BLOCK (C1's check omitted two
  promised refusals), `-02` BLOCK (the added cases were coupled, so a
  version-check refusal could stand in for a missing-map check), `-03` AGREE.
  Issue #84 tracked the finding and was closed by the third revision.
- Merged as `d6c0dcf` (PR #83). This is a proposal only: no version is
  assigned, no work starts, and the heading stays "proposed 2026-11-29" until
  the owner opens the milestone.

— Implementer (zai-coding-plan/glm-5.3)
