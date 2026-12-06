# Decision 0006 — review at milestones only

Date: 2026-12-06. Owner: diegoami. Status: decided.

The owner instructed the implementer in conversation, while moving the
project to cloud sessions: "no automatic review. You merge to main until you
reach a milestone, and then you create a pr to review what has been done
from the last milestone. Most of my other projects work this way." The
owner left the choice of model project to the implementer, which took
**goal2** (its working rule 4 and `docs/milestone-review.md`; onenil and
totengine follow it too).

## The rule

1. **No per-change review.** A change is still a branch and a pull request
   with its issue's done-when lines. The implementer merges it with a merge
   commit (`gh pr merge <n> --merge --match-head-commit <full sha>`) once the
   done-when lines are met, the gates table passes locally, and CI is green.
   No session starts a reviewer for an ordinary change, and no
   `reviews/<n>-…-impl-NN.md` record is written for it. The owner may still
   ask for a review of one change; the implementer then writes the prompt
   and the owner runs it.
2. **One review per milestone.** A milestone is unchanged from
   `PRINCIPLES.md` (*Milestones*): an annotated tag `vX.Y.Z` on `main`,
   claims fixed in `docs/milestones.md` before the work, and a verdict on
   every claim. When the milestone's work has landed, the implementer
   opens a **milestone review pull request** showing everything since the
   last milestone:
   - base branch `milestone/<tag>-base`, created at the previous tag (or at
     the first commit after the previous milestone's tag);
   - head branch `milestone/<tag>`, created at the candidate commit on
     `main`;
   - its body holds what `PRINCIPLES.md` asks of the milestone issue (the
     candidate's full SHA, the previous tag, the plan and the commit that
     fixed the claims, the pull requests merged since, the gate results on
     the candidate), followed by the review prompt
     (`reviews/milestone-prompt.md`, filled in, with the pull request's URL
     where the template says the issue's).

   The pull request is a review surface only. It is **never merged**; it is
   closed when the tag is created, and its two branches are then deleted.
3. **The owner starts the milestone reviewer.** No session launches it; the
   implementer gives the prompt and stops, as in goal2. The owner picks the
   tool and the model. A model family other than the implementers' is
   recommended, as `PRINCIPLES.md` asks; the owner may decide otherwise
   and record it on the pull request. The reviewer posts its verdict and one issue per
   reproduced finding; on `BLOCK` the findings are fixed in ordinary pull
   requests (merged as rule 1), the head branch moves to the new candidate,
   and the owner runs the review again. Tagging, the verdict's copy into
   `reviews/` and its completion note follow `PRINCIPLES.md`.
4. **The continuous loop stays** (decision 0003): after each merge the
   implementer continues to the next task, and stops at a milestone, an
   owner decision, a human-acceptance gate, or anything blocked.

## What it replaces

- The per-change review in `CLAUDE.md` (*The process*) and `AGENTS.md`
  (*The two stages*, *BLOCK*): rounds, the round-3 escalation and per-change
  review records. Records already in `reviews/` stay as history.
- Decision 0002's merge-on-AGREE and decision 0003's point 2 ("every
  non-trivial change still gets its required independent review"): the
  implementer merges on green gates and CI instead.
- `PRINCIPLES.md` is the harness's shared file and is not edited here; where
  it requires a per-change review or a milestone issue, this decision
  overrides it for this project. The bootstrap rule that a harness change
  takes its own review is waived by this decision, on the owner's
  instruction.

## Why

The owner's other projects work this way. Per-change review rounds took up
most of the elapsed time of recent changes (PR 187: five rounds; PR 190:
four, rounding edge cases each time). A milestone review of the integrated
work catches cross-change defects that per-change reviews do not, and the
owner keeps the choice of reviewer.

PR 190, open when this was decided, was the last change under the old
process: its round 4 findings were fixed and it merged without a fifth round,
on the owner's decision recorded on it.
