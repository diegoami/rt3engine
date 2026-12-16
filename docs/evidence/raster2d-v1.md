# Scene, `raster2d` and the C4 synthetic scenario, version 1

Milestone 9 claim C4 ([milestones](../milestones.md)), first slice
([#186](https://github.com/diegoami/rt3engine/issues/186)). Design: sections 1
(*Layers*) and 2 (*Zoom levels*, *How orientation is drawn*) of
[m9-client-ui.md](../m9-client-ui.md), and the C4 rows of its section 9.
Everything here is declared engine and client behaviour: the scenario is
synthetic, and no value in it or in this document is read from an original
file. No rendering is claimed to match the original.

## The pieces

- **`client_core::scene`**: the presentation-free `Scene`. A builder turns a
  `SceneInput` (the world-model view) into a scene of **fixed-point
  integer** world coordinates (1/16 unit; heights 1/16 height unit). Each
  element carries its provenance:
  - **terrain**: vertex heights and water flags;
  - **saved-track quads**: measured corner quads;
  - **player track**: declared style;
  - **footprints**: a kind (`station` or `building`, for the zoom table),
    orientation `declared` or `corroborated`, and extent `declared` or
    `decoded`, tagged separately (design section 2, items 2 and 4);
  - **trains**: declared placement.

  The items are in painter order. The builder clamps world coordinates to
  ±10⁷ units and heights to ±10⁶ before the conversion (NaN becomes 0), so
  whatever a `SceneInput` holds, the integer scene stays far inside the
  renderer's range.
- **`raster2d`** (new crate): draws a `Scene` into an RGBA `Frame` with
  integer arithmetic only, hashes the frame (`frame_hash`) and writes a PNG
  for viewing (`png`). A `Camera` is made only by `Camera::new`, which
  refuses a zoom outside 1, 2, 8, 32 and 64 px per cell — and, since
  2026-12-16 (milestone 10 C1), 128 and 256, which it draws as it draws 64
  ([raster3d-v1](raster3d-v1.md)) — and a
  side of 0 or above 4096 pixels.
- **The scenario format** (`client_core::scenario`): a declared text format.
  The committed file
  [`crates/raster2d/scenarios/c4-synthetic.txt`](../../crates/raster2d/scenarios/c4-synthetic.txt)
  holds C4's scenario.

The input comes from a scenario (slice 1) or from a session (slice 2, #189:
the save's terrain, saved track, player track, and trains placed by the
#149 pose contract; see *The scene from a session*).

## Why the frame is the same on every platform

C4 requires the offscreen frame to be bit-identical on Linux and on the
owner's Windows host.

- **`raster2d` uses no floating point.**
  - Projection is integer multiplication and floor division to 1/16-pixel
    steps: `sx = ⌊(x − x₀)·k·16 / (92·16)⌋ + width·8`, and likewise `sy`
    with `z₀ − z`, so the view is north-up.
  - Polygons (quads, triangles, the notch) are filled by one integer
    winding rule with 128-bit edge tests, sampled at pixel centres.
  - Terrain is classified per pixel: the pixel centre's cell coordinates
    are computed exactly, as 128-bit integers over one common denominator
    (*Drawing rules*, *Terrain*).
  - Lines are integer lines: step `i` of `n` (the longer pixel distance)
    is `i` pixels along the major axis and `⌊(2·i·d + n) / 2n⌋` across.
    The walk visits only the steps whose major-axis coordinate is inside
    the frame (at most the frame's width or height), and a pixel off the
    frame on the minor axis is dropped when it is set; a dash pattern
    counts steps from the line's start, so clipping changes neither the
    pixels nor the dashes.
  - Subpixel coordinates are clamped to ±2⁴⁰ and products are 128-bit, so
    no input overflows, and the work is bounded by the frame's size. Within
    that range clipping is exact. A public `line` or `fill_triangle` given
    coordinates beyond it has each coordinate saturated separately first,
    which can move the geometry (a far-off line can come to cross the
    frame); the scene never produces such coordinates (±10⁷ world units at
    64 px per cell is under 2³⁰ subpixels).
  - Shading and patterns are integer expressions of pixel coordinates and
    fixed-point heights.
- **The builder's floating-point steps are IEEE basic operations**:
  `+ − × ÷`, `sqrt`, `floor`, `round` and `%`. These are correctly rounded
  and give the same bits on any IEEE platform. Rust does not fuse a
  multiply and an add unless asked.
- **Headings** need a sine and a cosine, which the platform's maths library
  may round differently. The builder uses its own `scene::sin_cos` instead:
  - reduction by whole quarter turns, then Taylor polynomials (odd terms to
    x¹⁷, even to x¹⁸) on `[−π/4, π/4]`, in Horner form, from basic
    operations only;
  - it agrees with known values to 10⁻¹⁵ and with the platform's functions
    to 2·10⁻¹⁵ over a turn either way;
  - the design's single conversion `local_x_axis(h) = (cos h, −sin h)` uses
    it (design section 2, item 1), after reducing `h` modulo the `f64` 2π
    (`rem_euclid`, from basic operations), and a non-finite heading gives
    `(1, 0)`;
  - **accurate domain:** the `f64` 2π is about 2.4·10⁻¹⁶ short of 2π, so the
    reduced angle drifts by about that much per turn. Within the format's
    ±64 rad the axis is within 5·10⁻¹⁵ of `(cos h, −sin h)` (tested in
    0.001 rad steps). Beyond that, `local_x_axis` stays deterministic and
    unit length, but its angle loses accuracy with `|h|` and means nothing
    at 10²⁰.
- **Coordinates are rounded to fixed point once**, in the builder. From
  there on, everything is integer.

The offscreen command is `rt3ctl render` (slice 3, below). The Windows
comparison is the owner's run, whose steps and empty result slots are in
[`m9-windows-run.md`](m9-windows-run.md); it is not claimed until the owner
fills them.

## The scenario format, version 1

UTF-8 text. The first line is exactly `rt3-scenario 1`, with nothing after
it. Blank lines and lines starting with `#` are ignored. Every other line is
a keyword and its values, separated by spaces (U+0020) or tabs (U+0009)
only: any other character, a form feed included, is part of a word. Lines
end with LF or CRLF. Numbers are decimal and must be finite.

**Limits** (declared): coordinates within ±10⁷ world units, heights within
±10⁶, headings within ±64 radians, at most 64 vehicles a train, terrain of 2
to 1024 vertices a side, frames of 1 to 4096 pixels a side. A slot, path or
train id appears at most once for its kind. Whatever the parser accepts can
be built and drawn.

| Line | Values | Meaning |
|---|---|---|
| `view` | `cx cz k width height` | the frame's centre in world units, the zoom `k` in pixels per terrain cell (1, 2, 8, 32 or 64) and the frame's size in pixels; exactly once |
| `terrain` | `rows cols` | a heightfield of `rows × cols` vertices, followed at once by `rows` `heights` lines; at most once |
| `heights` | `cols` numbers | one row of vertex heights, from row 0 (world `z = 0`, south) northwards; vertex `(r, c)` is at world `(c·92, r·92)`; a height of `0` is water |
| `saved-piece` | `slot` and four corners `x z` | a saved piece's corner quad: a convex quadrilateral, its corners in order around it (either way), no three on a line |
| `player-path` | `path` and at least two points `x z` | a path the player laid |
| `footprint` | `slot kind heading cx cz hx hz orientation extent` | a rectangle of half extents `hx`, `hz` (above 0) along its local X and Z axes, turned by `heading` radians; `kind` is `station` or `building`, `orientation` `declared` or `corroborated`, `extent` `declared` or `decoded` |
| `train` | `id vehicles fraction` and at least two points `x z` | a train whose head is at `fraction` (0 to 1) of its centre line's length, with `vehicles` vehicles behind it, the locomotive first |

A malformed scenario is refused by name, with the line it is found at;
`NotAScenario` is always about line 1, and `NoView` about the whole file, so
neither carries a line:

- `NotAScenario`: another first line or version, or anything after the
  version;
- `UnknownLine`: an unknown keyword;
- `WrongCount`: the wrong number of values;
- `BadValue`: a value that is not what its field needs or outside its
  limit, such as a non-finite number, a zoom not in the list, a fraction
  past 1 or an unknown tag;
- `Repeated`: a second `view` or `terrain`;
- `DuplicateId`: a slot, path or train id given twice for its kind;
- `NotConvex`: a saved piece whose corners are concave, crossed or
  degenerate;
- `TerrainRows`: `heights` rows missing, extra or before `terrain`, with the
  line where it is found and the rows expected and found;
- `NoView`.

## Drawing rules (declared)

- **Painter order** (design section 2, item 8): terrain, water, track,
  footprints, trains. Labels and overlays come in later slices. Within a
  kind, items are ordered by their anchor's world `z` descending, then its
  `x`, then the slot, path or train id (a saved piece before a player path
  with the same id), then by the whole item. This is a total order, so the
  frame does not depend on the input's order. The anchor is a saved piece's
  northmost corner (the westmost of those), so it does not depend on which
  corner is listed first; a path's first point; a footprint's centre; and a
  train's head.
- **Zoom table** (design section 2, *Zoom levels*). Shaded terrain and water
  are drawn at every zoom.
  - **Z0** (1 or 2 px per cell): the player's track as lines (each path's
    centre line), and nothing else: no saved pieces, footprints or trains.
  - **Z1** (8): track quads, saved pieces and player bands; a 5-pixel white marker at each station's
    centre, and no other building; each train as a 3-pixel dot at its head.
  - **Z2** (32): oriented footprints of every building in their provenance
    styles, and trains as consists.
  - **Z3** (64): Z2, plus a one-pixel outline on each saved piece's
    boundary, and two 3 × 3-pixel provenance badges either side of each
    footprint's centre pixel: orientation on the left, extent on the right,
    green when corroborated or decoded, grey when declared. A badge is
    painted only on pixels the footprint's own fill covers, so it never
    leaves its footprint; a small footprint shows only part of a badge, or
    none of one.
- **Terrain.** Each cell is split along the diagonal from vertex `(r, c)` to
  `(r + 1, c + 1)`, as the decoded height sampler splits it. A triangle is
  water if any of its corners is water: height 0 (or NaN from a save), the
  rule the engine's track world uses for `InWater`. Each pixel takes the
  colour of the triangle its centre is in, by the engine's track world's
  rule (`SessionTrackWorld::cell` and `triangle`):
  - the cell is the integer part of `(x/92, z/92)`, and the point is on the
    map when that is in `[0, cols − 1) × [0, rows − 1)`; off the map, the
    background shows;
  - with fractions `u` along `x` and `v` along `z`, `u ≥ v` is the triangle
    through `(r, c + 1)`, otherwise the one through `(r + 1, c)`.

  For a sample at subpixel `s` (16 per pixel), the world position is
  `x₀ + (s − width·16/2)·92/(k·16)`, so its cell coordinate is a ratio of integers over the common
  denominator `92·16·k·16`. Cell and fractions are computed exactly from that
  ratio, so no rounding moves a sample across an edge or a diagonal, at any
  pan. This is the exact form of the engine's rule: the engine divides in
  `f64`, so exactly on an edge its rounding could decide otherwise, and the
  frame follows the exact rule. Land triangles are shaded by their rise along
  `x` and `z`, brighter when they face north-west: level
  `clamp(176 + (gx − gz)/2, 80, 255)` over 176 of the land colour.
- **Fills.** Every quad (saved pieces, player bands, footprints and their
  badges, vehicles) and every triangle (the notch) is filled by
  `fill_polygon` (`fill_quad` and `fill_triangle` are its fixed-size forms)
  under the **nonzero winding rule**, sampled at pixel centres in integers: a pixel is drawn when the
  quad's boundary winds around its centre. Coverage therefore depends only
  on the corners as a cycle (the same from any first corner and in either
  direction), and it is defined for any quad. Rounding a convex world quad
  to fixed point and subpixels can make it concave or even crossed; it is
  still drawn one way, whatever the corner order. A thin quad may cover no
  pixel centre at all.
- **Tie rule**, one for every fill (since #188: triangles had their own
  rule until then, so a triangle beside a quad could leave a sample on
  their shared edge to both or neither). A sample exactly on an edge is
  counted by the half-open crossing rule: an edge counts when the sample's
  row is in `[lower end, upper end)` of the edge and the edge is strictly
  to the sample's right. Of two adjacent polygons, whatever their kinds,
  exactly one draws a sample in the interior of their common edge. A
  sample exactly on a shared corner (an edge's excluded end) may be drawn
  by neither. The rule is the polygon fills'; terrain is classified per
  pixel by its own rule (*Terrain*).
- **Saved track**: each quad filled in solid brown (from Z1).
- **Player track** (declared style, design section 2, item 6): a hatched
  band 12 units wide under a one-pixel centre line.
- **Footprints**: the rectangle's corners are `centre ± hx·X ± hz·Z`, with
  `X = local_x_axis(heading)` and `Z` the quarter turn of `X`, so heading 0
  is axis-aligned.
  - **Extent:** `decoded` fills the rectangle solid; `declared` fills it with
    a diagonal hatch.
  - **Orientation:** `corroborated` draws a solid two-pixel outline and a
    notch on the front: a triangle on the local +X edge pointing out, as
    deep as the shorter half extent. `declared` draws a dashed one-pixel
    outline with no notch (design section 2, item 3), so an unknown front
    cannot show as a wrong-facing building.
  - **The front is local +X** until C1 fixes it.
- **Trains** (declared placement): vehicles 24 units long, 4 apart and 10
  wide. The head is at `fraction` of the centre line's length, and each
  vehicle is the band 10 units wide along the centre line between its
  back and front points: one quad per straight stretch it covers, so a
  vehicle across a bend follows both legs, and a locomotive at a path's
  end faces along the last leg. (Until the fix for round 1 of PR 190 a vehicle was
  the chord between its ends, which faced across a bend.) The quads of
  one vehicle meet at the bend's vertex, leaving a small wedge on the
  bend's outer side. A car that would start before the line is not drawn; the
  locomotive is shortened to start at the line's start instead, so a train
  is never invisible. When the locomotive covers no pixel of the frame (no
  locomotive at the line's start itself, or one too short or thin to reach
  a pixel centre), Z2 and Z3 draw the head as Z1's 3-pixel dot. The
  locomotive is blue and the cars are yellow.
- **Fallback badge** (Z2 and Z3): a train whose head's leg fell back to
  the straight segment between centres (see *The scene from a session*)
  carries a 5 × 5 badge centred 5 pixels above its head. Its glyph and
  its colour both name the reason, since colour is never the only channel
  (design section 7): a hollow square in magenta (`216, 72, 200`) for
  `NoSharedEdge`, a diagonal cross in orange (`240, 112, 32`) for
  `NotConvex`, a plus in cyan (`40, 208, 224`) for `AnchorOutside`
  (`fallback_glyph`, `palette::fallback`). The glyph sits on a 7 × 7
  black backing (`BADGE_BACKING`), so it is read against black, not
  against the terrain or track under it. Its contrast is therefore the
  same everywhere and at least the design's 4.5:1 (WCAG 2): 5.7:1 for
  magenta, 7.0:1 for orange and 11.2:1 for cyan. Drawn straight over land,
  the glyphs measured 1.06:1 to 2.09:1 (round 4 of PR 190). A scenario's
  trains carry no badge.

## Grade bands (#227)

A player path (the Track tool's draft and the laid paths of a session) carries
the steepest grade of each segment (`PlayerPathInput::grades`, measured by
`engine::track::steepest_grade` against the session's terrain). The scene
keeps the declared band of each segment (`engine::track::grade_band`: green up
to `EASY_GRADE` 0.02, yellow up to `MAX_GRADE` 0.05, red above), and the
rasteriser draws the segment's band and centre line in that band's colour
(`palette::GRADE_GREEN`, `GRADE_YELLOW`, `GRADE_RED`) with a hatch that widens
with the band (2, 4, 6 of 6 pixels), so colour is not the only channel. The
window title adds the number: `draft grade 4.0% (Yellow)`
(`SessionHost::status`). A path with no grades (the scenario file has none)
keeps the one declared player style, so the golden hash is unchanged. Checks:
`crates/raster2d/tests/grade_bands.rs` (the colour changes across 0.02 and
0.05, on both sides of each; the hatch widens; no grades, no band colour) and
`the_draft_shows_its_grade_band_and_percentage` (`rt3play/tests/session_host.rs`).

## Saved stations (#230)

A session from a save draws the save's station buildings (type names
containing `Station`) as `Station` footprints: `engine::site::station_marks`
reads them from the building markers (position, heading, extent from the
type's grid, as the other buildings), `rt3ctl`'s `SessionStore::open` carries
them in `Opened::stations`, and `SavedTrack::with_stations` hands them to
`scene_input`. The track site uses the same declared station rectangles to
refuse new track that crosses them (#253). The renderer shows a marker at
Region zoom and the footprint at Close zoom.
The checks are `a_saved_station_is_drawn_once_and_blocks_crossing`
(`rt3play/tests/session_host.rs`), `the_saves_station_buildings_have_matching_site_footprints`
(`engine::site`, install-backed), and the station count in
`the_booted_session_keeps_track_out_of_the_saves_buildings`
(`rt3play/tests/session_pair.rs`, install-backed).

## The frame hash

`frame_hash` is SHA-256 over the header `raster2d-frame 1 <width> <height>\n`
followed by the frame's RGBA bytes, row-major from the top-left. The PNG
(`png`, stored deflate blocks, no dependency) is a viewing aid; the gates
hash the frame, not the file.

The committed scenario is drawn at its `view`: Z2 (32 px per cell), 256 × 192
pixels. It holds:

- a 6 × 8 heightfield whose south-west corner is water;
- four saved pieces;
- a player path continuing them;
- a house (`building`) at heading 0 (declared orientation and extent);
- a station at heading 0.6 rad, not a multiple of 90° (corroborated
  orientation, declared extent);
- a three-vehicle train on the player path.

**Golden hash: `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`**
(Linux, x86_64). The frame was inspected before the hash was pinned, and so
were the same scenario's frames at 2, 8 and 64 px per cell. Each element is
where the scenario puts it, in the style its tags and the zoom give it.
Re-pinned in PR 190 (the fix for round 1, `80aff41`; accepted by the owner
after round 2) after a three-pixel change (*The scene from a session*).

## Checks

`crates/raster2d/tests/c4_synthetic.rs` needs no private fixture and cannot
skip. The scenario is compiled into the test.

- `the_committed_scenario_has_the_golden_hash`. With `RT3_C4_PNG` set, it
  also writes the frame as a PNG there.
- `each_element_and_tag_changes_the_hash`: each of these changes in turn
  changes the hash:
  - moving the rotated footprint, moving the unrotated one, or turning the
    rotated one;
  - moving the player track, or a saved piece;
  - moving the train;
  - retagging a footprint's orientation, so a renderer that drops the tag
    fails;
  - retagging a footprint's extent;
  - raising a terrain vertex.
- `the_items_order_does_not_change_the_frame`: the footprints and saved
  pieces given in reverse order draw the same frame.
- The zoom table, on the same scenario at other zooms:
  - `z1_draws_stations_as_markers_and_no_other_building`: at 8 px per cell,
    removing the house leaves the hash, removing the station changes it;
    the train is a dot, with no car drawn;
  - `z0_draws_terrain_and_the_players_track_lines_only`: at 1 and 2 px per
    cell, removing the footprints, trains and saved pieces leaves the hash
    and no saved-track pixel is drawn, while removing the player's path
    changes it; at 8 px per cell, the saved pieces are drawn;
  - `z3_adds_piece_boundaries_and_badges`: badge pixels, and outline pixels
    with no footprint drawn, appear at 64 px per cell and not at 32; the
    station's green and grey badges are each present.
- `a_saved_piece_draws_the_same_from_any_first_corner`: the round 3 quad
  (convex in world units, with a corner that rounding makes reflex), the
  round 4 quad (which projection makes crossed) and a square are each
  parsed, built and drawn from all eight corner orders (each of the four
  first corners, in both directions), alone and with a player path through them, and each gives
  one frame.
- `terrain_matches_engine.rs`, `terrain_pixels_follow_the_engine_at_any_pan`:
  on a 5 × 6 heightfield with scattered water, at every zoom and at 36
  signed pans (−7 to 15 sixteenths of a unit on each axis, so samples land
  just either side of edges and diagonals), every pixel is checked
  against the engine's own `SessionTrackWorld` at its centre: background
  exactly where `inside_map` is false, water exactly where `is_water` is
  true, land otherwise. Samples exactly on a diagonal (`x mod 92 = z mod
  92`, computed exactly) are checked against the exact rule instead, the
  upper triangle's water: the test found one where the engine's `f64`
  division rounds `u` below `v`, which is the divergence the *Terrain* rule
  states. The test requires some such samples, so the case stays covered. (The engine is a dev-dependency of `raster2d`'s
  tests only.)

Unit tests:

- **`raster2d`:**
  - shared edges drawn exactly once, for both diagonals of a square and a
    four-triangle fan, with samples exactly on every edge, and for a
    triangle beside a quad on either side
    (`a_triangle_and_a_quad_share_an_edge_like_two_quads`, #188);
  - each fallback reason's badge drawn at Z2 and Z3 as its own glyph in
    its own colour, none of the others' colours, three distinct colours
    and three distinct shapes, and no badge without a fallback
    (`a_fallback_train_carries_its_reason_badge_at_z2_and_z3`);
  - a degenerate triangle draws nothing;
  - extreme coordinates: triangles across the whole `i64` range draw without
    overflow, a line a million pixels off the frame visits no step, and one
    crossing it visits only the frame's columns;
  - a clipped dashed line draws the same pixels and dashes as the unclipped
    one, shallow and steep;
  - the round 1 case: a sample exactly on the diagonal takes the upper
    triangle's colour (water);
  - the round 2 cases: pans of one sixteenth of a unit leave a sample just
    below the diagonal on land, and one just left of a cell edge in its
    cell's water;
  - badges only on their footprint's own pixels, for a large, a small
    rotated and an off-frame footprint, and on the large one each badge
    whole (9 pixels of each colour) on its side of the centre;
  - a quad with a reflex corner filled the same from any corner and either
    direction, its notch left empty;
  - 300 pseudo-random quads, crossed ones among them, filled the same from
    any corner and either direction;
  - quads sharing a vertical, a horizontal and a slanted edge through pixel
    centres drawing each pixel of the whole once;
  - a train at fractions 0, 0.0001, 0.001, 0.01, 0.05, 0.1, 0.2, 0.25 and 1
    of a 92-unit line, one vehicle, visible at Z1, Z2 and Z3;
  - `Camera::new` refusing other zooms and sizes;
  - the projection at 1, 2, 8, 32 and 64 px per cell: one cell east is `k`
    pixels right and one north is `k` up, and a step west rounds down;
  - the PNG's structure;
  - the hash covering the size and the pixels.
- **`client_core::scene`:**
  - `sin_cos` at known angles and over a sweep;
  - the axis within 5·10⁻¹⁵ of `(cos h, −sin h)` over ±64 rad in 0.001 rad
    steps;
  - headings up to ±10²⁰ reduced the same way before the axis is taken (a
    determinism check), and non-finite ones giving `(1, 0)`;
  - a positive heading turning clockwise on the screen;
  - fixed-point rounding and clamping, and `CELL_UNITS` equal to the view's
    cell size;
  - painter order whatever the input order, and ties in `z` broken by `x`,
    then id, then the whole item;
  - a malformed terrain (wrong length, one row, an overflowing size) left
    out;
  - a train's vehicles laid back from its head along a bent line;
  - a locomotive that does not fit shortened to the line's start, none at
    fraction 0, and both vehicles at fraction 1.
- **`client_core::scenario`:** a small scenario read in full (also with
  tabs), and each named refusal with its line, including each limit, a
  concave, a crossed and a degenerate saved piece, and a form feed.

`cargo tree -p client-core --edges normal` lists only `engine` and `rt3-kit`.
`cargo tree -p raster2d --edges normal` adds only `client-core` and `rt3-kit`
(its tests also use `engine`): no graphics or window crate, and no crate
outside the workspace.

Mutations checked to fail a test:

- the tie rule owning every edge (`shared_edges_are_drawn_once`);
- a declared outline drawn solid; the extent hatch dropped; flat terrain
  shading; the other diagonal for the cell split (each by the golden hash,
  and the tag and terrain ones by `each_element_and_tag_changes_the_hash`);
- the train's fraction ignored (`a_train_is_drawn_back_from_its_head`);
- a south-up projection (`projection_is_integer_and_north_up_at_each_zoom`);
- no painter sort (`items_are_in_painter_order_whatever_the_input_order`);
- the heading turning anticlockwise
  (`heading_turns_clockwise_on_the_north_up_screen`).

And after round 1 of the review, each caught:

- the painter key without `x` and id, and without the whole-item comparison
  (`ties_in_z_are_broken_by_x_then_id_then_the_whole_item`);
- the heading not reduced
  (`any_heading_is_reduced_the_same_way_before_its_axis_is_taken`);
- the diagonal owned by the lower triangle, or by both (then by a
  coverage test since replaced, the diagonal test and the golden hash);
- lines not clipped, and the dash phase counted from the first visible step
  (`extreme_coordinates_neither_overflow_nor_walk`,
  `a_clipped_dashed_line_keeps_its_phase`);
- no coordinate clamp (an overflow panic in the extreme test);
- every building marked at Z1, and footprints from Z1
  (`z1_draws_stations_as_markers_and_no_other_building`);
- badges at Z2 (`z3_adds_piece_boundaries_and_badges` and the golden hash);
- no duplicate-id check (`malformed_scenarios_are_refused_by_name`).

And after round 2, each caught:

- the diagonal given to the lower triangle (`u > v`): the diagonal test,
  the engine comparison and the golden hash;
- the grid one vertex too far (an out-of-bounds panic in the scenario tests);
- the samples' cell coordinates rounded up, or down, to whole subpixels, as
  a vertex-flooring projection would place them: the fractional-pan test
  and the engine comparison (rounding down is caught only since the pans
  are signed);
- badges painted on the whole frame rather than their footprint
  (`badges_stay_on_their_footprint`);
- a saved piece drawn as a line at Z0
  (`z0_draws_terrain_and_the_players_track_lines_only`);
- no convexity check, and `split_ascii_whitespace` again
  (`malformed_scenarios_are_refused_by_name`).

And after round 3, each caught:

- every quad fanned from its first corner
  (`a_quad_is_filled_the_same_from_any_corner`,
  `a_saved_piece_draws_the_same_from_any_first_corner`);
- no shortened locomotive (`a_locomotive_that_does_not_fit_is_shortened`);
- no head dot at Z2 and Z3
  (`a_train_at_the_start_of_its_line_stays_visible`).

And after round 4, each caught:

- the fan fill again (`a_quad_is_filled_the_same_from_any_corner`, the
  random-quad test and `a_saved_piece_draws_the_same_from_any_first_corner`);
- an edge counted on both sides, or a closed row range (the shared-edge and
  random-quad tests);
- the head dot only when there is no vehicle
  (`a_train_at_the_start_of_its_line_stays_visible`);
- the first corner as a saved piece's anchor
  (`a_saved_piece_draws_the_same_from_any_first_corner`, with the path).

## The scene from a session (slice 2, #189)

`client_core::session_scene::scene_input(session, saved)` builds the
`SceneInput` a session holds:

- **terrain:** `session.world().terrain`;
- **saved track:** every record of the save's track collection, in record
  order, read by `SavedTrack::from_collection` through
  `rt3_kit::rail::track_footprint` (corner components 0 and 2 are world `x`
  and `z`). Record order is the graph's piece order
  (`TrackGraph::from_collection`), so a path's graph index finds its quad
  without a slot lookup; the quad keeps its slot for the painter's order;
- **player track:** the network's committed paths;
- **trains:** the player's train under its id and the competitor's under
  `COMPETITOR_TRAIN_ID` (`usize::MAX`, declared). A train whose path names
  a piece the save does not have is left out;
- **footprints:** none (C5).

**The #149 pose contract** (`docs/m9-client-ui.md` section 2, item 7). The
engine exposes `Movement::pose()`: the leg (`segment`), the fraction along
it on the movement model's own lengths, and `at_end`. `Movement::position()`
now takes its leg from the pose and returns what it returned before for
every distance on a path of two or more points (one exception, below);
for a saved path it is the legacy tuple (anchor `x`, anchor `z`, first corner `x`) and is never read as
`[x, y, z]`. The client maps the pose onto world geometry:

- a saved piece's centre is its anchor read as world `(x, z)`; a built
  vertex (`>= BUILT_PIECE_BASE`) is its own path point;
- a leg between two saved pieces runs centre → midpoint of the edge the
  two quads share → centre. Two quads share an edge when one's edge has
  both ends **equal** to one of the other's: the save stores a shared
  corner as the same values in both records (true of every leg of the
  populated save's route), and a tolerance would hide a real gap;
- **fallback**, checked in this order: a quad that is not strictly convex
  (`NotConvex`), an anchor outside its quad (`AnchorOutside`), quads that
  share no edge (`NoSharedEdge`). The leg is then the straight segment
  between centres, and the train carries the badge;
- a leg with a built vertex is the straight declared segment, with no
  badge;
- the head is at the pose's fraction of **its own leg's** world length,
  after the whole world length of the earlier legs; the vehicles follow
  the whole path's world centre line back across earlier legs. The badge
  is the head's leg's.
- **Exact vertices by construction.** Every distance along a centre line
  is measured on one set of sums, `scene::cumulative_lengths`: 0, then
  each segment's length added in order. A session's train hands the scene
  its head's distance on those sums (`TrainInput::head_distance`), not a
  fraction to multiply back. At a leg's start or end (the path's end
  included) the distance is that vertex's own sum, and `point_along`
  compares a distance with each segment's cumulative end before
  subtracting, so a head at a vertex is that vertex exactly. Rounds 2, 3
  and 4 of PR 190 each found a head one fixed-point step from an anchor
  that an earlier patch had not covered.

Checks (`crates/client-core/tests/session_scene.rs`):

- `the_design_pair_draws_the_train_at_the_shared_edge`: the design's pair
  at (10, 100) and (40, 100), legacy third values −5 and 25, at fraction
  0.5 puts the head at (25, 100), where `position()` read as `x, z` would
  give (25, 10);
- `at_the_end_the_head_is_the_last_centre`: (40, 100);
- `a_leg_falls_back_by_name`: each reason in turn (a gap, a crossed quad,
  a moved anchor), and a built vertex's straight leg with no badge;
- `a_fallback_reaches_the_scene`: the badge's reason reaches `Item::Train`;
- `at_the_end_a_rounding_boundary_still_gives_the_last_anchor`: the
  reviewer's parallelograms from round 3, where subtracting the walked
  length rounded the end short; `point_along` now compares a distance
  with each segment's cumulative end, the same sum as the line's length;
- `at_the_end_of_a_bent_route_the_head_is_the_last_anchor_exactly`: at
  the path's end the head is the last anchor's fixed point exactly. Until
  round 2 of PR 190 the summed legs over the line's length left it one
  step short. A train at its end now has fraction 1, and a point at a
  segment's end is that end point;
- `a_session_scene_carries_the_fallback_of_a_gapped_pair`: through
  `scene_input` from a running session, a pair 2 units apart gives the
  player's train `NoSharedEdge`;
- `the_centre_line_bends_through_the_shared_edge`: a parallelogram
  neighbour bends the leg at the shared edge's midpoint;
- `the_fraction_applies_to_the_head_leg_only`: legacy leg lengths of
  about 104 and 30 for world legs of 30 and 30; half way along the second
  leg is world (55, 100);
- `a_session_scene_places_its_train_by_pose_at_every_tick`: a running
  session's train on the design pair, at every tick;
- `the_saved_train_is_drawn_on_its_pieces` (install-backed; skips without
  `RT3_HOME` and `RT3_TRACK_SAVE`): the populated save's train, resumed
  on its saved route. Every leg of the route shares an edge exactly and
  bends at it. At 12 checks 5 ticks apart, each running train has its head
  inside one of its own leg's two quads (within 1/16 unit) and no
  fallback. Trains are selected by id, not by painter order: the player's
  at every check, and the competitor's (`COMPETITOR_TRAIN_ID`) whenever
  it runs, at least once.

`crates/client-core/src/scene.rs` adds
`a_vehicle_across_a_bend_follows_both_legs`: a locomotive at the end of a
bent path is three quads, the last along the last leg.

Engine integration tests (`crates/engine/tests/movement.rs`):
`the_pose_names_the_leg_and_the_fraction_along_it` (a zero-length leg,
the end, beyond it, and `position()` at each),
`a_one_point_path_is_at_its_end`, and
`a_negative_distance_extrapolates_before_the_first_point`: `position()`
keeps its interpolation for a distance set below zero, while the pose
clamps to the start. `position()` returns what it returned before the
pose for every distance on a path of two or more points (the session's
movement); on a one-point path, where a negative distance used to panic,
it now returns the point. `the_pose_fraction_stays_in_range_on_an_infinite_leg`:
for the indeterminate ∞/∞ on a leg of infinite length the fraction is 0,
not NaN (a reached end still gives 1).

**The golden frame changed in PR 190**, in the fix for round 1's
finding 2 (`80aff41`), from
`4983ca02…a670` to `be881dbf…bb63`, because vehicles now follow bends: the
scenario's last car spans the player path's bend. #189 asked that the hash
be kept; the owner accepted the re-pin after round 2. The frames differ in
three pixels, all on that car at the bend (x 118–120, y 68–72).

Mutations for slice 2, each caught: the leg drawn straight
(`…bends…`, `a_leg_falls_back_by_name`); no `NoSharedEdge` badge; earlier
legs not counted; fraction 0 at the end; no badge drawn; no anchor check;
no convexity check.

And after round 1 of PR 190, each caught:

- a vehicle as the chord between its ends again
  (`a_vehicle_across_a_bend_follows_both_legs`, the golden hash);
- two reasons with one badge colour
  (`a_fallback_train_carries_its_reason_badge_at_z2_and_z3`);
- `position()` clamped below zero
  (`a_negative_distance_extrapolates_before_the_first_point`);
- a 0.01-unit tolerance for shared corners
  (`a_gap_below_the_fixed_point_step_is_still_a_gap`);
- the session's `TrainInput` dropping the reason
  (`a_session_scene_carries_the_fallback_of_a_gapped_pair`);
- the head dot decided on the locomotive's first quad only
  (`a_bent_locomotive_counts_all_its_quads_before_the_head_dot`).

And after round 2 of PR 190, each caught:

- two reasons with one glyph
  (`a_fallback_train_carries_its_reason_badge_at_z2_and_z3`);
- a train at its end placed by the summed fraction
  (`at_the_end_of_a_bent_route_the_head_is_the_last_anchor_exactly`);
- the competitor's train left out of the scene
  (`the_saved_train_is_drawn_on_its_pieces`, install-backed).

And after round 3 of PR 190, each caught:

- `point_along` subtracting the walked length before comparing with the
  segment's end (`at_the_end_a_rounding_boundary_still_gives_the_last_anchor`);
- the pose's NaN guard removed
  (`the_pose_fraction_stays_in_range_on_an_infinite_leg`).

And after round 4 of PR 190, each caught:

- the scene ignoring `head_distance` and multiplying the fraction back
  (`a_head_distance_at_a_vertex_is_that_vertex_exactly`, in
  `scene.rs`: a line where the round trip is one ulp short);
- no badge backing, or a grey one
  (`a_fallback_badge_keeps_its_contrast_over_terrain`).

`at_an_interior_anchor_the_head_is_that_anchor_exactly` uses the
reviewer's round 4 route and passes through the session placement. Its
mutation is not separately caught, because that route's fraction happens
to round-trip; the `scene.rs` test pins the case.

The checks build a train's input with the production `placed_train`, so
they exercise the same placement as a session.

## The offscreen command (slice 3, C4)

`rt3ctl render [--scenario <file>] [--png <output.png>]` draws a scenario at
its own view with `raster2d` and prints three lines: `scenario <name>`,
`frame <width>x<height>` and `frame-hash <hex>` (the hash of *The frame
hash*). With no `--scenario` it draws the committed C4 scenario, which is
compiled in (`raster2d::C4_SCENARIO`, the same text the C4 gate uses), so
the command needs no private file and no installation. `--png` also writes
the frame as a PNG, a viewing aid that is not hashed. A scenario the parser
refuses, an unreadable file or a bad argument prints a reason on stderr,
prints no `frame-hash` line and exits non-zero.

`crates/rt3ctl/tests/render_c4.rs` runs the built binary (no private
fixture, cannot skip):

- `render_prints_the_golden_hash_of_the_committed_scenario` and
  `render_of_the_committed_file_prints_the_same_hash`: the printed hash is
  the golden hash `be881dbf…bb63`, pinned in that file a second time on
  purpose;
- `render_draws_the_scenario_it_is_given`: a scenario with the train moved
  prints another hash, so a command that ignored `--scenario` fails;
- `render_writes_a_png_beside_the_hash`;
- `render_refuses_with_a_named_reason`.

Each was made to fail first, and two breaks were landed to see them caught:
the command ignoring `--scenario` (caught by
`render_draws_the_scenario_it_is_given` and `render_refuses_with_a_named_reason`),
and one bit of the frame flipped before hashing (caught by the three tests
that compare with the golden hash).

The Windows run of this command is the owner's, in
[`m9-windows-run.md`](m9-windows-run.md).

## Not in this slice

- Labels and text.
- Overlays: rubber band, refusal marks, selection.
- Z0 fitting (the host chooses 1 or 2 px per cell).
- Picking.
- The owner's Windows hash comparison (the command is slice 3; the run is
  the owner's, in `m9-windows-run.md`).
- The live window: slice 4, [`rt3play-v1.md`](rt3play-v1.md).
