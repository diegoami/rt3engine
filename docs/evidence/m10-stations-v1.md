# Stations and the first connection (v1)

Claim level: **declared** throughout. The original's station rules (the
placement tool, its refusals, the catchment, the cost) are not recovered
(gaps G2, G7 and G8); the numbers below are the engine's own choices, each
named in one place and tested. Established 2026-12-17, milestone 10 claim
C5, issue [#282](https://github.com/diegoami/rt3engine/issues/282).
Implemented in `crates/engine/src/track.rs` (the rules and
`check_station`), `crates/engine/src/session.rs` (the `BuildStation` order,
`BuiltStation`, `Place`), `crates/client-core/src/lib.rs` (the Station tool),
`crates/rt3play` (keys `F4`, `T`, `G`) and `crates/rt3ctl/src/session_cmd.rs`
(the order's log form). The checks are `engine/tests/station_orders.rs`,
`client-core/tests/station_tool.rs`, `rt3play/tests/station_3d.rs` and
`rt3ctl/tests/station_go_west.rs`. Nothing here claims that the original
places or serves stations this way.

## The order

`BuildStation { at, heading }` builds one station of a declared type at `at`
(world `x`, `z`), turned by `heading` (radians; local X is
`(cos h, -sin h)`, the track axis, as every footprint's). It is checked
against the session's map, water and footprints, recorded in the log with
its tick, and **costs nothing** (declared: building costs nothing in this
release). It clears no route and is not undone by `RemoveLastBuild`.

| Declared | Value | Basis |
|---|---|---|
| building type | `ClpbrdStationSml` | the model the 3D view already draws for a station without one of its own |
| half extents (track axis, across) | 34.5, 30.67 world units | the obstacle samples of `ClpbrdStationSml.bty`'s footprint grid at the declared 92/48 units a sample |
| connection points | on the axis, 42.5 units from the centre (the half length plus 8), point 0 behind, point 1 ahead | the M9 design (`m9-client-ui.md`, *Supported topology*) |
| catchment | cities whose marker lies within 368 units (4 cells) of the centre | declared |
| id | `1,000,000` plus the index among built stations | apart from the save's station slots |
| label | the nearest served city and "Station", else "Station n"; a repeat gets " 2", " 3" | declared |

### Refusals, in the order checked

| Name | When |
|---|---|
| `StationBadPlacement` | the point or the heading is not a finite number |
| `StationOutsideMap` | the centre, a footprint corner or a connection point is off the terrain grid |
| `StationInWater` | the same points, by the declared point rule (a corner of the triangle under it is 0 or NaN) |
| `StationOverlapsBuilding` | the footprint touches a building's declared footprint |
| `StationOverlapsStation` | the footprint touches a built station's |

A refused order changes nothing, in the session or in the log.

## Track and trains

A built station's footprint and its two points join the session's track
site, so M9's track model applies unchanged: the points are snap targets,
a path may start from or end at one (`Join::Station`), no segment may cross
the footprint, and a station is on a chain, and offered as a stop, once a
path ends at its point. A train can be dispatched between two built
stations (`AssignSchedule`, after a `BuyTrain`); the stops carry the
stations' labels. A map start has no train to copy, so the one-key buy of
the client gives the first one: a `Planet Loco` with two `Boxcar`s, by
catalogue names, so the 3D view draws the original's models.

## Trackside stations (#353)

The owner's report on the first playable build was that a station starts with
a track next to it, and that built track connects to that track. The original
agrees: every one of the 222 stations in the shipped maps has its piece of
track beside the building, on its local `+Z` side
([rail-v1.md](rail-v1.md#station-buildings)), and its captures `52` and `53`
show a stub with a buffer at each end. The client therefore builds stations with
a second order, `BuildTracksideStation { at, heading }`. `BuildStation` keeps
its meaning, so older logs replay to the same digests, and no version changes.

| Value | Number | Basis |
|---|---|---|
| the track's distance from the building's centre, along local `+Z` | 49.87 units | measured: the 15 saved `ClpbrdStationSml` joins hold 49.81 to 49.92 |
| its half length, along local `X` | 120 units | declared: the lane in the type's footprint grid is 125 samples, 239.6 units at the declared scale |

- The order records the building, and the track as a path of the network with
  two free ends (`Network::record_station`). There are no separate connection
  points: the player's track joins either end as it joins any track end, so a
  line can run on through a station.
- A train stops at the middle of the station's track. The station is offered as
  a stop once other track continues its own.
- A path turns at most 45 degrees where it joins a station's track
  (`TooSharp`). Other joins have no such rule, as before.
- The site rules above hold with the track's middle and ends in place of the
  connection points. The track may cross no footprint either, and
  `StationOverlapsTrack` refuses a building or a station track across built
  track.
- `RemoveLastBuild` takes back the last thing built, which may now be a station
  with its track.
- Where track is joined end to end it is drawn as one line, so the rails run on
  through the join.

Not claimed: the original's own station rules, how it lays the stub, or its
length. The checks are `engine/tests/trackside_stations.rs`,
`client-core/tests/station_tool.rs` and the window tests of `rt3play`.

## Stations on track (#353)

The original's usual order is track first, then a station on it (its captures
`71` to `73`). A third order does that:
`BuildStationOnTrack { path, at, flipped }`. `at` is a point of the line of a path
that is there.

- The building stands beside the line there, parallel to it and as far from it as a
  trackside station's, on one side or, `flipped`, on the other. It brings no track.
- Trains stop at `at`. The path gets that point if it has none there; its line stays
  as it was, so a running train keeps its route.
- `at` is at least 40 units from either end of the path (`StationNotOnTrack`), and
  the path is not a station's own track. The site rules hold for the building, and
  no track may cross it.
- `RemoveLastBuild` takes back what was built last, in the order of building: a
  path, or a station of this or the trackside kind. A station the train calls at
  stays.
- The Station tool uses this order where the pointer is within 75 units of such a
  place (16 pixels, from far away), for the side the pointer is on.
- The Route button and `session route` go on from the free ends of the line a station
  is on.

**A railway's first track joins nothing.** Before, every path had to join a
station or track. Now a path with two free ends is accepted while there is no
track and no station point at all; after that the rule is as it was. No log
that was accepted before is refused by this. In the Track tool the first stretch is
dragged from any dry ground.

The checks are `engine/tests/stations_on_track.rs` and `rt3play/tests/window_drag.rs`.
Not here: a station on the pieces of an original save.

## The client

`F4` selects the Station tool: a click builds a trackside station at the clicked
point (in the 3D view, the heightfield ray cast's point), `T` and `G` turn
the heading by 45 degrees (the title shows it), and a refusal is shown by
its name in the message area. The tool judges a click with the session's own
`check_station`; the session judges the order again when it is applied. The
station is drawn in 2D and 3D from its footprint, with the model of its
type.

The cities a station may serve are a boot input of the session, in the
digest: for a map start, the 35 cities of *Go West!* without the 24 region
markers (the first 24 records of the city collection, at column 4 of the map,
in each of the 40 version-9701 maps; [m10-scenario-start-v1.md](m10-scenario-start-v1.md)).

## Not in this release

Industries as served places (a station serves cities only); the cargo a
station catchment would load; station cost; removing or upgrading a station;
station types and sizes other than the one; a station in the middle of a
chain (the model runs one simple chain and a station is at its end); the
original's placement and its auto-orientation.
