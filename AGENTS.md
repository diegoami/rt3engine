> Guidance for OpenCode. Claude Code uses [`CLAUDE.md`](CLAUDE.md); the shared
> principles and the verdict protocol are in [`PRINCIPLES.md`](PRINCIPLES.md).
> **Read it before implementing.**

**Codex** reads this file too. It works by the same process and rules: the project
slot and the gates table in [`CLAUDE.md`](CLAUDE.md), and
[`PRINCIPLES.md`](PRINCIPLES.md). The model named below is OpenCode's. The owner
wants it to **work without being watched**:

- **Your work is [`docs/goal-playing.md`](docs/goal-playing.md)** (the owner, 2026-12-28): the bot's trials and the test of
  our claims in the original and in OpenRT3_Lab, by a lead and three sub-sessions. It says what is yours, in what order,
  and what to do when something is in the way. What each earlier session left: [`docs/handover/`](docs/handover/README.md).
- The engine's rules, the window, graphics and sound are not in it: file an issue there and go on.
- The earlier queue, [`docs/codex-goal.md`](docs/codex-goal.md), is closed. Take nothing from it.
- Do not end a turn to report progress, to ask whether to go on, or to offer choices.

# The OpenCode mode

This file adds the OpenCode-specific process and nothing else.

## Review at milestones only

[Decision 0006](docs/decisions/0006-milestone-only-review.md) (owner,
2026-12-06), as in goal2, applies in this mode too.

| role | who |
|---|---|
| implementer | `zai-coding-plan/glm-5.3` |
| reviewer of each change | none |
| reviewer of releases | started by the owner, on a model of their choice |

- The implementer writes the code and the tests on a branch, opens a pull
  request that closes its issue, and merges it with a merge commit once the
  done-when lines, the gates and CI pass. There is no design stage and no
  per-change review: no subagent reviewer is invoked for an ordinary
  change.
- At a milestone the implementer opens the milestone review pull request
  with the filled-in prompt (`reviews/milestone-prompt.md`) and stops. The
  owner starts the reviewer. Verdicts, fixes and the tag follow
  `PRINCIPLES.md` (*Milestones*) as decision 0006 adapts it.
- The owner may ask for a review of a single change. The implementer then
  writes the prompt and the owner runs it.

## Mode-specific pointers

- **Records and signature** (milestone verdicts):
  [`reviews/README.md`](reviews/README.md).
- **Project rules and the gates table:** the project slot in `CLAUDE.md`.
- **The original's interface** (what the native UI resembles):
  [`docs/ui/README.md`](docs/ui/README.md) and
  [`docs/evidence/original-ui-reference.md`](docs/evidence/original-ui-reference.md),
  as the project slot describes.
- **Cloud sessions:** run `bash tools/cloud-setup.sh` (or `profiles`, `all`,
  etc.) first, as `CLAUDE.md` says (*In a cloud session*); the private files
  come from Drive (`docs/artifacts.md`) and the current handover is
  [`docs/cloud-continuation.md`](docs/cloud-continuation.md).
- **Milestones:** `PRINCIPLES.md` (*Milestones*), with decision 0006.

## Posting

Posting and the pull-request mechanics follow the protocol in
`PRINCIPLES.md` (*Posting*, *Pull requests*).
