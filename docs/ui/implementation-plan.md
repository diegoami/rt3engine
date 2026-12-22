# Native play interface implementation plan

The first delivery is a complete, discoverable native *Go West!* journey. A player can start paused, identify Boston and Buffalo, build a working railway, configure and run a train, understand the outcome, and reopen the same game. The work starts from [the screen catalog](README.md) and [original-game observations](../evidence/original-ui-reference.md). It is proposed work under [#306](https://github.com/diegoami/rt3engine/issues/306).

## The gaps that matter first

The engine can already complete the scenario, and the 3D window can display towns, track, stations and trains. The automated test drives the host with known town coordinates and advances through tool actions the test already understands. It proves placement, dispatch and persistence. A player still has to discover the function keys, infer the current state from the window title, and remember the station and train commands. A visible interface needs to make that same path legible.

The original play surfaced three places where the native sequence differs. Original *Go West!* starts by forming a company, lays track before a station is placed beside it, and drafts a locomotive's stops before buying it. The native milestone starts with a company, supports station-first construction and a route shortcut, and commits purchase and dispatch as separate orders. Use the existing actions for this delivery and make their sequence clear. Any change to company formation, track-first placement, transaction rules, or the medal trigger needs its own behavior evidence and scope decision. [Milestone 10 claims](../milestones.md)

## Proposed implementation order

| Task | Deliverable and current seam | Done when |
| --- | --- | --- |
| 1. Window layout and input | Add a stable layout in `rt3play` with visible tool selection, date, run/pause, objective, view mode, and a message area. Reuse the `SessionHost` and live clock. Use the same layout for drawing and hit-testing. | From a fresh 800 × 600 window the player can pause/run, choose a tool, and switch 2D/3D by clicking visible controls. Window controls consume their own clicks and scrolls, including when a world gesture crosses into them. Existing shortcuts reach the same actions. Verify the input and layout on Windows at the baseline size and at a larger window and display scale. |
| 2. Briefing and map navigation | Add a short scenario briefing and a navigable overview with the current camera footprint. Let users focus either objective town from the overview or objective panel. Keep using the town positions and view state already in the session host. | Starting from the paused opening, visible controls locate Boston and Buffalo without coordinates or a separate map. Switching projection or inspecting the objective does not change the simulation tick, order log, or selected place. |
| 3. Track and station workflows | Put Track and Station options in the activity panel. Preview station footprint, heading and served towns from the placement rules. Show track join points, grades, manual commit/undo and the existing objective-route action. Show the refusal and the next possible action. | Clicks through the normal UI place two stations that serve different objective towns and lay a route. A refused or canceled placement leaves the log and digest unchanged. Show any cost only when the engine actually computes it. Verify the same picked site is used for preview and commit. |
| 4. Train setup and inspection | Add a visible train setup panel showing the supported locomotive and consist, a route map or station chooser, ordered stops, readiness and what was committed. Reuse the current purchase, stop and dispatch actions. Provide a roster row that focuses the train and shows its current or next stop. | Select Boston and Buffalo by visible controls, cancel a local draft without writes, refuse a missing or disconnected stop with a reason, and dispatch the supported train. If purchase succeeds and dispatch is refused, the purchased train and editable draft are still clear. The title alone is unnecessary for following the train or reading the outcome. |
| 5. Save, reopen and outcome | Add visible file and continuation affordances around the existing checkpoint/log pair and its locks. Explain where the session is kept, show save success or failure, and present medal or loss in the game view. | Save progress and reopen the same pair from a discoverable entry point. The saved date, railway, train and outcome return. An invalid or locked pair is reported clearly, and a failed save is not presented as success. |
| 6. Windows playability proof | Extend the existing Go West! host test and add a native-window smoke path driven by visible UI controls. Retain the current headless and 3D tests. Capture corresponding original and native states using the IDs in the catalog. | A test drives the actual visible controls through a fresh start, rail construction, train dispatch, gold, save, close and reopen. Check both rendered feedback and durable order/digest changes. Capture opening, construction preview/refusal, route setup, medal and reload at the baseline window size. The evidence is ready for the owner to assess when they choose to revisit C9. |

Task 1 supplies the UI layout and input contract. Tasks 2, 3 and 5 can proceed once that contract is in place. Task 4 uses the connected network from task 3 for the full playthrough. Build the smoke path incrementally with each delivery and use task 6 to join them. Aim for one pull request per independently testable workflow. Keep the issue checklist in #306 as the implementation queue when the tasks are filed.

## How to show progress

For each UI state, record the equivalent original capture, a current native frame, the fixture and executable revision, and the expected input, visible feedback, and state change. Use a fresh Go West! pair for the end-to-end route and an authored fixture for fast visual and input tests in CI. Keep paired screenshots and stop/route evidence identifiable by screen ID. When a capture is omitted or a branch is observed only in the manual, record that coverage explicitly. Publish redistributable native screenshots from the authored fixture with the reference. The GOG originals and installation-backed captures stay in [the private artifact store](../evidence/original-ui-reference.md#private-capture-set).

The first screenshots should advertise the game a newcomer is meant to encounter. Show the opening map with controls, the station or track preview over the map, the train route panel with both stops, and the resulting medal. Put links to the current native screenshots directly beside the proposed state in the catalog as each task lands.

## Later interface work

The broader original experience includes campaign selection and progression, company creation and financing, industry and cargo management, ledger reports, the stock market, multiplayer, and the editor. The original interface inventory is the starting list for these slices. Their controls should follow their engine capability and release scope. For now, the plan uses *Go West!* to get the core window ready and keeps the existing [hands-on acceptance requirement](https://github.com/diegoami/rt3engine/issues/286) open.

## Playability after the first six tasks

2026-12-22 · This proposal supersedes **Proposed implementation order** above. Tasks #310–#315 landed. Their [Windows proof](../evidence/ui-play-proof-v1.md) now establishes visible controls. The [video reference](../evidence/original-ui-reference.md#play-observations-from-video-2026-12-22) also qualifies the earlier track-first assumption (E1 01:50–01:54). Keep the station-first path. The [owner's C9 decision](../milestones.md) stands.

### A first player's test

On Windows with the installation configured, give a newcomer a launch icon and the goal of connecting Boston and Buffalo. At 800 × 600 in 3D, cover the title text. Use only the mouse, with no keys, coordinates, recipe or coaching. Record actions, wrong turns and the first place help was necessary. Any required help fails this rehearsal.

1. Start fresh, identify the paused date, target and deadlines, find both towns and recover from a refused site. Place two stations and tell which town each serves. Build the route and identify its ends.
2. **Before buying**, save, quit, relaunch and resume. Recognize the date, stations, route and pending objective. Buy once, correct an incomplete stop list, dispatch and explain the medal from the window. Gold can arrive at tick zero ([proof](../evidence/ui-play-proof-v1.md#the-journey-by-the-test)).
3. In the next few minutes dismiss the result, find the train, run until it moves, pause, read its active stops and current or next stop, then save and return to that service. Verify that inspecting costs no orders. Record where a player loses sight of the train even if the script passes.

### Action counts

Count one deliberate control activation, site choice or continuous drag as one action. Exclude hover, waiting and camera travel. Video counts are inferred minimums from distinct changes, native counts reconstruct the [visible journey](../evidence/ui-play-proof-v1.md#the-native-window-run-2026-12-20) and [tool checks](../evidence/ui-tools-v1.md#checks). Compare equivalent decisions, since Lowell is not Buffalo.

| Step | Original | Native today |
| --- | --- | --- |
| Leave final conditions and form company | E1 00:10–00:17 at least 3 (dismiss, open row, accept) | 1 Start with company supplied |
| Place from a ready preview | E1 01:50–01:52 and 05:02–05:09 suggest 1 each | 1 each. Station plus two town buttons add 3 to reach those previews |
| Extend track | E1 04:10–04:13 suggests 1 drag, no separate commit seen | A free two-point draft plus Commit takes 3 ([manual controls](../evidence/m10-windows-run.md)). Snapping can finish earlier. Track and Route take 2 for the entire objective line |
| Open train setup, add two stops and put into service | E1 27:56–28:09 gives 4 core actions (open, Boston, Lowell, Buy) plus at least 4 optional actions (open cargo, check caboose, apply to all, exit, with further edits possible). E1 06:10–06:12 adds 2 for an unsuccessful Buy and dismissal in the earlier attempt | 5 core actions (Train, Buy, two stops, Dispatch). No equivalent cargo edit. A refused Dispatch keeps the draft |
| Read both active stops after confirmation | E1 07:04–07:06 and 28:08–28:09 show 0 additional selections | No equivalent in the [roster](../evidence/ui-train-v1.md). Pick starts another draft |
| Save and return | No video count. Captures 54–58 establish named saves | 1 Save and 1 in-place Reopen. Closing and relaunching the pair is a different path |

The largest apparent multiplier is manual extension, conditional on the gesture inference. There is no evidence for a large overall click penalty. Preserve the shortcut and the five-action train path. Measure retries separately from those budgets.

### Friction ranked by consequence

1. **Cannot finish unaided after quitting.** Captures 54–58 expose a return path. [Session](../evidence/ui-session-v1.md) reopens only the current pair and the [smoke run](../evidence/ui-play-proof-v1.md) launches it externally after gold.
2. **Unclear what to build next.** E1 01:52 and 05:09 label already served towns. The [briefing](../evidence/ui-briefing-v1.md) gives the first step, [opening](captures/ui-01-opening.png) overlaps overview names and [tools](../evidence/ui-tools-v1.md) describe the hovered site. The player must infer when Route is useful.
3. **Hard to correct a bad site.** E1 04:09 puts the rule at the pointer. The [native refusal](captures/ui-04-station-refusal.png) separates a red ring from a technical name and advice across the viewport.
4. **Unclear whether the train exists or has stops.** E1 06:11 blocks purchase and 07:06 keeps the route visible. [Native Buy](../evidence/ui-train-v1.md) persists separately and the [medal frame](captures/ui-06-medal.png) shows an empty draft.
5. **Hard to inspect without starting over.** E1 01:54 and E2 12:00 retain local detail. [UI-04 and UI-06](README.md) lack station browsing and offer a single train focus.

### Delivery order

Update 2026-12-22 · Interleave the tasks below with the [visual plan](visual-plan.md)
in [backlog order](../../BACKLOG.md#native-3d-play-backlog-2026-12-22).
Use V7 for the first optional feedback request. P5 remains the full
rehearsal before the owner decides C9.

One PR per row. The [issue bodies](playability-tasks.md) form the detailed part of this plan, including dependencies, exclusions and failing checks. Before C9, keep the existing operations and close the gaps in the middle of the journey first. After C9, reprioritize from the owner's actual wrong turns.

| Phase | Task | Exit check |
| --- | --- | --- |
| Before C9 | P1 Launch and resume Go West! with the mouse | Restart before purchase with three orders |
| Before C9 | P2 Guide construction from town to route | Reach both stations and Route without a recipe |
| Before C9 | P3 Explain refusals at the pointer | Recover without changing the saved network |
| Before C9 | P4 Keep the dispatched route visible | Distinguish paid, drafted and running states |
| Before C9 | P6 Inspect built stations | Focus either site without opening a draft |
| Before C9 | P5 Rehearse the interrupted journey | Verify restart, medal and movement without title reads |
| After C9 | P7 Extend track in one drag | Keep point editing and cancel safely |
| After C9 | E8 Establish evidence for per-stop cargo rules | Seek a separate engine scope decision |

Defer financing, construction prices, service economics, changes to purchase atomicity and medal rules. Each needs separate mechanics evidence and owner scope before any dependent UI. The cargo example below is the first proposed investigation. None of these tasks changes C9 or substitutes for the owner's recorded play.
