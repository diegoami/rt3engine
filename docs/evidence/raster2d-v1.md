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
  - **footprints**: orientation `declared` or `corroborated`, and extent
    `declared` or `decoded`, tagged separately (design section 2, items 2
    and 4);
  - **trains**: declared placement.

  The items are in painter order.
- **`raster2d`** (new crate): draws a `Scene` into an RGBA `Frame` with
  integer arithmetic only, hashes the frame (`frame_hash`) and writes a PNG
  for viewing (`png`).
- **The scenario format** (`client_core::scenario`): a declared text format.
  The committed file
  [`crates/raster2d/scenarios/c4-synthetic.txt`](../../crates/raster2d/scenarios/c4-synthetic.txt)
  holds C4's scenario.

The input comes from a scenario in this slice and from a session in the next
(the save's terrain, saved track, player track, and trains placed by the
#149 pose contract).

## Why the frame is the same on every platform

C4 requires the offscreen frame to be bit-identical on Linux and on the
owner's Windows host.

- **`raster2d` uses no floating point.**
  - Projection is integer multiplication and floor division to 1/16-pixel
    steps: `sx = ⌊(x − x₀)·k·16 / (92·16)⌋ + width·8`, and likewise `sy`
    with `z₀ − z`, so the view is north-up.
  - Triangles are filled with 128-bit integer edge functions, sampled at
    pixel centres.
  - Lines are integer Bresenham lines.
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
    it (design section 2, item 1).
- **Coordinates are rounded to fixed point once**, in the builder. From
  there on, everything is integer.

The Windows comparison itself is slice 3, with the offscreen command: the
owner's run goes to `docs/evidence/m9-windows-run.md`.

## The scenario format, version 1

UTF-8 text. The first line is exactly `rt3-scenario 1`. Blank lines and lines
starting with `#` are ignored. Every other line is a keyword and its values,
separated by spaces. Numbers are decimal and must be finite.

| Line | Values | Meaning |
|---|---|---|
| `view` | `cx cz k width height` | the frame's centre in world units, the zoom `k` in pixels per terrain cell (whole, above 0) and the frame's size in pixels (whole, above 0); exactly once |
| `terrain` | `rows cols` | a heightfield of `rows × cols` vertices (each at least 2), followed at once by `rows` `heights` lines; at most once |
| `heights` | `cols` numbers | one row of vertex heights, from row 0 (world `z = 0`, south) northwards; vertex `(r, c)` is at world `(c·92, r·92)`; a height of `0` is water |
| `saved-piece` | `slot` and four corners `x z` | a saved piece's corner quad, in order around it |
| `player-path` | `path` and at least two points `x z` | a path the player laid |
| `footprint` | `slot heading cx cz hx hz orientation extent` | a rectangle of half extents `hx`, `hz` (above 0) along its local X and Z axes, turned by `heading` radians; `orientation` is `declared` or `corroborated`, `extent` `declared` or `decoded` |
| `train` | `id vehicles fraction` and at least two points `x z` | a train whose head is at `fraction` (0 to 1) of its centre line's length, with `vehicles` vehicles behind it, the locomotive first |

A malformed scenario is refused by name, with its line:

- `NotAScenario`: another first line or version;
- `UnknownLine`: an unknown keyword;
- `WrongCount`: the wrong number of values;
- `BadValue`: a value that is not what its field needs, such as a
  non-finite number, a zoom of 0, a fraction past 1 or an unknown tag;
- `Repeated`: a second `view` or `terrain`;
- `TerrainRows`: `heights` rows missing, extra or before `terrain`;
- `NoView`.

## Drawing rules (declared)

- **Painter order** (design section 2, item 8): terrain, water, track,
  footprints, trains. Labels and overlays come in later slices. Within a
  kind, items are ordered by world `z` descending, then `x`, then slot (saved
  pieces before player paths at the same anchor). This is a total order, so
  the frame does not depend on the input's order.
- **Terrain.** Each cell is split along the diagonal from vertex `(r, c)` to
  `(r + 1, c + 1)`, as the decoded height sampler splits it. A triangle is
  water if any of its corners is water: height 0 (or NaN from a save), the
  rule the engine's track world uses for `InWater`. Land triangles are
  shaded by their rise along `x` and `z`, brighter when they face
  north-west: level `clamp(176 + (gx − gz)/2, 80, 255)` over 176 of the
  land colour. Water is drawn after all land.
- **Saved track**: each quad filled in solid brown.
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
  vehicle is the straight quad between its back and front points on the
  line. A vehicle that would start before the line is not drawn. The
  locomotive is blue and the cars are yellow.
- **Tie rule.** A pixel whose centre lies exactly on a triangle edge belongs
  to that edge for only one of its two directions. Triangles are normalised
  to one winding, so a shared edge is traversed in opposite directions and
  each pixel on it is drawn once.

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
- a house at heading 0 (declared orientation and extent);
- a station at heading 0.6 rad, not a multiple of 90° (corroborated
  orientation, declared extent);
- a three-vehicle train on the player path.

**Golden hash: `e3415867fa9c16c869e162f359da57b4fe5873827811b3d3a62c2c3fc0aac194`**
(Linux, x86_64). The frame was inspected before the hash was pinned. Each
element is where the scenario puts it, in the style its tags give it.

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

Unit tests:

- **`raster2d`:**
  - shared edges drawn exactly once, for both diagonals of a square and a
    four-triangle fan, with samples exactly on every edge;
  - a degenerate triangle draws nothing;
  - the projection at 1, 2, 8, 32 and 64 px per cell: one cell east is `k`
    pixels right and one north is `k` up, and a step west rounds down;
  - the PNG's structure;
  - the hash covering the size and the pixels.
- **`client_core::scene`:**
  - `sin_cos` at known angles and over a sweep;
  - a positive heading turning clockwise on the screen;
  - fixed-point rounding, and `CELL_UNITS` equal to the view's cell size;
  - painter order whatever the input order;
  - a train's vehicles laid back from its head along a bent line.
- **`client_core::scenario`:** a small scenario read in full, and each named
  refusal with its line.

`cargo tree -p client-core --edges normal` lists only `engine` and `rt3-kit`.
`cargo tree -p raster2d --edges normal` adds only `client-core` and `rt3-kit`:
no graphics or window crate, and no crate outside the workspace.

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

## Not in this slice

- Labels and text.
- Overlays: rubber band, refusal marks, selection.
- Z0 fitting.
- Picking.
- The scene from a session (slice 2): the save's terrain, saved pieces by
  slot, player paths from the network, and trains through the #149 pose
  contract with its fallback badge. Also the install-backed "saved train on
  its track" check.
- The offscreen command and the Windows hash comparison (slice 3).
- The live window (slice 4).
