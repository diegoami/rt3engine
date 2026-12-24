# Railroad Tycoon 3 play interface

**[Go West! illustrated gameplay guide](gameplay-guide.md)** · 56 screenshots from the original game · [Private PDF](https://drive.google.com/file/d/1O7Lz42ouFWKWIyhp6GJwFO18b5l8Cmfx/view)


The target is a native railroad management window in which the map stays useful while the player builds, inspects, and manages the railway. A new player should be able to locate the objective towns, find the relevant tools, understand each preview, and get a train moving using the interface itself. This is the entry point for [the implementation plan](implementation-plan.md) and [the UI work in #306](https://github.com/diegoami/rt3engine/issues/306).

See the [native 3D visual plan](visual-plan.md) for the revised layout and the
[combined backlog](../../BACKLOG.md#native-3d-play-backlog-2026-12-22) for the order of work.
Since 2026-12-22 the window has the original's own layout, drawn with the
installation's art: what stands where, what is this client's own, and what is
not established is in [ui-lower-strip-v1.md](../evidence/ui-lower-strip-v1.md).
The sketch below records the earlier layout, and the native column of the
catalog the state before it.

## What we are trying to build

The original puts persistent controls, a navigable map, and tool-specific information around its 3D world. The native design should carry over those jobs, the order in which the player needs information, and the feedback from a successful or refused action. The proposed layout below uses an original presentation with a top status bar, a side panel, and a message below the viewport. It is a functional sketch for planning.

```mermaid
flowchart TB
    Time["Go West! · January 1840 · Pause / Run · Objective · Save"]
    Tools["Inspect · Track · Station · Train"]
    subgraph WorkArea["Railway workspace"]
        direction LR
        Map["3D map: Boston, Buffalo, track and trains<br/>Show placement preview and refusals at the cursor"]
        Panel["Selected tool<br/>Overview map and town focus<br/>Build controls or the ordered train stops"]
        Map <--> Panel
    end
    Feedback["Action feedback: choose a site within the town's catchment"]
    Time --> Tools --> WorkArea --> Feedback
```

The opening view gives the player a date, an objective, and time controls. Construction adds a visible preview alongside the tool's options. Train planning shifts attention to a locomotive and ordered stops while keeping the route visible. The same window confirms what changed and lets the player find it again after reopening.

## Screen and workflow catalog

The 2026-12-22 additions use [video file keys and elapsed times](../evidence/original-ui-reference.md#play-observations-from-video-2026-12-22). See the [new work order](implementation-plan.md#playability-after-the-first-six-tasks) and [draft issues](playability-tasks.md).

Capture IDs identify original screenshots in the [private gallery and capture manifest](../evidence/original-ui-reference.md#private-capture-set). The [public publisher manual's interface spread](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7610/manuals/manual_en.pdf?t=1569013196#page=11) shows the map, radar, action buttons, activity pane, and hover help together. What the native window shows since UI task 1 ([#310](https://github.com/diegoami/rt3engine/issues/310)) is recorded in [ui-layout-v1.md](../evidence/ui-layout-v1.md), and since UI task 2 ([#311](https://github.com/diegoami/rt3engine/issues/311)) in [ui-briefing-v1.md](../evidence/ui-briefing-v1.md), and since UI task 3 ([#312](https://github.com/diegoami/rt3engine/issues/312)) in [ui-tools-v1.md](../evidence/ui-tools-v1.md), and since UI task 4 ([#313](https://github.com/diegoami/rt3engine/issues/313)) in [ui-train-v1.md](../evidence/ui-train-v1.md), and since UI task 5 ([#314](https://github.com/diegoami/rt3engine/issues/314)) in [ui-session-v1.md](../evidence/ui-session-v1.md), and since UI task 6 ([#315](https://github.com/diegoami/rt3engine/issues/315)) in [ui-play-proof-v1.md](../evidence/ui-play-proof-v1.md). The native captures from the authored fixture at the baseline size are in [captures/](captures/), beside the rows they show.

| ID | Screen or state | Original example | Native direction and gap before the new layout | Native capture (authored fixture, 800 × 600) |
| --- | --- | --- | --- | --- |
| UI-01 | Scenario entry and briefing | Go West! briefing and company setup, captures `65`–`69`. E1 00:10–00:17 moves from conditions to company row to financing. | A visible briefing and an obvious next action at the paused start. A fresh scenario opens paused with its briefing over the map — the objective, the deadlines and the next step — and Start dismisses it; the Briefing control shows it again. A command still initializes the pair. Explain that the company already exists and keep the next action visible after Start. | [ui-01-opening.png](captures/ui-01-opening.png) |
| UI-02 | Map and navigation | Radar navigation and persistent main view, captures `44` and `70`. E1 01:54 shows highlighted buildings and a station marker above station figures. | The 3D viewport remains dominant. Show a navigable overview, the camera footprint, and quick focus on the two towns. Town labels exist, 2D/3D switching is a visible control in the top bar, the side panel has an overview map with the camera's footprint and a button for each objective town, and a click on the overview or on a town's mark moves the view there. At baseline the overview labels overlap in the opening fixture. Keep both names readable and distinguish a served town from a camera target. | — |
| UI-03 | Track preview, refusal, and commit | Track pane, refusal, and first committed segment, captures `30`, `32`, `33`, `70`, `71`. E1 04:09–04:13 changes from a local warning to an extension without leaving Track. | Show which segment is proposed, its join points and grade, and why it can or cannot commit. Retain the current manual tool and offer the existing route search as a labeled action. Today the Track tool's panel shows the points laid, the join points, what a click would snap to, the draft's grade and the refusal it would get, with Commit, Cancel, Undo and Route buttons; since #425 the pane's bulldozer takes down track and stations, and asks first ([taking-down-v1.md](../evidence/taking-down-v1.md)); since #427 its buttons choose double track, the kind of bridge, tunnels and overpasses, and a line that is there gets a second track by a click or a drag ([building-structures-v1.md](../evidence/building-structures-v1.md)); the draft itself is still drawn only as a rubber band. Put the reason beside the candidate as well as in the panel. | [ui-03-track-refusal.png](captures/ui-03-track-refusal.png) |
| UI-04 | Station preview and inspection | Coverage, placement, and station details, captures `45`, `53`, `72`, `73`. E1 01:50–01:54 suggests Boston before rail. E1 04:53–05:09 shows Lowell after rail. | Show footprint, heading, connected track and towns served before committing. After placement, the station list should focus the station and show its service coverage. The Station tool previews the catchment, the footprint, the track the station brings along and the towns a site would serve, in the colour of a site the session would accept or refuse, and its panel turns the heading and says what to do about a refusal. The stations' list goes to a station, and since #416 each has a plate with its name on the map. Keep the served town visible after placement even when the pointer leaves. | [ui-04-station-preview.png](captures/ui-04-station-preview.png), [ui-04-station-refusal.png](captures/ui-04-station-refusal.png) |
| UI-05 | Locomotive and route draft | Locomotive list, ordered stops, per-stop cargo, captures `46`–`48`. E1 06:10–06:17 refuses an empty purchase and lets the player repair it in place. | Show the supported locomotive and consist, a route map and ordered stops, editable selection and a clear confirmation state. The Train tool's panel shows the consist, the train, the ordered stops, whether a dispatch would be accepted and what was last committed, with Buy, Pick, a button for each station offered as the next stop, Remove, Clear and Dispatch; the keys still work. Per-stop cargo is chosen since #399, from the original's own button in this window ([express-v1.md](../evidence/express-v1.md)); older games and *Go West!* keep it dimmed. Explain that native Buy already commits even if Dispatch fails. | [ui-05-route-setup.png](captures/ui-05-route-setup.png) |
| UI-06 | Train roster, focus and ongoing operation | Purchased train, detail view, and pause confirmation, captures `49`–`52`. E1 07:04–07:06 goes straight to loading with both stops visible. E13 64:00 keeps route detail during pause. | Show the running train, its current or next stop, and a way to focus it on the map. Show actual simulation fields. The panel's roster row names the train and the stop it is at or going to, with a Find train button that moves the view to it at the closest zoom; since #416 each train has a plate on the map and a mark on the radar; the train is drawn in the world and the outcome is in the side panel as well as the title. The medal capture says STOPS NONE for the cleared draft beside the dispatched train. Show its active schedule separately. | [ui-06-medal.png](captures/ui-06-medal.png) |
| UI-07 | Save, reopen and outcome | File menu, named save, reload, and Game Status, captures `36`, `54`, `57`, `58`, `61`. E1 07:06 shows loading after purchase. The sampled footage establishes no save round trip. | Show save confirmation, a way to continue the selected session, and the objective result in the main view. Save and Reopen are in the message bar beside the pair the session is kept in, with what the last save or reopen did; a decided scenario is presented over the world and stays in the side panel. Reopen opens the pair the window was started with; there is no window-side browser of other pairs. The native proof saves after gold. Prove a mouse-only return after quitting before dispatch. | [ui-07-reload.png](captures/ui-07-reload.png) |

The original has additional company, ledger, market, cargo, multiplayer, and editor interfaces. Their evidence status is in the [original interface inventory](../evidence/original-ui-reference.md#interface-inventory-from-the-manual). Confirmed captures support the rows above. Manual descriptions give coverage for other screens until they are exercised.

## Reference and implementation evidence

- **Goal2** provides the pattern for a front-door design index that connects observations, decisions, current captures, and work order. [Goal2 design index](https://github.com/diegoami/goal2/blob/HEAD/docs/design/README.md)
- **One-Nil** provides the screen catalog and workflow audit pattern. Each scenario or refusal has an observed state and an entry and exit path. [One-Nil original-game manual](https://github.com/diegoami/onenil-archaeology/blob/HEAD/docs/manual/README.md)
- **TOTENGINE** provides the player-guide pattern of presenting the source interface alongside the current implementation. For RT3, use the public manual, private original captures, and redistributable screenshots from authored engine fixtures. [TOTENGINE user guide](https://github.com/diegoami/totengine/blob/HEAD/docs/manual.md)
- **RT3 evidence** records the actual original play session, including its limitations, and the current native Windows acceptance attempts. [Original interface research](../evidence/original-ui-reference.md) · [Native play record](../evidence/m10-play-acceptance.md)
