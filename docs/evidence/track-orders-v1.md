# Track orders in the session, version 1 (milestone 9, claim C5, first slice)

The session validates and applies the client's declared track path as a
session order ([design](../m9-client-ui.md), section 4, *Supported
topology*, *Laying track* and *Engine consequence*; issue
[#164](https://github.com/diegoami/rt3engine/issues/164)). Everything here
is the engine's **declared** model, not the original's: the original's
grade, curvature, cost and snapping rules are open (gaps G4 and G8).

## One validator, in the engine

`crates/engine/src/track.rs` holds the track types (`WorldPoint`,
`Provenance`, `Footprint`, `SnapTarget`, `Join`, `BuildTrackPath`, the
track `Refusal`), the declared thresholds, the geometric rules and the
topology a commit changes (`Network`). They moved there from
`crates/client-core/src/track.rs` unchanged; the client core re-exports
them and keeps the drafting, snapping and gesture logic, with its own
`Network` for its commits. The client core's track-tool unit tests are
unchanged ([client-core-v1.md](client-core-v1.md)), so its behaviour is the
same for
a world that declares no saved legs. A world that declares them (the
session's does) adds them as interior snap candidates. With no legal target
in range, a leg competes with the other interior candidates and the nearest
one within the snap radius wins, so a click near a leg can snap onto it
(*saved legs*, below); with none in range the click is a free end (the
Close-zoom regression commits a free end 30 units beside the saved leg).
The one unit test that moved with the geometry is
`segments_intersect_handles_points_and_collinear_segments`.

## The session's track world

`Session::track_world()` returns the world a path is validated against
(`SessionTrackWorld`). A host drafting paths passes the same value to the
client core.

| Part | Source | Rule |
|---|---|---|
| map bounds | the world's terrain grid | a point is on the map if `0 ≤ x / 92 < cols − 1` and `0 ≤ z / 92 < rows − 1` (decoded spacing: `x / 92` is the fractional column, `z / 92` the fractional row, [cities evidence](gmp-cities-v1.md#position-on-the-terrain-grid)) |
| height | the terrain grid | the decoded sampler: each cell splits along the diagonal from corner `(row, col)` to `(row + 1, col + 1)`, and the height is the plane through the triangle's three corners |
| water | the terrain grid | the design's declared point rule: water if any corner of the triangle under the point is 0 or NaN (the terrain PNG's water rule); a point off the grid counts as water |
| chain ends and interior pieces | the saved graph's path | the path's pieces in travel order, chain 0; the first and last are chain ends, the rest interior. A session that runs a saved route (part of the chain, from one station's piece to another's) still takes these from the whole graph's path, not from the train's itinerary. A piece's world point is its anchor `(+12, +16)`, which the path keeps as its first two values, read as world `(x, z)` (design section 2, item 7) |
| saved legs | the saved graph's path | the straight segment between each pair of consecutive pieces (`TrackWorld::saved_legs`), declared: the pieces' own curves are not modelled. A point on a leg is an interior contact on the leg's nearer piece, the first at equal distance, in `Network::snap_candidates`: one rule for the client core's snap and the session's orders (owner decision on PR #165, round 3) |
| footprints, station connection points | `TrackSite`, a declared boot input | empty by default; set with `Session::with_track_site` before any order. A session booted from a save gets its footprints from the save's building markers (*The site of a save session*, below); station connection points stay empty |

### The site of a save session

`engine::site::site_from_save` (#206) reads the save's building markers and
makes one rectangle per building, in record order, as the boot does (so a
resumed pair has the same site). Each footprint is `Provenance::Declared`
(and its scene item `Orientation::Declared`, `Extent::Declared`):

- **Centre and heading** are the marker's position `(x, z)` and its Y
  rotation, decoded; heading's meaning is not corroborated (C1), so the
  orientation is labelled `declared`. Local X is `(cos h, -sin h)`, local Z
  that turned a quarter turn, as the scene draws it.
- **Extent** is the type's own footprint grid at a declared scale (owner's
  decision, 2026-12-09; gap G3: the scale is not decoded). Each `.bty` grid
  (`Data/BuildingTypes`, read by `engine::site::Extents::load`; a type is
  known by the third name in its header, the one markers carry) gives the
  rectangle about its centre that holds every obstacle sample (values 1 to 3;
  the lane, 4, is not an obstacle), at `SAMPLE_UNITS = 92 / 48` world units
  per sample (a 48-sample tile is one terrain cell). The scale and the
  rectangle's centring are design choices, in one place (`engine::site`),
  and the footprint stays `declared`. A house is about 38 × 31 units, a coal
  mine 65 × 104, a church 73 × 46; 25 types exceed 92 half units (the
  port, 274 × 213, is the largest: its grid fills nearly the whole 288-sample
  square). A type with no grid (the 8 ruler and smoke types), or a name two
  records share, or a boot where `Data/BuildingTypes` does not read, falls
  back to the older per-family table:

  | family | type names | half extents (X, Z) |
  |---|---|---|
  | house | any name containing `House` | 46 × 46 |
  | works | every other building | 92 × 92 |

  Extents are rectangles, so the heading turns the polygon.
- **Left out:** the station buildings (a type name containing `Station`) and
  the service buildings (`ServiceTower`, `Maintenance`). A path joins a
  station's track, whose connection points are not decoded (G2, G8), so a
  footprint there would refuse the extension from the station itself; the
  service buildings stand on the track (the fixture's `ServiceTower` lies on
  a saved piece). The install-backed test checks that no saved chain piece
  lies inside a footprint.
- The saved type names end in a NUL; the footprint's `building_type`, and so
  a refusal's, is the name without it.

The site is not part of the digest (see *session-digest-v1*): two sessions
that differ only in the table share a digest. A pair is therefore bound to
the table it was played under (the grid extents of 2026-12-09 replaced the
square table, so a pair logged before that date, replayed now, can refuse an
order it accepted, or the reverse): an order accepted by one table can be refused
when the pair is replayed under another, as `CheckpointCorrupt` or
`LogMismatch`. Pairs played before #206 had an empty site; none is in the
repository.

`TERRAIN_CELL_UNITS` (92) is now the engine's constant, and the client
view's `CELL_WORLD_UNITS` is defined from it.

## `SessionOrder::BuildTrackPath`

`Session::apply` checks the order with `Network::check_order` against the
session's track world, and records it in the session's network, or refuses
it with `Refusal::Track(reason)` and changes nothing.

The order's ends are first given the ends the client core would have given
them; the new refusal `JoinMismatch {end}` names an end that no client
draft could have:

- **A join** must name the target the client core snaps to there: the
  first legal target, in `Network::snap_candidates` order (the site's
  station points, then the chain's pieces, then live committed ends), whose
  point is **exactly** the path's end. Where two targets share a point the
  client core always takes the first, so a join naming another is one no
  client draft makes. One exception: at the start, the last committed
  path's live end, which the client core takes as the next start after a
  commit without snapping. Joins have no tolerance. The client core puts a
  joined end on its target, and the order text round-trips coordinates
  exactly; with a tolerance the rules would be checked at one point and the
  join made at another. A join that names, at its exact point, a chain end
  the network has since extended, a committed end a later path continued
  from, or an interior piece is that interior contact. Any other join is
  `JoinMismatch`: an unknown station or piece, an attached station (whose
  points the client core no longer offers), a target that is not the first
  at its point, or an end away from its target.
- **A free end** within `CONTACT_TOLERANCE` (10⁻⁶ units) of a legal target
  is `JoinMismatch`: the client core would have joined it. Within that
  distance of existing track (an interior piece, an extended chain end, a
  continued committed end, any point between a committed path's ends, or
  any point on a saved leg) it is that interior contact, the nearest one.
  Otherwise it is free. Both lists are `Network::snap_candidates`, the
  client core's snap candidates too.
- **The guarantee is world-space.** A replayed order is validated as world
  coordinates, without the click that made it, and the engine cannot
  reproduce the client's pixel snap radius. Every order the client core
  drafts at its four zoom levels is judged as the client judged it: its
  free ends lie farther than the snap radius from every candidate, so
  farther than `CONTACT_TOLERANCE`, and its joins are the snap's own. The
  converse is narrower: an order whose free end lies near track but not on
  it (one unit beside a path, say) is free in the session, though a click
  there would have snapped. A caller driving `TrackTool` at a scale far
  below the four levels (10⁻⁸ units per pixel) can draft a free end within
  `CONTACT_TOLERANCE` of a target, which the session refuses as
  `JoinMismatch`.
- **Bends are checked for geometry only.** The join and junction rules
  apply at the path's two ends; design section 4 defines the junction
  refusal on ends. An intermediate vertex that no click could have placed,
  such as a bend on a saved leg, is checked only by the geometric rules. On
  the 60-unit chain, `[[1552, 1000], [1090, 2000], [900, 2500]]` with its
  first end joined to station 1's point bends on the leg between pieces 1
  and 2. The bend is judged on geometry alone; the ends are still checked
  (without the station join, the first end is `JoinMismatch`). This
  is a limit of the world-space check, not a refusal the design asks for.
- **Then the whole path** is validated as a draft with those ends, with the
  rules in the design's table order (first failing rule wins), as the client
  core validates a commit: the geometric rules, then `Unconnected`, then
  `JunctionUnsupported` for an interior end, then `LoopUnsupported`.
  `JoinMismatch` comes before all of them.
- **Trains** run on built paths after an `AssignSchedule`, and an accepted
  path clears the player's schedule (since #167,
  [dispatch-orders-v1.md](dispatch-orders-v1.md)).

The order's canonical text, hashed with the other order lines
([session-digest-v1.md](session-digest-v1.md)), is

```text
build-track-path <n> <x₁> <z₁> … <xₙ> <zₙ> <start join> <end join>
```

with coordinates in Rust's shortest round-trip form (exact: two paths that
differ at all differ in the text) and joins as `free`,
`chain-end:<piece>:<chain>`, `station:<station>:<point>` or
`committed:<path>:<end>`.

The session version stays 3 (owner decision on PR #165, recorded on
#164): a session without a track order has exactly the same text, so
existing checkpoints and goldens stand.

`Session::replay` applies each order through `Session::apply`, so a
replayed log re-validates every path at its tick. The site is a boot input
like the save: a replay must boot with the same site.

## Checks

`crates/engine/tests/track_orders.rs`, fixture-free, on a 40 × 40 land grid
with a water strip, a steep slope, a saved chain of four pieces, two
unattached stations, a house and a depot footprint:

- `the_synthetic_path_between_the_stations_is_applied`: the design's path
  `A₁ → V → B₀` is applied, recorded in the network and in the order line.
- `each_refusal_reason_changes_nothing`: `OutsideMap`, `InWater`,
  `CrossesFootprint`, `TooSteep`, `TooSharp`, `TooShort`, `SelfOverlap`,
  `Unconnected`, `JunctionUnsupported` (a join naming an interior piece,
  the other end joined), the rule order for that join (`Unconnected` with
  the other end free, `OutsideMap` before either), and `JoinMismatch` (an
  end away from its station point; an unknown station; a free end on a
  station point), each through `Session::apply`, with the session text and
  the network unchanged. `a_path_longer_than_the_bound_is_refused` gives `TooLong` on a
  grid wide enough for it.
- `topology_is_the_sessions_network`: after an extension, its chain end is
  `JunctionUnsupported`, joining the extension's end to the chain's other
  end is `LoopUnsupported`, a free end exactly on the extension's midpoint
  is `JunctionUnsupported` on that path, and a station a path attached is
  `JoinMismatch`.
- `a_free_end_on_a_saved_leg_is_on_the_chain`: a free end between pieces 1
  and 2 is `JunctionUnsupported` on piece 1, through `apply` and through
  replay; ten units beside the chain it is free.
- `coincident_targets_resolve_as_the_client_snaps`: with station 0's east
  point and station 1's west point at one point, a path from station 0
  joining station 1 there is `JoinMismatch`, joining station 0 is
  `LoopUnsupported`, and after a path into station 0 the continuation from
  its end is applied although station 1's point comes first there.
- `a_join_is_exact`: an end 5 × 10⁻⁷ units from a station point on water,
  just on land, is `JoinMismatch`; the end exactly on the point is
  `InWater`.
- `a_saved_route_session_builds_against_the_saved_graph` (install-backed,
  self-skips without `RT3_HOME` and `RT3_TRACK_SAVE`): on the private
  fixture, a saved-route session runs a 57-piece itinerary, and its track
  world offers the saved graph's 61 pieces with the graph's two ends.
- `the_crossing_check_uses_the_turned_footprint` (design section 9): with
  the depot turned 30°, a path that the unrotated rectangle would clear but
  the turned polygon does not is `CrossesFootprint`, and the mirror case is
  applied; with the depot at 0° the two outcomes swap.
- `the_digest_covers_the_path_and_replay_revalidates_it` (design section 5):
  two sessions at the same tick that differ only in one accepted path, in
  one of its points, or in a point's next representable value have
  different digests (the order line itself, with its joins, is pinned by
  the first test); replay
  of the log reproduces the session; a log that drops the order replays to
  another digest, and one that alters it to cross the house is refused at
  its tick.
- `the_site_is_set_before_any_order`.
- Unit test `the_terrain_rules_follow_the_decoded_sampler`: map bounds,
  water on the triangle with the water corner (zero, then NaN) and not on
  the other, and the sampler's heights.

`crates/client-core/tests/session_orders.rs`: the client core, drafting
against `Session::track_world()`, produces the design's path and a chain
extension from the session's own chain end, and the session applies both;
a straight path through the house is refused by the core and by the session
with the same refusal. At Close zoom a click between saved pieces is
refused alike by both (the core snaps to the nearer piece, the session finds
it on the leg); with two stations' points at one point the core's loop
refusal is the session's, the session refuses the other station's join, and
it applies the core's next path, which starts on the continuation. With
the saved pieces 60 units apart (a leg longer than twice the Close snap
radius of 23 units), a click on the leg's midpoint, 30 units from both
pieces, is refused by the core and the session alike on piece 1. A click
one unit beside the midpoint is refused by the core on piece 1, within its
snap radius, while the session takes the same coordinate as a free end. A
path ending 30 units beside the leg is committed by the core and applied by
the session.

Mutations checked to fail a test: applying without validation, a join
accepted at any point, a join accepted within 10⁻⁶ units, water from one
corner only, NaN not counted as water, joins left out of the canonical
text, coordinates rounded to three decimals, the sampler's other diagonal,
the saved route's itinerary taken as the chain, a free end on track left
free, a free end on a target left free, an interior join refused before
the rules that precede it, no saved legs (in the session's world, and in
the shared snap candidates), any coincident target accepted, and the
continuation refused, and (client core) the leg candidates restricted to
`CONTACT_TOLERANCE`.

## Not in this slice

`BuyTrain` (the fourth slice, [buy-orders-v1.md](buy-orders-v1.md)) and one graph for snapping and movement (dispatch on built track
is the second slice, [dispatch-orders-v1.md](dispatch-orders-v1.md)), undo (`RemoveLastBuild`, `TrainOnTrack`;
the third slice, [undo-orders-v1.md](undo-orders-v1.md)),
`NoCompany`, and footprints and station points from the save. The client core
drafts every C5 order since #178 ([client-core-v1.md](client-core-v1.md)),
and the CLI's session log holds them since #181 (`sim session order`,
[session-checkpoint-v1.md](session-checkpoint-v1.md)).
