- **Revision:** `204fb2db25d8510524ce75d22ce9b6f6a7c7342e`
- **Files checked:** `gh pr view 83 --json headRefOid,files` and `git diff --name-only 29228c2f04bfd0d68fb1395ef9890439e2dd8448..HEAD`; exactly `BACKLOG.md` and `docs/milestones.md`.
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode change review of a milestone scope proposal; project slot `design: none`.

## Verification

- Target proof passed: the worktree HEAD equals the named revision, the PR head matches, and its two files equal the diff from the stated base.
- The M8 ladder row (`docs/milestones.md:20`) and proposed gate (`:277-280`) agree on a bounded original-save continuation with visible, documented differences. The additional determinism and no-write conditions are specified by C3/C4. The not-in-release list excludes M9/M10/M13 scope (`:268-275`).
- Grounding checked: `SaveGame::from_bytes` accepts version 9701 and parses the listed proven collections (`crates/rt3-kit/src/save.rs:59-95`); company records expose names and founding years only (`crates/rt3-kit/src/companies.rs:17-39`); cargo is loaded from the installation (`crates/engine/src/world.rs:96-127`); track graph, path and schedule construction are declared models (`crates/rt3-kit/src/rail.rs:133-153`, `crates/engine/src/movement.rs:44-123`, `crates/engine/src/schedule.rs:111-140`). The proposal declares station labels/link, consist types, seed, cash and competitor policy, and identifies open date/finance/economy and rail gaps (`docs/milestones.md:229-266`; `docs/evidence/gmc-save-v1.md:147-155`).
- The heading uses the proposed-date convention; no version is assigned, and `BACKLOG.md:55-57` says the scope is awaiting the owner's call. `make fmt` passed. No original save was read or booted; `make evidence-check` was not run.

## Findings

1. **blocking** — `docs/milestones.md:220-228`. C1 promises refusal of a non-9701 save and of a source map that is not a readable version-9701 map (`:220-223`), but its check lists only absent/renamed source maps, a truncated private save, and zero months (`:224-228`). As written, those tests can pass if the CLI accepts either promised bad input. Add synthetic wrong-version and unreadable-map cases and assert the named refusal reasons. Reproduced from the stated claim/check list; tracked in [issue #84](https://github.com/diegoami/rt3engine/issues/84).

— GPT-6 Luna (`opencode-go/gpt-6-luna#high`), reviewer
BLOCK

