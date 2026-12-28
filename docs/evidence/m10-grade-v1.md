# No grade refusal, and a route across *Go West!* (v1)

Claim level: the **basis** is read from the original's strings and measured
on its own track ([track-refusals-v1.md](track-refusals-v1.md),
[track-limits-corpus-v1.md](track-limits-corpus-v1.md)); the **removal** is
the milestone's recommended default of an owner decision that is still
pending ([milestones.md](../milestones.md), M10 decisions table); the
**route search** is declared. Established 2026-12-17, milestone 10 claim C6,
issue [#283](https://github.com/diegoami/rt3engine/issues/283). Implemented
in `crates/engine/src/track.rs` and `crates/engine/src/route.rs`; checked by
`engine/tests/track_orders.rs`, `engine/tests/route.rs`,
`client-core/tests/track_tool.rs` and the install-backed
`rt3ctl/tests/route_go_west.rs`.

## What changed

- `Refusal::TooSteep` is gone. A draft and a `BuildTrackPath` are never
  refused for their grade. The other refusals and their order are unchanged:
  `OutsideMap`, `InWater`, `CrossesFootprint`, `TooSharp`, `TooShort`,
  `TooLong`, `SelfOverlap`, `Unconnected`, `JunctionUnsupported`,
  `LoopUnsupported`, `JoinMismatch`.
- The grade is still measured (`steepest_grade`: heights sampled at most 30
  units apart along each segment), shown as a percentage (the window title's
  *draft grade*) and banded: green up to 2 %, yellow up to 5 %, red above
  `RED_GRADE` (since 2026-12-28 up to 3 % and 6 %, as the original shows grades) (formerly `MAX_GRADE`, a refusal threshold). The path is drawn
  in its bands in 2D and 3D.
- The wording table of the client no longer has `TooSteep`.

**Player-visible consequence (gap G8).** Steep track can be built anywhere
the other rules allow. Trains do not slow on a grade, and track costs
nothing (declared in this release); the original colours steep track red,
charges for it and slows trains on it
([track-refusals-v1.md](track-refusals-v1.md)).

## The declared route search

`engine::route::find_route(world, from, to)` is an A* search on a lattice
of one terrain cell (92 units) in the eight compass directions, so every turn
is 0 or 45 degrees. Every vertex and the midpoint of every segment is on the
map and out of water, and no segment crosses a footprint; a segment costs its
length times `1 + 20 × grade`. It is a planning aid: it plays no part in any
order, and the session judges the path it returns as it judges any other.

The corners of what it finds are rounded (`curve::round`), each bend checked by
itself. The session asks a path for buildings at some places alone, and those lie
elsewhere in the whole line than in one bend, so a bend could run over a house and
the line be refused. Since 2026-12-28, where every way would be refused and one of
them for a building, its bends are made again with no ground of a building under them
(`round_strictly`). A line that could be laid before comes out as it did.

## The route command

`rt3ctl sim session route --checkpoint C --log L --from N --to M` lays the
route for a player who does not want to click a hundred vertices: it
resumes the pair, takes the N-th and the M-th station built (numbered from 1
in the order they were built), searches from the nearest pair of their free
connection points, and commits the result as one `BuildTrackPath` order at
the pair's current tick, joined to both stations. It is the order any other
client could have made, so it is judged, logged, replayed and resumed as one.
It is refused, writing nothing, when there is no such station, when a station
already has track at a connection point (a station is on one chain end), or
when the search finds no route. Close the window first: the window holds the
pair's locks. `playthrough_go_west.rs` lays the *Go West!* route with it.

## *Go West!*

From a station serving Boston to one serving Buffalo (stations built by
`BuildStation` on the first legal point around each city's marker), 2026-12-17:

| What | Value |
|---|---|
| straight distance | 31,155 world units |
| route | 119 vertices, 46,762 units (1.5 times the straight line), found in about 1.4 s in a debug build |
| steepest segment | 73.9 % |
| segments above 20 % | eight (21.1, 23.2, 24.8, 27.7, 35.8, 40.0, 63.9 and 73.9 %), all above the 5 % the refusal allowed |
| session | the pair takes the path (`BuildTrackPath` between the two stations' connection points) and both stations are on one chain |

The search weighs grade, and raising the weight (100, 400) lengthens the
route to 48,377 and 49,494 units and leaves the steepest segment at 73.9 %:
the ranges between Boston and Buffalo have no gentler crossing on this
lattice. With the refusal, *Go West!* could not be completed; without it a
connected path exists. This matches the 2026-12-16 probe (no route below
about 20 %).

## Open

- Whether the original's track tool refuses silently for grade in a case this
  does not cover (an oracle session would settle it).
- The original's cost and speed on a grade (gap G8).
- The owner's decision on removing the refusal, which the work follows by
  default.
