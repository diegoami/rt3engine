# Implementation session prompt

Copy the text below into a fresh development session.

---

Implement the native 3D Go West! journey in rt3engine. Work continuously
through the pre-C9 queue in BACKLOG.md, one tested change at a time.
The goal is to play with the mouse using the original game's widgets and
local artwork. The first request for usability feedback belongs at V7.

Read AGENTS.md, CLAUDE.md, PRINCIPLES.md, decisions 0006 and 0007,
docs/milestones.md and docs/artifacts.md first. Check the current branch,
open work and completed tasks. If PR #331 is still open, read its documents
from docs/ui-video-reference without merging it. Start implementation
from main. Leave the documentation PR, milestone branches, PR #322 and
untracked play/ alone. Use the repository process for ordinary implementation
issues, branches, PRs, gates, CI and merge commits. Do not tag or change
release claims. Keep local work and handoffs resumable by task ID.

Read docs/ui/strategy.md and the relevant in-game lesson text. Use
docs/ui/gameplay-guide.md and docs/ui/germantown.md to retrieve the
private illustrated guides. Check industry, freight and finance examples
against the original before proposing mechanics beyond current scope. Study the
actual screenshots for each workflow before changing it, especially
chapters 3–10, 12–21 and 24. Read docs/ui/original-widgets.md,
visual-plan.md, playability-tasks.md and implementation-plan.md.
Use the combined BACKLOG.md order, including P6 before U5. Start with
U1. Prove the three hammer buttons from Game.win, GameWindow.imb, DDS
and RT3.lng against the captured screen. Extend that method to the radar,
clock, file menu, construction panes, route map, lists and train detail.
Keep evidence for each binding and unresolved state. Never invent a
replacement skin or present unsupported operations as functional.

Use read-only local installation assets. No original bytes in Git or
releases. Use authored fixtures in CI. For each task make a visible
assertion fail first, then drive actual rendered controls with no keys,
no title reads and no direct host shortcuts. Check state and frame
independently. Keep shortcuts optional. Verify scale, hover help,
disabled states, accidental clicks and recovery. Preserve replay, saves,
existing golden checks and the purchase/dispatch distinction.

Do not ask me to choose routine details or test intermediate widgets.
Use evidence and reversible defaults. Continue independent work when
blocked. Use offscreen tests or an isolated desktop. Do not take over my
desktop or mouse, launch the original game or run the oracle. If authority,
private inputs or an owner decision genuinely block all remaining work,
state the exact blocker. Never claim a skipped check passed.

At V7 demonstrate the installed build from launch through both stations,
a refused site, Route, save, quit, restart before purchase, resume, train
setup, corrected dispatch, medal, movement, follow and pause. Include
list inspection and mouse-only recovery. Provide the tested revision, a
mouse launch path, private comparison evidence and remaining gaps. Ask
once which operation still feels awkward. Continue P5 without waiting
where authorized. Leave formal C9 and milestone review to me.
