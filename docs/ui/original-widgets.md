# Original widgets for mouse play

[Start with the illustrated gameplay guide](gameplay-guide.md) · [Backlog](../../BACKLOG.md#native-3d-play-backlog-2026-12-22)

## Installation cross-check, 2026-12-22

Read the local PK4 tables for Data/2D, walked the 46 window layouts,
joined control IDs to tooltip IDs in Data/Language/RT3.lng and checked
image bag names against the IMB and DDS archives. Compare the
[format evidence](../evidence/ui-assets-v1.md) and original captures
69 and 47. Guide chapter numbers below refer to the private PDF.
An ID establishes an intended role. A visible change needs the frames.
Neither establishes the sprite index for each interaction state.

| Window and widget count | Control IDs and observed role | Art reference |
| --- | --- | --- |
| Game.win · 42 | 2056 radar. Top row 2011 track, 2012 station, 2013 train. Middle row 2017 companies, 2018 stations, 2019 trains. Bottom row 2035 company detail, 2014 stock, 2016 overview. 2015 files, 2021 ledger | GameWindow.imb for these buttons. Radar is an embedded view |
| Game.win | 2060–2065 pause through very fast, 2043–2046 rotate and zoom | GameWindow.imb. Verify when camera buttons appear before assigning positions |
| FileOpt.win · 8, FileRqst.win · 5 | 7002 load, 7003 save, 7004 briefing, 7007 quit, 7008 cancel. 8002 load selection, 8003 cancel, 8004 name field | FileOpt.imb and FileRqst.imb for buttons |
| StationPlace.win · 32 | 27004–27006 station sizes, 27015 rotation, 27016–27017 style arrows | StationPlace.imb on style arrows. Size and rotation have no direct bag name |
| tracklay.win · 46 | 39000 undo, 39006 single and 39007 double track | TrackLay.imb on Undo. No direct bag on those track choices |
| StationList.win · 15, StationDetail.win · 19, TrainList.win · 15 | 25006/25005 and 13006/13005 expand/collapse the respective lists | GameWindow.imb appears in all three |
| TrainBuy.win · 31 | 11004 route view, 11008/11009 zoom, 10300–10303 pan, 11010/11011 stop editing, 11012 cargo, 11002 buy, 11003 cancel | TrainBuy.imb for Buy and Cancel, TrainDetail.imb for map controls and stop tools. Check TrainBuyBackground.imb separately |
| TrainDetail.win · 82 | 26013 route view, 26031 centre, 26032 lock, 26048/26049 previous/next, 26023/26024 expand/restore map | TrainDetail.imb for these buttons, GameWindow.imb for 26030 close |

Confirmed top-level texture names include GameWindow_A.dds, Fileopt_A.dds,
StationPlace_A.dds, Tracklay_A.dds, TrainBuy_A.dds and TrainDetail_A.dds.
Case varies. Preserve the reader's case-insensitive lookup. A blank bag
requires evidence of how the image is supplied. Do not assign a nearby
texture by guesswork.

## Widget task bodies

One PR per heading in the [combined order](../../BACKLOG.md#native-3d-play-backlog-2026-12-22).
Each inherits the [visual plan's test and asset rules](visual-plan.md).
Require the installed graphics for verified roles. Use existing plain
controls for unsupported resources and clearly identify native-only actions.
No substitute icon set, speculative panels or simulated financial values.
Keep unavailable original operations inactive with an explanation.
No new mechanics or orders from browsing. Use the existing host commands.

### U1 Bind original control art and hover help

Use chapters 3, 4 and 22 and capture 69. Resolve Game.win → control →
bag → image rectangle → DDS level, plus the language tooltip. Record
how the widget's reference rectangle maps onto the captured client area.

- [ ] Prove the first three hammer buttons at 800 × 600. Match position,
  art and help for each observed state. Check a second scale. Mark
  unobserved states unresolved. Draw and hit-test the same rectangles.
- [ ] First swap station and train bindings in a test. Verify independent
  pointer, image and tooltip checks fail. Test missing bag, invalid index
  and no installation. A text-only fallback cannot pass the installed check.

### U2 Operate the clock and file menu from the lower strip

Use chapters 3, 24 and 25 and captures 36, 54, 57, 58. Wire the verified
Game and FileOpt targets to the session clock and current pair. No save
browser, time simulation changes or invented speed ratios.

- [ ] Click pause and run, see selection and transient confirmation.
  Map only supported rates. Open File, show the briefing and return,
  save, reopen the current pair, cancel and quit with visible error recovery.
  Make the single-pair limitation clear before loading. Keep the saved pair usable for P1.
- [ ] First click File on the old layout and require the menu. Verify no
  world input beneath it. Exercise locked save and a successful round trip.
  Tick and log checks must distinguish a pause from a changed lamp alone.

### U3 Operate station and track tools in their original panes

Use chapters 4–10. Bind StationPlace and tracklay to the existing heading,
preview, draft, Undo and Route actions. Exclude new sizes, style mechanics,
bridges and costs. Preserve the native manual completion controls.

- [ ] Click the two hammer buttons in turn. Keep the radar and tool grid
  fixed. Rotate by mouse, see both connection points, place a station,
  start and cancel a draft, finish another and undo it. Show Route as a
  native action for the objective pair. Keep the pointer warning readable.
- [ ] First disconnect rotation and require the footprint to turn. Test
  cancel and refused placements for unchanged digest. Verify Undo changes
  the correct build and never consumes a draft click meant for the world.

### U4 Choose stops on the original train route map

Use chapters 12–17 and 22–23, plus capture 47. Use TrainBuy's pane
arrangement, the supported locomotive and the host's offered stations.
Leave per-stop cargo mechanics to E8.

- [ ] Keep the navigation radar distinct. On the route map hover to name
  a station, click to append it and update both number and row. Offer the
  station chooser, remove-last and clear through visible controls. Use the
  actual native semantics in help where they differ from the original.
- [ ] Retain separate Buy and Dispatch. Show what survives cancellation.
  Recover from one stop without buying twice. Keep five core activations
  on the clean journey. Do not claim original purchase atomicity.
- [ ] First misroute a route-map click to camera focus. Require a numbered
  row and unchanged world camera. Test map zoom, both stop orders, removal,
  refusal, corrected dispatch and one purchase in the durable log.

### U5 Inspect stations and trains from the original lists

Use chapters 10, 18–21 and 26, plus captures 50 and 53. Bind list rows to
actual station sites and the supported train. Use P6 for station focus
and V6 for camera follow. Exclude unsupported service meters and economy.

- [ ] Open each middle-row list, expand, restore, double-click a row to
  inspect, then close back to the list. Show the active route and status.
  Bind centre and lock separately. Explain unavailable cycling when only
  one service exists. Only display values the engine provides.
- [ ] First break the row-to-object mapping. Require the selected station
  and camera to agree. Check empty lists, a long list, a single train,
  changing status and close without lost orders or a world click.

## No-key acceptance

For V7 and P5 run all five workflows with key input empty and title text
unavailable. Start at the launch icon. Do not invoke host actions directly.
Use visible hints, including the bottom help strip, for every operation.
Exercise the equivalents of F1–F4, P, V, camera keys and zoom, T/G, Enter,
Esc, Undo, L, B, numbered stops, Backspace, D and S. Include a way back
to selection from each tool. Record the clicked widget, visible result
and order delta. Fail the rehearsal if any step requires a shortcut,
typing a file name, memorizing an invisible target or reading a debug log.
