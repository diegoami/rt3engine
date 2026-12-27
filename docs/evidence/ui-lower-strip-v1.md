# The window in the original's layout

2026-12-22 · Tasks V1, V2, V3, U2, U3, U4, U5, P2, P3, P4, P6 and V6 of the
[backlog](../../BACKLOG.md#native-3d-play-backlog-2026-12-22). How a control
finds its picture: [ui-widget-art-v1.md](ui-widget-art-v1.md). It replaces the
side column of [ui-layout-v1.md](ui-layout-v1.md); what that record says about
one layout for drawing and hit-testing still holds.

## What stands where

| Part | From | Native use |
| --- | --- | --- |
| Radar, lower left | `Game.win` 2056 | The whole map, north up, with every town, the player's stations and trains, the view's outline and the two objective towns by name. A click or drag moves the view |
| Tool grid | 2011 to 2019, 2014, 2016, 2035 | Track, station and train hammers. Station and train lists. The other four are dimmed and say they are not in this version |
| Folder and lamps | 2015, 2060 to 2065, 2021 | File menu. Pause and the one running speed. No other speed is offered, since no ratio is established |
| Pane | `StationPlace.win`, `tracklay.win`, `StationList.win` | The tool's or the list's. With no tool, the objective and what of it is done |
| Help strip | 2005 | The control under the pointer, else the last refusal, else the tool's hint |
| File menu | `FileOpt.win` | Load (the same pair), Save, Briefing, Quit, Cancel |
| Train window | `TrainBuy.win` | Engine, route map, stops, Buy then Dispatch in one place, Cancel |
| Briefing and outcome | `DefaultDialog.imb` | The frame, with this client's words |

A rectangle comes from the layout. Without an installation the same places are
declared in `chrome/places.rs`, and the parts are drawn as plain shapes with
words. The interface keeps 4:3 at the window's lower left; a wider window gives
the rest to the world above and leaves the strip's right end plain.

## This client's own, and said to be so

- The **guide bar** over the world: the two towns with a lamp once served, the
  next step, and the camera's buttons. The original shows rotate and zoom
  pictures (2043 to 2046) only in some state no capture holds, so they stand in
  this bar rather than at a guessed place.
- **Route**, **Finish** and **Cancel** in the track pane, **Clear stops** and the
  station chooser in the train window, **Find train** and **Follow**.
- **Buy and Dispatch are two orders.** The original buys with the route. The
  window says that a bought train stays bought, and closing it drops only the
  drafted stops.
- **A name beside the pointer**: where it rests on a picture for a third of a second, the name and
  what it does stand beside it, and in the line at the bottom at once. The pictures have no words
  on them, as in the original. (Until 2026-12-27 they had their names on them until they were
  used, #416; the owner found it too much text.)
- **A wide window**: the original's board is 4:3. In a wider window the pane and the help line
  grow to its end, by laying plain columns of the art again. Up to 1,200 pixels high the art is
  drawn at the size of the window; above it at its own size, and from 1,800 and 2,400 on half
  as large again and twice as large, so that it stays sharp.
- **Plates and coins** over the world (#416): the names of the player's stations and trains, and a
  coin on each industry for sale. The original's captures name towns alone; one recorded
  frame has a mark over a station that is looked at.
- **Industry** beside *News* in the objective's pane: the list of what is for sale.
- **One's own industries** (#676, 2026-12-27) are the first page of that list once there are
  any: *Yours* (how many, what they are worth, what they earned this year and last) and *For
  sale* stand side by side over the rows. A row names the kind and the nearest town, what it is
  worth and what it earned; what earned most last year comes first. A click goes there and opens
  its sheet, also while a game is watched. *Worth* is what buying it would cost now by the
  engine's price (`Session::industry_worth`), not what a sale brings, which is half of what was
  paid; what nobody could buy counts with what was paid. The coins of one's own are green, those
  for sale yellow or brown. *Industry* also stands beside the close button while the stations,
  the trains, one train or the companies are in the pane, and the key `I` opens the list from any
  pane but the train window (declared: the original gives its *Ledger - Industry List* no key,
  and `I` to the income statement, which has no key here). Declared: this list is the client's own, the original is not known to
  have one here.
- **Bulldoze** in the track pane works since #425 ([taking-down-v1.md](taking-down-v1.md)).
- **Double**, **Wood**, **Stone** and, from 1865, **Steel** work since #427, with *Tunnels* and *Overpasses* below them
  ([building-structures-v1.md](building-structures-v1.md)). The bridges are dimmed in a game begun before there were any.
- **Resign** and **Settings** are dimmed. So are the other station sizes, service buildings, the flexible heading,
  and the cargo editor (E8) and the ledger. Both work since #399 in games with
  passengers and mail, at their own places ([express-v1.md](express-v1.md)).

**Company detail** (2035) and **stock** (2014) work since #403 in new games with costs beside *Go West!*
([money-and-shares-v1.md](money-and-shares-v1.md)); elsewhere they stay dimmed.

## Checks

The window tests drive pointer polls at the drawn controls and read the frame
and the session apart. `window_railway.rs` covers the opening view, the route
map, a one-stop refusal, the lists and following. `mouse_journey.rs` plays *Go
West!* over the installation from the briefing to a moving train with no key,
closing the pair after Route and opening it again with three orders before the
purchase. It uses real files and locks and new objects, not a new process; the
native-window run on Windows is P5.

Each of these was seen to fail with the behaviour taken out:

| Behaviour taken out | Test that failed |
| --- | --- |
| The view follows the train | `a_followed_train_stays_in_the_middle_until_the_map_is_dragged` |
| The opening is over the first town | `a_scenario_opens_over_its_first_town_with_a_site_to_build_on` |
| A list row leads to its own station | `a_station_of_the_list_is_found_and_inspecting_orders_nothing` |
| A route map click adds a stop, not a camera move | `a_click_on_the_route_map_adds_a_numbered_stop_and_leaves_the_worlds_view` |

The first of these passed at first with following removed, since the train had
not gone far enough to leave a still view; it now has to travel more than half
the view.

## Not established

- The original's hover tint, its chosen state and its pressed look (see the
  widget record).
- A medal at tick zero is the engine's rule and is unchanged.
- The world: town houses are a declared marker
  ([m10-assets-v1.md](m10-assets-v1.md)), the ground has no texture (V8).
- Nothing here is Windows desktop acceptance.

## Drawing time

The world and the window drawn together, release build on a shared 4-core Linux machine,
100 frames of a pan and 100 of a followed train over *Go West!*: median 13.5 ms and
95th percentile 21.4 ms at 800 × 600; 22.4 ms and 37.5 ms at 1280 × 960. The clicks of
the journey test missed no control. The test is
`frame_times_of_a_pan_and_a_followed_train`, run on request.
