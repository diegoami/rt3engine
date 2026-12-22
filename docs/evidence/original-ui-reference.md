# Railroad Tycoon 3 interface reference

2026-12-18 · Research for [the native interface work](https://github.com/diegoami/rt3engine/issues/306) and [C9 acceptance](https://github.com/diegoami/rt3engine/issues/286).

The reference follows the original single-player railway workflow from game selection to a running train, then inventories the management screens the game puts around that workflow. It records actions, feedback, and transitions so they can be tested independently of visual design.

## Sources and scope

- The local GOG installation includes an English, 48-page PDF manual. The copy consulted had SHA-256 `8368507dbb6f5e0a1ad1da36035d06fad8a56821cffc8403acd59b68174343f5`. Page numbers below are printed page numbers. The PDF stores two printed pages per sheet. [GOG edition](https://www.gog.com/en/game/railroad_tycoon_3) · [Publisher manual](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7610/manuals/manual_en.pdf?t=1569013196)
- The original GOG executable has SHA-256 `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`. The title screen reports version 1.05. Play used an 800 × 600 game window in a disposable Wine 10.0 prefix in WSL, with the shared capture lock. Terrain rendered pale in this setup. The capture supports observations about controls, labels, previews, and transitions. [Installation provenance](../environment.md)

## Play observations

The play session covered the Operations tutorial, two campaign starts, and a British Isles save with an existing Bath–Gloucester railway. The visible controls were sufficient to play these workflows without command-line access to the game. The British Isles fixture supplied the railway so that the train workflow could be tested independently of a cross-map construction run.

| Capture | Original-game action and result |
| --- | --- |
| `05-main-menu`, `06-tutorial-entry` | The title screen exposes Tutorial, Single Player, Multi Player, High Scores, Settings, Extras, and Exit. Tutorial separates Operations from Money Matters. |
| `08-tutorial-intro`, `12-company-list`, `13-company-dialog` | A contextual tutorial prompt explains map navigation over the live world. It points at View Companies for the first business action. Double-clicking the available startup row opens a company dialog with personal and outside investment, name and logo, and OK/Cancel. |
| `19-single-player`, `20-campaign`, `63-first-room` | Campaign, scenario, and sandbox each have a new and load entry. Campaign difficulty comes before the museum. Its first case reports *Go West!* on hover. The side arrow changes rooms. |
| `65-go-west-briefing`, `66-go-west-gold`, `67-go-west-company` | The original opens in January 1840 with a briefing over the world and lists the three medal deadlines on consecutive pages. It states the restriction on disconnected track. Closing the briefing exposes the Boston world label and the startup company row. The displayed gold year is 1856. The briefing wording alone leaves the boundary-day mechanic unverified. |
| `68-go-west-financing`, `69-go-west-ready` | The Easy run offered $250K of personal investment and $2,500K of outside investment. Confirming the company exposed operational cash in the interface and enabled construction. The build-station button's hover help appeared at the bottom of the window. |
| `70-go-west-radar`, `71-go-west-track` | Clicking the small map moved the main camera. Track mode replaced the activity pane with track, bridge, tunnel, crossing, and undo controls. I dragged a first track segment and cash fell from $2,720K to $2,704K. Moving the tool off that railway then showed a red warning by the cursor and a fuller explanation at the bottom. |
| `72-go-west-station-preview`, `73-go-west-first-station` | The station tool showed a building preview, green coverage, rail alignment, size, style, cost, and orientation options. Clicking placed a small station beside the railway. It appeared in View Stations as Lowell with freight and express amounts, and cash fell another $50K. This run exercised first construction and stopped before the Boston–Buffalo objective. |
| `30-original-track`, `32-track-drag`, `33-track-local` | In a German campaign start, attempted extension into Saxony showed a red territory-rights refusal and an explanation in the help strip. An isolated new segment then showed the disconnected-track refusal. The first drag had already spent some cash and enabled undo. The captures establish the refusal feedback and leave the exact commit boundary open. |
| `43-load-scenario`, `44-british-isles-load` | The standalone load screen selected the British Isles fixture and showed its map thumbnail. Opening it restored the Bath and Gloucester railway. The campaign's in-game load list had not listed that standalone fixture. |
| `45-station-preview`, `52-station-details`, `53-station-inspection` | Moving a medium station preview near Bath highlighted nearby buildings and gave town-level connection feedback. In View Stations, double-clicking Bath moved the camera to the station and showed incoming and outgoing cargo figures in the activity pane. The pause control was visible and briefly showed a large pause confirmation in the world. |
| `46-locomotive-picker`, `47-train-route`, `48-cargo-rule` | Add Train opened a separate purchase panel. It showed locomotive data and a grade/load speed table beside a route map. I clicked Bath and Gloucester on the map in route order. Numbered map markers and matching stop rows appeared. Double-clicking Bath opened its cargo policy with automatic or custom cargo and minimum/maximum car counts. |
| `49-purchased-train`, `50-running-train-detail`, `52-station-details` | Buy deducted $10K and added a second train to the roster. Double-clicking the new train focused its camera and detail panel with its two stops, route map, service meters, and cost/revenue information. I ran at Very Slow and then paused. The train had moved along the track by the next capture. |
| `36-file-menu`, `54-save-dialog`, `57-saved-reload-list`, `58-save-reopened` | File Options grouped Load, Save, Briefing, Settings, Resign, and Quit. I entered a new name, saved, selected that entry in Load, and reopened the game. The roster still showed the original train and the new train in February 1829. The generated save stayed in the disposable installation. |
| `59-overview`, `60-ledger`, `61-game-status` | Overview switched the activity pane to map analysis controls. The ledger opened a company overview with report links and separate tabs. Game Status gave the scenario's targets, deadlines, and current progress, with a link back to the briefing. |

The manual fills in the areas outside those captures, including multiplayer and editor workflows, detailed company reports, stock trading, and the full catalogue of map overlays. The observed start and construction in *Go West!* and the observed train workflow on the British Isles line are distinct test runs.

## Private capture set

The capture directory is `rt3drive:rt3engine/oracle/ui-reference/rt3-1.05-2026-12-18/`. Its `index.html` links 37 original screenshots by the identifiers in the table. `SHA256SUMS.txt` covers the screenshots and the gallery. The British Isles run started from the existing private `saves/b1.gms` fixture, SHA-256 `2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a`. The local save reopened during the run, `ui-reference-run.gms`, had SHA-256 `e39221789bf156f9e7b1e3a63102b6fbea93577a815cb5422cbda2da2acacdfc`.

## Reading the interface during play

- The nine primary controls provide access to construction, lists, and analysis. Visible buttons lead to a context that stays on screen as the player makes decisions. The lower help strip names a hovered action, and a map-local error can tell the player precisely which candidate location caused a refusal.
- The small navigation map and the route map use different controls. The navigation map moves the camera. The route map appends a numbered stop with a regular click and offers an insertion shortcut on hover. The stop list provides another way to enter or change the same plan.
- Construction feedback answers the next decision before commit. For track, the track mode and infrastructure settings stay visible while the player drags and receives a grade, cost, or refusal. For stations, the town label, buildings in range, orientation, and price share the preview. The original asks for track first. The current native Go West! recipe starts with stations and its route action uses their connection points. [Native recipe](m10-windows-run.md#how-to-play-go-west-from-its-start-claims-c4-to-c7)
- The game keeps information about an active train close to the route list. Its detail view brings together the next stop, motion or service status, maintenance, fuel, and route editing. In the native client, equivalent feedback can be verified independently of the underlying economic model.

## Interface inventory from the manual

| Player task | Screen, controls, and feedback | Manual |
| --- | --- | --- |
| Choose what to play | The main menu leads to a tutorial and to single-player campaign, scenario, and sandbox entry points. Single-player modes have their own load lists. Scenario selection and its briefing establish the map and its goals before play. | Ch. 2–3, pp. 10–21 |
| Read the active game | The main view presents the world, a small navigable map, action buttons, a contextual pane, and help for the hovered control or current operation. Date, speed, and available company cash are visible without opening another screen. | Ch. 4, pp. 21–30 |
| Find a place | Move across the map by edge scrolling, arrow keys, or dragging. The small map shows towns as points and accepts a click to relocate the camera. The wheel changes scale. Right-button dragging changes the viewing angle. Camera settings offer additional controls. | Ch. 4, pp. 22–24 |
| Set time and inspect the objective | The speed controls pause and change the simulation rate. The date remains visible beside the cash display. The ledger's Game Status tab leads back to scenario goals and current progress. | Ch. 4, pp. 26–30 and ch. 8, p. 62 |
| Choose a company | The company list and details let a player establish or select a company. Financial screens distinguish company resources from personal cash and holdings. | Ch. 2, pp. 11–12 and ch. 8, pp. 56–62 |
| Lay and revise track | Choose the track tool, drag from the start to preview a segment, and release to commit. The viewport and contextual help report the candidate and cost. Escape cancels a preview. Undo removes the last construction. The panel includes single and double track, electric track, and options affecting bridges, tunnels, and grade. | Ch. 5, pp. 30–36 |
| Place and inspect a station | Choose a station size and move the preview along the railway. The preview shows its collection area so the player can judge access to buildings. Station lists lead to detail and move the camera to the selected place. The station tool also exposes service structures. | Ch. 4, p. 25 and ch. 6, pp. 37–42 |
| Build a train's route and buy it | The locomotive picker displays the available engines and their specifications. Select stops on the route map or from a station chooser. The ordered stop list and each stop's loading rules remain visible as the route is assembled. Purchase confirms the configured train. | Ch. 7, pp. 42–47 |
| Follow and change a train | The train list leads to a selected train, its current location, route, locomotive, consist, service condition, and financial information. Existing trains can change stops and loading rules, replace locomotives, or retire. | Ch. 4, pp. 24–25 and ch. 7, pp. 51–56 |
| Understand the map economically | Overview modes reveal cargo prices and supply, company ownership, profitability, grades, and the scenario's status. The cargo view distinguishes goods available to haul from prices at possible destinations. Cargo and industry views support deeper inspection. | Ch. 4, pp. 26–28 and ch. 10, pp. 69–77 |
| Read management information | Company details, company list, player list and ledger expose financial performance, operations, and comparative information. The market shows personal buying and selling power and stock information. | Ch. 8–9, pp. 56–68 |
| Save, load, or change settings | File controls lead to saving, restoring, and game settings. A save is a named entry. The main menu filters available saves by game mode. Settings cover presentation and camera behavior. | Ch. 3, pp. 15–21 and ch. 4, pp. 23 and 28–30 |
| Use the multiplayer lobby or editor | Multiplayer has connection and game setup screens. The editor has separate map creation, editing tools, and scenario/event control panels. | Ch. 11–12, pp. 78–92 |

## What the interface work should verify

| Flow | Observable acceptance check |
| --- | --- |
| Start and orient | Open *Go West!*. Locate both objective towns, the current date, and the time controls using the visible interface. The player can pan, zoom, and inspect while paused. |
| Build a railway | Choose construction tools with visible controls. Track and station previews show the proposed action and actionable refusals. An invalid action preserves the existing network and saved game. A successful action updates the world and feedback together. |
| Make a route | Open the train workflow, see the available train and station choices, arrange the stops, and see when the route is ready. Dispatch produces a train the player can locate in the world. The game signals the objective outcome in the main view. |
| Return to the game | Save, close, reopen, and identify the same railway, timetable, date, and outcome from the visible interface. Compare session state as part of the automated round trip. |

These are checks for the native interface. The original's construction costs, cargo decisions, and route behavior remain mechanics questions with their own evidence. The existing automated engine run covers the declared *Go West!* rules. [Native play record](m10-play-acceptance.md) · [Original track constraints](track-refusals-v1.md) · [Native scenario objective](m10-objective-v1.md)

## Play observations from video (2026-12-22)

### Coverage

Private lynxsupercluster files, each named `NNNNN - Let's play Railroad Tycoon III - Go West X [id].mkv`. Times are elapsed mm:ss, including minutes past 59. File keys below apply throughout the catalog and plan. I inspected local FFmpeg contact sheets in time order and sought back to individual frames at source resolution. No audio, input trace or continuous playback. Actions inferred from successive frames are marked *i*. Times bound the change, not the game's response latency.

| Key | NNNNN / X / id | Samples inspected (inclusive) |
| --- | --- | --- |
| E1 | 00001 / 1 / bJdf1tbNUpg | 00:00–41:00 every minute. Detail below. |
| R | 00014 / Recap / sqHeozusoS8 | 00:00–04:00 every 15 s, detail at 01:15 |
| E2 | 00002 / 2 / KN_zLzq4l5A | 00:00–54:00 every 3 min, detail at 12:00 |
| E13 | 00013 / 13 / EGqQ_OjOk8g | 60:00–71:20 every 40 s, then 71:20–71:32 every 3 s, detail at 64:00 |

E1 detail, with additional single frames inside those ranges:

- Every 6 s from 00:01–01:55 and every 4 s from 03:42–05:38.
- Every 2 s from 01:23–01:51, 04:53–05:15, 05:40–06:28, 06:34–07:02, 07:04–07:52 and 27:50–28:38.
- Every second from 00:10–00:29, 03:59–04:18, 06:10–06:33, 07:03–07:06 and 27:56–28:11. Also checked 01:50, 01:52 and 01:54 at full size.

Skipped E3–E12 entirely and everything between or outside the listed samples. Normal is the supplied description. E1 00:00 starts in the briefing, so the difficulty selection is unverified.

### What changes on screen

| Video and timestamp | Screen or action | What the player did | What the game showed back | What happened next |
| --- | --- | --- | --- | --- |
| E1 00:01–00:22 | Start | Advanced past goals and special conditions, opened startup row and accepted (*i*) | Conditions at 00:10, row by 00:11, Gateway Eastern with $250K personal and $2,500K outside at 00:15 | Company row at 00:17, then an empty station list at 00:22 |
| E1 01:50–01:55 | Boston | Placed a large station (*i*), pointed at station list | Yellow coverage and $200K price, then $2,720K falls to $2,520K by 01:52. Town changes from prospective connection to already connected | At 01:54 a marker, green buildings and Boston's To/From figures share the view. No approach line visible |
| E1 04:09–04:14 | Track | Moved off the Boston line then back to its end (*i*) | Red connection warning at pointer and ownership explanation below. At 04:10 the warning gives way to connection feedback | Green extension by 04:11, longer dark line by 04:13, same tool still open |
| E1 03:48, 04:53–05:15 | Lowell | Tried a medium preview, extended rail, returned to Station and placed (*i*) | Yellow area at 03:48, track cost at 04:53, green coverage along rail at 05:02. Cash drops $2,282K to $2,182K by 05:09 | Already connected label with tool still open, Lowell figures at 05:13 and livestock detail by 05:15 |
| E1 06:10–06:17 | Premature Buy | Tried Buy with no stops, dismissed warning, pointed to Lowell then Boston (*i*) | At 06:11 the warning requires at least two stations and connectivity. Same empty picker at 06:12, one row at 06:16, two at 06:17 | Route map and rows agree on order. Help offers insertion above the selected stop |
| E1 06:20–06:26, 07:04–07:06 | Finish train | Used cargo button, returned to picker, chose Buy (*i*) | Lowell cargo sheet then both stops again. Buy highlighted at 07:04, train detail at 07:05 | At 07:06 Lowell is loading, both rows and numbered map remain, cash $2,142K against $2,182K at 06:17 |
| E1 27:56–28:11 | Another train | Opened Add Train, chose Boston then Lowell, edited Boston and applied across route (*i*) | Empty at 27:57, one stop at 27:59, two at 28:00. At 28:04 maximum five, caboose and apply-all checked. Both rows show five icons plus caboose at 28:05 | Buy highlighted at 28:08, detail by 28:09, naming dialog by 28:11 |
| E2 12:00, E13 64:00 | Inspect during operation | Entered a name (*i*, E2), paused (*i*, E13) | E2 retains Boston unloading and six-stop help under the dialog. E13 overlays pause on the train view | Route rows remain readable in both frames. Return action unknown |
| R 01:00–01:45 | Inspect the network | Changed views (*i*) | Boston world view with Textile Mill annual and lifetime figures, Sell and Upgrade at 01:15 | Wider map at 01:30 and a coloured overlay with analysis controls at 01:45 |

### Reading the earlier rows

- **Correction to the track-first generalization** beside `70-go-west-radar`, `71-go-west-track`, `72-go-west-station-preview` and `73-go-west-first-station`. E1 01:50–01:55 and 04:09 support station first at Boston (inference), while E1 04:53–05:09 shows rail first at Lowell. Keep both examples. A yellow preview can carry connection text (E1 03:48). Neither colour nor that word alone proves a rail link or a committed building.
- E1 00:01–00:17 supports the sequence in `65-go-west-briefing` through `69-go-west-ready` and matches the Easy investment figures. It cannot establish difficulty scaling. E1 04:09 confirms the two warning locations in `71-go-west-track` and the connection case in `33-track-local`, leaving the release/commit boundary and `32-track-drag` territory case open.
- E1 06:10–06:26 extends `46-locomotive-picker`, `47-train-route` and `48-cargo-rule` to this campaign. E1 07:04–07:06 and 28:08–28:09 qualify `49-purchased-train` and `50-running-train-detail`. Detail follows Buy without an intervening roster selection visible in either sample. E13 64:00 supports the pause feedback in `52-station-details`.
- E1 00:00 cannot confirm `05-main-menu` or `20-campaign`. No sampled round trip like `54-save-dialog` to `58-save-reopened`, radar click like `70-go-west-radar`, or decisive medal boundary for `61-game-status` was established (coverage above). R 01:45 supports the analysis pane in `59-overview`, not the overlay's calculation.

The frames cannot settle exact button events, intervening shortcuts, invisible track under Boston (E1 01:54), persistence of the cargo settings beyond the displayed draft (E1 28:05), or whether every purchase opens detail automatically (E1 07:05, 28:09).

— Codex (GPT-6), 2026-12-22
