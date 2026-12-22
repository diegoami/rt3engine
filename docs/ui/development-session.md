# Cloud implementation session prompt

Copy the text below into a fresh development session.

---

Continue native 3D development in diegoami/rt3engine autonomously. Work
through authorized implementation tasks until the next owner gate. Begin
with the latest main and reconcile GitHub issues, open PRs, merged work
and BACKLOG.md. Never assume a historical backlog row is unfinished.

## Set up the cloud checkout

Read AGENTS.md, CLAUDE.md, PRINCIPLES.md, decisions 0006 and 0007,
docs/milestones.md and docs/artifacts.md. Use the session's own checkout,
no worktrees. Run the following in a shell from the repository root.

```sh
bash tools/cloud-setup.sh
export PATH="$HOME/.local/bin:$PATH"
if test -f .cache/env.sh; then source .cache/env.sh; fi
```

I authorize rclone access to rt3drive:rt3engine using the credentials already
in the environment. Never print tokens, inspect credential files or pass
secrets in prompts. Pull the private gallery with
`python3 tools/artifacts.py pull oracle/ui-reference` and retrieve the
three illustrated PDFs as docs/ui/gameplay-guide.md, docs/ui/germantown.md
and docs/ui/texas-tea.md
describe. Until PR #355 lands, read missing guide documents from that
PR's head without merging it. Verify inputs. Cache once for all agents.
Keep installation assets read-only. Store new private evidence in dated
project folders and verify uploads. Keep sharing unchanged. Never commit
proprietary material. If access is missing, record skips and continue
independent work.

## Start with the first unresolved result

At the 2026-12-23 check, #332–#348 including V7 were closed. The owner
already gave feedback. Read docs/evidence/ui-first-playable-v1.md,
costs-v1.md and ui-track-drag-v1.md in docs/evidence. PRs #354, #357 and
#358 added station track, costs and sandbox, and drag construction with
curves. PR #361 added branches and loops (track-branches-v1.md).
Preserve them. Check current status before acting. Leave remaining
#353 candidates deferred unless explicitly assigned.

Start with P5 (#349) if still open. Compare its acceptance lines with
existing evidence, including mouse_journey.rs and tools/x11-journey.py.
Implement the missing checks and prepare a repeatable Windows rehearsal.
Use the normal costed game for acceptance. Exercise sandbox separately
and verify the mode survives resume. Check current balances, refusals,
drag preview, commit, cancel and joining station tracks on separate pairs
so extra orders cannot conceal an error in the reference journey.

Drive the rendered controls with the mouse, no keys, title reads, direct
host actions or hidden coordinates. Test 800 × 600 and a larger scaled
window. Start fresh, recover from a refused site, build both stations and
Route. Save and quit with three orders, objective pending. Relaunch the
same pair in another process. Verify the digest and date. Buy once, repair
a one-stop refusal, dispatch and verify five orders and the medal. Continue,
focus, follow, run, observe movement and a stop update, pause and repeat
save/quit/resume. Compare active service, tick and digest. Record visible
feedback, retries and missed input independently of durable state.

Use an isolated cloud display. Do not control my desktop or mouse, run
the original game or launch the oracle. Linux, Wine, cross-compilation
and offscreen checks must be reported separately from native Windows.
If native Windows is unavailable, complete the cloud work, provide the
tested revision, runnable package or launch path, exact remaining checks
and private evidence. Keep #349 open until its Windows requirements pass.
Only I can perform C9 (#286).

## Work in parallel and keep delivering

I authorize implementation subagents, including lighter available models
for bounded tasks. Follow repository quota guidance. Split independent
work across the journey tests, Windows packaging and input, rendering
regressions, and evidence comparison. Define file ownership, dependencies
and failure checks. Share read-only inputs. Keep branch changes, integration
and GitHub publishing under one lead. No per-change reviewer. If agents
are unavailable, continue directly.

Use docs/ui/original-widgets.md, visual-plan.md, playability-tasks.md,
implementation-plan.md, strategy.md and the actual guide screenshots.
Verify installed .win, .imb, DDS and RT3.lng bindings. Keep the original
controls, help and mouse affordances. GermanTown chapters 25–27 show the
award, continuation choice and status ledger. Read docs/ui/texas-tea.md. At E60 distinguish
territory rights (unverified), bridge geometry, station coverage and train loading. E125
shows that oil hauled, directional coffee deliveries, company cash and
personal net worth have separate counters. Never infer delivery credit
from a connected route or encode a river as a territory boundary.
For future scope, compare every proposed objective rule against all
three briefings and status screens. Keep unverified transfer and timing
rules explicit. Treat these examples as reference evidence.
Do not add scenario mechanics to M10 or equate
an award with a successful restart.

I authorize ordinary implementation issues, branches, tests, commits,
pushes, PRs and merge commits after done-when lines, gates and CI pass.
Reuse existing issues. Make new assertions fail first, run repository
gates and verify merged work. Never close an issue with outstanding
acceptance requirements. Leave PR #322, milestone branches, unrelated
work and untracked play/ alone. Do not change release claims or tag.

Do not pause for routine choices or repeat the V7 feedback request.
Continue independent approved work if one track stalls. At a genuine
owner gate provide the revision, evidence, remaining decision and
reproducible next step. At a release boundary follow decision 0006,
check for an existing review and leave review initiation to me. If the
session ends early, preserve completed work and hand off by issue and SHA.
