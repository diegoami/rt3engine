- **Revision:** `a207f8dda3cc3344ffe4b302029e75c06e1f91e5`
- **Files checked:** `gh pr view 83 --json headRefOid,files` and `git diff --name-only 29228c2f04bfd0d68fb1395ef9890439e2dd8448..HEAD`; exactly `BACKLOG.md` and `docs/milestones.md`.
- **Reviewer:** GPT-6 Luna
- **Model:** `opencode-go/gpt-6-luna#high`
- **Mode:** OpenCode change review of a milestone scope proposal; project slot `design: none`.

## Verification

- Target proof passed: the worktree HEAD equals the named revision, the PR head matches, and its two files equal the diff from the stated base.
- The only change since round 1 is the C1 check-list hunk in `docs/milestones.md`; `BACKLOG.md` and the rest of the proposal are unchanged. The ladder/gate, scope exclusions, no-version convention, and owner-call note remain as previously reviewed. The new text names a non-9701 container and a present but unreadable version-9701 source-map file, addressing the cases raised in issue #84, but does not unambiguously isolate them from the existing missing/renamed-source-map case.
- The surrounding grounding remains unchanged: `SaveGame::from_bytes` checks the container version before reading `source_map` (`crates/rt3-kit/src/save.rs:61-65`); the proposal continues to declare the engine-only state and identify the open date, finance, economy, and rail gaps (`docs/milestones.md:231-277`). No code or original save was run or read.

## Findings

1. **blocking** — `docs/milestones.md:225-230`. The check now says “synthetic saves whose source map is absent or renamed and whose container version is not 9701.” Grammatically, this couples the missing/renamed-map and wrong-version conditions. A CLI can refuse that input at the version check without demonstrating that a valid version-9701 save with a missing source map is refused; the separate present-but-unreadable-map case does not cover a missing map. Since `save.rs:61-65` checks version before source-map parsing, this ambiguity matters. Separate the cases (a valid-version save with a missing map; a wrong-version save with a valid map; and a present unreadable map) and assert each named reason. I cannot confirm issue #84's checkability finding fully fixed as written.

— GPT-6 Luna (`opencode-go/gpt-6-luna#high`), reviewer
BLOCK

