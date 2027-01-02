# Backlog and delivery conventions

**GitHub issues become the live queue as milestones open; GitHub milestones
are scoped releases.** This file maps programs and records working
conventions. [Mission](docs/mission.md) · [Delivery plan](docs/plan.md) ·
[Milestones](docs/milestones.md) · [Decision 0001](docs/decisions/0001-founding-decisions.md).

## Program map

| Product target | Stream (plan) | Milestones |
| --- | --- | --- |
| Original-format compatibility | W1 Formats (`rt3-kit`) | 1–4 |
| Reverse-engineering evidence | W2 RE (Ghidra + Wine oracle) | 1–5, 8, 13 |
| Native simulation and campaigns | W3 Simulation (`engine`) | 5–10 |
| Observer, then playable client (2D, then native 3D) | W4 Surfaces | 7, 9, 10 |
| Persistence and save compatibility | W5 Persistence | 6, 8, 13 |
| MCP agent interface | W6 MCP (`rt3ctl mcp`) | 11–12 |
| Enhanced playing (QoL/analysis) | — | 14+ |
| Authoring tools | W7 | 15+ |

What each original scenario needs, and an order that opens them:
[scenario capability matrix](docs/scenario-capability-matrix.md).

Shared mechanics (economy, track/trains, companies, objectives) are real
dependencies of every later stream; no client, MCP tool or enhancement
compensates for absent engine mechanics.

## Near-term selection

1. Milestone 0 (bootstrap) and milestone 1 (PK4 archives, PR #4, merge
   `ab827b5`) are complete; issues #1/#2 closed by evidence.
