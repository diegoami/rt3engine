# Go West! issue drafts

2026-12-22 · [Plan and action counts](implementation-plan.md#playability-after-the-first-six-tasks) · [Recording keys](../evidence/original-ui-reference.md#coverage)

Use each numbered heading as the title and its text as the body. These are proposals. File separately if selected.

## Before the owner's hands-on session (C9)

### P1 Launch and resume Go West! with the mouse

Give the Windows launch icon a New Go West! action and a Continue action identifying the saved scenario and date. Captures 54–58 in docs/evidence/original-ui-reference.md show a discoverable return. docs/evidence/ui-session-v1.md covers only an already opened pair.

Use existing session initialization, checkpoint, log and locks. Keep explicit command-line launches working. Exclude general save browsing and original save export.

- [ ] Start paused in 3D from a configured installation. Keep a previous pair safe from accidental replacement.
- [ ] Save after Route, close, launch again and Continue. Show both stations, the route, date and pending objective. A locked or invalid pair explains the failure and stays untouched.
- [ ] First run a Windows launch test against the current icon or executable without pair arguments. Require visible New and Continue targets and observe their absence. Then drive both paths by mouse and compare the resumed digest and three orders with the saved pair, including a locked negative case.

### P2 Guide construction from town to route

Keep a short next action beside the objective after Start. Distinguish camera focus, station coverage and rail connection. Compare Go West 1 at 01:50–01:54 and 05:09 with docs/evidence/ui-briefing-v1.md and docs/ui/captures/ui-01-opening.png.

Derive progress from committed stations, served towns and the existing objective route action. Preserve manual building. Exclude original financing, station prices and automatic placement.

- [ ] At 800 × 600 both objective names remain legible without overlapping each other. Each takes one click to focus. Explain the existing company and lead to Station, the unserved town, Track → Route and finally Train.
- [ ] Moving away, inspecting another town or resuming restores the correct hint. A refused placement never completes a step. Keep Station selected across the two placements.
- [ ] First drive Start, Station, Boston and a valid site through window polling and require a persistent Boston served mark after moving away. Observe the missing mark. Repeat with Buffalo, Route and restart. Check label bounds, rendered progress and exactly three orders.

### P3 Explain refusals at the pointer

Show a short reason and remedy near a bad station or track candidate. Go West 1 at 04:09–04:13 pairs this with a longer help strip. Compare docs/evidence/ui-tools-v1.md and docs/ui/captures/ui-04-station-refusal.png.

Reuse the session's site pick, snap, grade and refusal results. Keep the existing panel. Exclude new placement rules and estimated costs.

- [ ] Keep the candidate visible. Fit the explanation inside the viewport at the edges, distinguish refusal without colour and clear stale advice on valid ground or tool change.
- [ ] First hover over water through the Station button and assert readable dry-ground advice beside the pick in the rendered frame. Confirm the current panel-only version fails. Repeat for a refused Track draft and then a valid join.
- [ ] Verify refusal and cancellation leave digest and log unchanged. A corrected site builds exactly the previewed footprint once without reselecting Station.

### P4 Keep the dispatched route visible

Separate the active service from the editable draft. Go West 1 at 06:10–06:17 and 07:04–07:06 shows why the purchase boundary matters. Compare docs/evidence/ui-train-v1.md and docs/ui/captures/ui-06-medal.png.

Use the existing Buy and Dispatch orders, readiness check, player route, roster and Focus Train. Exclude a combined transaction, cargo editing and additional train simulation.

- [ ] Explain before Buy that purchase persists. After a one-stop refusal show ownership, the missing step and the editable stop. Complete Train → Buy → two stops → Dispatch in five activations on the clean path.
- [ ] Show the active ordered pair and current or next stop without Pick, including after Continue and reload. Label a new draft separately. Focus in one click and keep the train visible clear of panels.
- [ ] First drive the visible purchase and dispatch controls and require both active station names in the rendered train panel. Observe the empty draft instead. Exercise refusal, correction, focus, movement, pause and reload. Check one purchase and one successful dispatch, with no writes from inspection.

### P5 Rehearse the interrupted journey

Extend the Windows proof in docs/evidence/ui-play-proof-v1.md after P1–P4. Follow docs/milestones.md C9, captures 54–58 and the retained paused detail in Go West 13 at 64:00.

The Windows script and the runs on Linux and under Wine are in [ui-rehearsal-v1.md](../evidence/ui-rehearsal-v1.md). The Windows runs are still to do.

Use the existing 3D window loop, clock, pair and scenario outcome. Keep the prior automated journey. Exclude changes to medal timing and any automated acceptance verdict.

- [x] First require the smoke record to show a process restart with three orders and pending outcome before purchase. Verify the old post-medal restart fails that assertion.
- [ ] On an authorized Windows desktop run the visible mouse path from the launch icon at 800 × 600 and a larger scaled size. Read rendered labels and map changes independently of the title. Record actions and retries, refused site, restart, corrected draft, five orders and medal. Compare the saved and resumed digests at the interruption.
- [ ] Continue, focus, run, observe movement and a stop update, pause and repeat save/quit/resume. Compare active route, tick and result. Keep installation frames private and publish only derived results. Leave C9 open for the owner's session.

### P6 Inspect built stations

Offer a station list with direct focus and persistent coverage in Select. Go West 1 at 01:54 and 05:13 shows station inspection. Compare UI-04 in docs/ui/README.md.

Use stored station sites, headings, served towns and camera focus. Exclude freight counts, revenue and simulated industry effects.

- [ ] From Select, choose Boston or Buffalo in one activation. Centre the built site, show its footprint and served towns and return to the list without entering construction.
- [ ] First click Select after building both sites and require two visible station targets. Confirm they are absent. Drive each after reload, compare the rendered marker with the saved site and verify unchanged paused tick, digest and orders.

## After C9

### P7 Extend track in one drag

Offer a short drag from a marked end to free ground. Go West 1 at 04:10–04:13 suggests continuous extension. Release to commit is a proposed native convention. Compare docs/evidence/ui-tools-v1.md and the gesture rules in docs/evidence/ui-layout-v1.md.

Reuse the current draft validation, snap, Commit and Undo. Reserve dragging from a marked end for extension only when no draft is open. Keep ordinary ground drags for panning, including during point editing. Retain Route. Exclude new curves, grading mechanics and pricing.

Done for #353, with curves after all, at the owner's request to return to track laying: [ui-track-drag-v1.md](../evidence/ui-track-drag-v1.md). Branches followed in #360: [track-branches-v1.md](../evidence/track-branches-v1.md).

- [x] In Track with no open draft, drag from a valid end, preview the destination and grade and release to commit one accepted segment. Undo restores the prior geometry.
- [x] First drive that gesture through the visible tool and require one new order matching the preview. Verify the old input path fails. Test short clicks, invalid terrain and release over controls. A canceled gesture neither buys track nor activates the crossed control.

### E8 Establish evidence for per-stop cargo rules

Prepare an engine scope decision. Go West 1 at 28:00–28:05 shows a route-wide edit. docs/evidence/ui-train-v1.md documents a fixed offered consist. Matching icons alone cannot establish what loads at departure.

- [ ] In an authorized evidence session compare otherwise identical two-stop routes with apply-all off and on. Record visible policy, actual loaded cars and departure at each stop, then reopen. Identify the schedule and replay fields needed and any observations still missing.
- [ ] First challenge the proposed comparison with the same visible-control run on both sides. Require it to flag the missing policy contrast. Then check that only the intended policy differs before comparing outcomes. Record an inconclusive result if loading cannot be isolated.
- [ ] Deliver a derived evidence record and request an owner decision on engine scope, persistence and deterministic replay. Leave the native window unchanged. Exclude cargo controls and implementation until that decision and separate engine work.
