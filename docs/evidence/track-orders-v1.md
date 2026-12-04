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
`Network` for its commits. The client core's tests are unchanged
([client-core-v1.md](client-core-v1.md)), so its behaviour is the same.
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
| chain ends and interior pieces | the saved path | the path's pieces in travel order, chain 0; the first and last are chain ends, the rest interior. A piece's world point is its anchor `(+12, +16)`, which the path keeps as its first two values, read as world `(x, z)` (design section 2, item 7) |
| footprints, station connection points | `TrackSite`, a declared boot input | empty by default; set with `Session::with_track_site` before any order. Deriving them from the save's building markers, with C1's orientation or the `declared` tag and a declared extent, is a later C5 slice |

`TERRAIN_CELL_UNITS` (92) is now the engine's constant, and the client
view's `CELL_WORLD_UNITS` is defined from it.

## `SessionOrder::BuildTrackPath`

`Session::apply` checks the order with `Network::check_order` against the
session's track world, and records it in the session's network, or refuses
it with `Refusal::Track(reason)` and changes nothing.

- **Joins.** Each join must be one the network offers now, at the path's
  end point to within `JOIN_TOLERANCE` (10⁻⁶ units). The client core puts
  the end exactly on the target; the tolerance only absorbs a decimal round
  trip through a log. A join that names a chain end the network has since
  extended, a committed end a later path continued from, or an interior
  piece is `JunctionUnsupported`, as the client core names it. Any other
  join is the new `JoinMismatch {end}`: an unknown station or piece, an
  attached station (whose points the client core no longer offers), or an
  end point away from its target. The client core never drafts one; a log
  can hold one.
- **Free ends** are free. Only joins make topology: the engine does not
  check that a free end lies away from existing track, because how near
  counts as snapping is a pixel radius in the client.
- **Then the whole path** is validated as a draft with those ends, with the
  rules in the design's table order (first failing rule wins), as the client
  core validates a commit.
- **Trains** do not run on built paths yet, and building does not yet clear
  the running schedule: both belong to the dispatch slice.

The order's canonical text, hashed with the other order lines
([session-digest-v1.md](session-digest-v1.md)), is

```text
build-track-path <n> <x₁> <z₁> … <xₙ> <zₙ> <start join> <end join>
```

with coordinates in Rust's shortest round-trip form (exact: two paths that
differ at all differ in the text) and joins as `free`,
`chain-end:<piece>:<chain>`, `station:<station>:<point>` or
`committed:<path>:<end>`.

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
  `Unconnected`, `JunctionUnsupported` (a join naming an interior piece) and
  `JoinMismatch` (an end away from its station point; an unknown station),
  each through `Session::apply`, with the session text and the network
  unchanged. `a_path_longer_than_the_bound_is_refused` gives `TooLong` on a
  grid wide enough for it.
- `topology_is_the_sessions_network`: after an extension, its chain end is
  `JunctionUnsupported`, joining the extension's end to the chain's other
  end is `LoopUnsupported`, and a station a path attached is `JoinMismatch`.
- `the_crossing_check_uses_the_turned_footprint` (design section 9): with
  the depot turned 30°, a path that the unrotated rectangle would clear but
  the turned polygon does not is `CrossesFootprint`, and the mirror case is
  applied; with the depot at 0° the two outcomes swap.
- `the_digest_covers_the_path_and_replay_revalidates_it` (design section 5):
  two sessions at the same tick that differ only in one accepted path, in
  one of its points, or in one of its joins have different digests; replay
  of the log reproduces the session; a log that drops the order replays to
  another digest, and one that alters it to cross the house is refused at
  its tick.
- `the_site_is_set_before_any_order`.
- Unit test `the_terrain_rules_follow_the_decoded_sampler`: map bounds,
  water on the triangle with the water corner and not on the other, and the
  sampler's heights.

`crates/client-core/tests/session_orders.rs`: the client core, drafting
against `Session::track_world()`, produces the design's path and a chain
extension from the session's own chain end, and the session applies both;
a straight path through the house is refused by the core and by the session
with the same refusal.

Mutations checked to fail a test: applying without validation, a join
accepted at any point, water from one corner only, joins left out of the
canonical text, and the sampler's other diagonal.

## Not in this slice

Trains on built track (`BuyTrain`, `AssignSchedule {train, stops,
dwell_ticks}`, the dispatch refusals, build clearing the schedule, one graph
for snapping and movement), undo (`RemoveLastBuild`, `TrainOnTrack`),
`NoCompany`, footprints and station points from the save, and CLI and client
wiring. The CLI's session log reads and writes only `set-horizon`.