2. Milestones 1–3b are landed (PK4, typed data, map prelude + inventory,
   terrain decode/render). **Milestone 4 is released as `v0.5.0`** (issue #42,
   AGREE): original-save structural loading, two independently generated
   control saves, native read-back, source/company/player fields, a
   section/actor differential, and the native Windows companion decision
   (0004). Issues #30 and #43 are closed. Milestone 5 implementation is
   complete through PR #49 (claims C1–C5); the pre-existing fixture-path defect
   #50 is fixed, and the deferred sparse-collection rejection follow-up #54 is
   closed by PR #55. The malformed-prelude detail assertion #56 is closed by
   PR #57, and the v0.6.0 reviewer's non-blocking comparison-coverage finding
   #59 is closed by PR #60. **Milestone 5 is released as `v0.6.0`** (issue
   #51, AGREE by MiniMax-M3): the headless economy kernel over loaded maps.
   **Milestone 6 is released as `v0.7.0`** (issue #70, AGREE round 2 by
   MiniMax-M3): the declared track graph (PR #65), consist movement (PR #66),
   stations/consists/schedules (PR #67), headless orders with an order log and
   checkpoints (PR #68), and the scripted company cash flow with the
   competitor v0 (PR #69). The round-1 C5 wording was corrected as a
   claim-was-wrong correction at `f7cc1ed`; the simulation results are
   unchanged. **Milestone 7 is released as `v0.8.0`** (issue #75, AGREE round 2
   by MiniMax-M3): the live session and loopback browser observer (PR #74,
   claims C1–C4), with the owner's 720-tick browser acceptance recorded in
   `docs/evidence/observer-v1.md`. The round-1 findings #76–#79 are closed;
   the non-blocking month-boundary assertion found in round 2 is fixed (PR #81,
   issue #80), and the M6 reviewer's documentation notes are fixed (PR #82,
   issue #73). **Milestone 8 is released as `v0.9.0`** (issue #87, AGREE round 1
   by MiniMax-M3): `rt3ctl sim boot` continues a bounded original save from its
   own terrain, city/building counts, track graph and station records, and
   reports its capability gaps (PR #85, claims C1–C4). The implementation
   finding #86 is closed; the three non-blocking milestone findings — #88 (gap
   list unpinned), #89 (plan control-save coverage) and #90 (plan refusal
   list) — are tracked for one post-tag change. The rail field decode remains
   open in [#62](https://github.com/diegoami/rt3engine/issues/62).
   **Milestone 9 is released as `v0.10.0`** (review PR #249, AGREE round 3
   by Kimi K3.1 Pro). It includes the native 2D client, interactive track
   laying and dispatch, and session save and resume. Building heading
   corroboration remains deferred in #135. Host follow-ups #250 and #255
   are closed (pull requests #265 and #266). **Milestone 10 is opened by
   owner direction (2026-12-16, decision
   [0007](docs/decisions/0007-m10-native-3d-first.md)): native 3D play and
   one shipped scenario, *Go West!*; its claims are in
   [`docs/milestones.md`](docs/milestones.md), and the campaign breadth it
   moved out is milestone 10b.**
   **Milestone 10 is released as `v0.11.0`** (review PR #322, AGREE round 4
   by OpenAI Codex, GPT-6). Findings #418 and #422 are fixed on `main`
   after the tag. The native Windows run remains open in #349.
3. The prior-art survey [#3](https://github.com/diegoami/rt3engine/issues/3) is
   closed by the 2026-11-25 web/forum survey recorded in
   [`docs/prior-art.md`](docs/prior-art.md); new candidates are added there as
   they are found. Issue #8 remains the open map reverse-engineering umbrella;
   the tagged marker stream between the city collection and `0x520b` is scoped
   as [#58](https://github.com/diegoami/rt3engine/issues/58).

## Native 3D play backlog (2026-12-22)

**[Illustrated gameplay guide](docs/ui/gameplay-guide.md)** · [Widget tasks](docs/ui/original-widgets.md)

W4 · Go West! · [Visual plan and acceptance](docs/ui/visual-plan.md) ·
[Interaction tasks](docs/ui/playability-tasks.md) ·
[Implementation session prompt](docs/ui/development-session.md)

This is the proposed execution order across both plans. Use one ordinary
PR per ID. The issues were filed on 2026-12-22 and carry each task's state; what landed is
recorded in [ui-widget-art-v1.md](docs/evidence/ui-widget-art-v1.md) and
[ui-lower-strip-v1.md](docs/evidence/ui-lower-strip-v1.md). C9 (#286) is an
automated proof by the owner's decision of 2026-12-23. This queue changes no release claim or review candidate.

| Order | Task | Player-visible result |
| --- | --- | --- |
| 1 | [U1](https://github.com/diegoami/rt3engine/issues/332) Bind original control art and hover help | Verify the three hammer buttons against the game |
| 2 | [V2](https://github.com/diegoami/rt3engine/issues/333) Build the map controls and activity pane | A persistent radar, tool strip, status and contextual help |
| 3 | [U2](https://github.com/diegoami/rt3engine/issues/334) Operate the clock and file menu from the lower strip | Pause, save, reopen and quit without keys |
| 4 | [V1](https://github.com/diegoami/rt3engine/issues/335) Establish the playable 3D view | Boston, its shoreline and an unobstructed building site at launch |
| 5 | [V3](https://github.com/diegoami/rt3engine/issues/336) Give the player mouse camera controls | Orbit, tilt, zoom and recover the selected town |
| 6 | [P1](https://github.com/diegoami/rt3engine/issues/337) Launch and resume Go West! with the mouse | Return to a saved railway after quitting |
| 7 | [U3](https://github.com/diegoami/rt3engine/issues/338) Operate station and track tools in their original panes | Rotate, lay, cancel and undo by mouse |
| 8 | [P2](https://github.com/diegoami/rt3engine/issues/339) Guide construction from town to route | Know which town still needs service and when to lay rail |
| 9 | [V4](https://github.com/diegoami/rt3engine/issues/340) Make towns and stations recognizable | Distinct settlements, station models and coverage |
| 10 | [V5](https://github.com/diegoami/rt3engine/issues/341) Draw readable railway track | Trace the connection and see where a draft would join |
| 11 | [P3](https://github.com/diegoami/rt3engine/issues/342) Explain refusals at the pointer | Repair a bad placement without leaving the tool |
| 12 | [U4](https://github.com/diegoami/rt3engine/issues/343) Choose stops on the original train route map | Add numbered stops on the route map |
| 13 | [P4](https://github.com/diegoami/rt3engine/issues/344) Keep the dispatched route visible | Distinguish the active service from an empty draft |
| 14 | [P6](https://github.com/diegoami/rt3engine/issues/345) Inspect built stations | Focus either site without opening a draft |
| 15 | [V6](https://github.com/diegoami/rt3engine/issues/346) Follow a moving train | Find the consist and follow it between stops |
| 16 | [U5](https://github.com/diegoami/rt3engine/issues/347) Inspect stations and trains from the original lists | Reach a service from a list and return |
| 17 | [V7](https://github.com/diegoami/rt3engine/issues/348) Demonstrate the first playable build | Show a tested, restartable journey for optional owner feedback |
| 18 | [P5](https://github.com/diegoami/rt3engine/issues/349) Rehearse the interrupted journey | Prepare full Windows evidence for C9 after addressing findings |

After C9, take P7 drag extension and E8 cargo
evidence from the interaction tasks. Schedule the following visual work
under separate scope after M10, independently of the cargo investigation.

| Order | Task | Player-visible result |
| --- | --- | --- |
| 19 | V8 Texture the landscape and add vegetation | Legible ground cover, riverbanks and woods |
| 20 | V9 Add an optional perspective camera | A closer view along the line with correct picking |
| 21 | V10 Animate the train and its surroundings | Motion cues tied to simulation time |

## Milestone 10b, proposed steps in progress (2026-12-23)

**Milestone 10 no longer waits for the owner's play**: by the owner's decision of 2026-12-23
C9 is an [automated proof](docs/evidence/m10-play-acceptance.md#automated-proof-2026-12-23).
Its milestone review ended in AGREE and it is released as `v0.11.0`. The steps below were
taken by owner direction of 2026-12-23, to continue toward the milestones. The owner
opened 10b on 2026-12-30: its claims are in [docs/milestones.md](docs/milestones.md), and it is released as
`v0.12.0` (review PR #756, AGREE round 3 by MiniMax-M4). The table is of 2026-12-23 and shows the way there, not the state now. *Go
West!* has the bridges and, by the owner's decision of 2026-12-23 (#388), its own rule for
the medals; it has none of the others. The steps are those of the
[capability matrix](docs/scenario-capability-matrix.md).

| Step | Done | Left |
| --- | --- | --- |
| 10b-1 rules, connections, variables | medals judged by the maps' own events, every version-9701 map starts (#372, #374); news shown, choices asked and answered, and effects applied where the engine has what they change (#397) | effects on what is not built yet ([list](docs/evidence/scenario-effects-v1.md#not-applied-and-why)) |
| 10b-2 company accounts | book value, revenue and profit (#375); yearly lines and bonds ([money-and-shares-v1.md](docs/evidence/money-and-shares-v1.md), #403); fuel and upkeep by age (#413) | nothing known |
| 10b-3 freight and loads | the map's freight (#379), cargo on trains (#381), several trains (#383), passengers, mail and troops with a train's choice of cargo (#399); average speed (#411); pull by locomotive, slopes, bends, water, breakdowns and the time at stations ([train-movement-v1.md](docs/evidence/train-movement-v1.md), #413) | hotels and post offices; building double track, service towers and sheds, whose work every station does (declared); dining cars and cabooses; weather |
| 10b-4 territories | rights to build and run, loads by territory (#385); miles of track, pieces by territory, territories joined (#411) | other companies' rights |
| 10b-5 industry | bought, built and sold, its profit paid, counted and judged ([industry-ownership-v1.md](docs/evidence/industry-ownership-v1.md), #393) | upgrades for money; hotels and post offices; towns that grow and shrink; *War Effort*'s own mode, below |
| 10b-6 personal money and shares | bonds, shares, dividends, overhead and the player's own money, in the window and judged ([money-and-shares-v1.md](docs/evidence/money-and-shares-v1.md), #403); shares of every company, and the end of the player's own bad company ([mergers-v1.md](docs/evidence/mergers-v1.md), #433) | short selling; a vote that makes the player chairman of another company, resigning, and a second company for a player who lost theirs |
| 10b-7 rivals | the railway a map has for its player is taken over; other companies' are drawn and in the way ([standing-railways-v1.md](docs/evidence/standing-railways-v1.md), #420); those companies run their trains, have books, are listed and end ([rivals-v1.md](docs/evidence/rivals-v1.md), #429); chairmen found companies and all of them lay lines, and the medals that compare everybody are judged ([rivals-building-v1.md](docs/evidence/rivals-building-v1.md), #431); the player's company buys others by a vote of their shareholders, and what is left of one that ended, and the gold of *Britain* and *Germantown* is won ([mergers-v1.md](docs/evidence/mergers-v1.md), #433) | a second track and industry of rivals; a choice of company (*State of Germany*); *Southern Pacific*, which can be judged and which no play has won |
| beside the steps | bridges over water (#377); the original's price of track and the locomotives of the date, by the owner's decision of 2026-12-23 ([record](docs/evidence/locomotives-on-sale-v1.md), #394); a scripted player plays every offered scenario to its end ([what it reached](docs/evidence/scenario-plays-v1.md), #387); track and stations are taken down, those a map starts with too ([taking-down-v1.md](docs/evidence/taking-down-v1.md), #425); double track, stone and steel bridges, tunnels and overpasses are built, and a map's limit to track holds ([building-structures-v1.md](docs/evidence/building-structures-v1.md), #427) | building electric track, which stands where a map has it (#420), and bridges over dry valleys |

***War Effort* is another kind of game** (found with #393): the map forbids building stations,
track, trains and industry and turns money off. Its own railway stands and is taken over (#420), and each
building gives a fixed number of loads once. To play it as it is meant takes those loads, and trains that take what a stop asks for whatever it
is worth. Until then the launcher does not offer it. See [scenario-plays-v1.md](docs/evidence/scenario-plays-v1.md#with-industry-393).

## Story contract

Before implementation work starts, a story names:

- Its milestone and the user/engineer route it serves.
- The admitted fixture (which real installation data it exercises) and the
  provenance of every format claim (Ghidra finding, oracle session, manual
  cross-check).
- Engine/API dependencies and what it deliberately excludes.
- Invalid/unsupported/missing-input behavior.
- Reproducibility effects (checkpoints, replay, evidence artifacts) and the
  acceptance check that closes it.
- Which claim level it establishes: parse, load, simulate, observe, human
  play, export, MCP tooling or fidelity.

A parse is not a simulation; a checkpoint is not an original `.sav` export;
a deterministic run is not a fidelity claim.

## Conventions

- Labels: `p0` urgent, `p1` next-candidate, `p2` later; `re` for
  reverse-engineering findings; `qol` for enhancement packages.
- Ordinary changes merge on their done-when lines, gates and CI, with no
  per-change review (decision 0006); at a milestone the implementer opens
  the milestone review pull request and the owner starts the reviewer. Tags
  and human-acceptance gates stay with the owner.
- No calendar estimates; versions attach when scope freezes.
