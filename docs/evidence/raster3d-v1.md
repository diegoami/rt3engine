# The 3D view: `raster3d`, version 1

Claim level: **declared geometry through a declared camera, a bit-identical
frame on every platform** — milestone 10 claim C1
([#278](https://github.com/diegoami/rt3engine/issues/278); decision
[0007](../decisions/0007-m10-native-3d-first.md)). Established 2026-12-16.
Nothing here is a claim about the original's models, camera or track: the
geometry is the 3D view's own, and each constant is declared and recorded
below. Real installation assets are claim C3.

## The pieces

- **`Camera3`** (`crates/raster3d/src/lib.rs`, `pick.rs`): an orthographic
  camera over the 2D view's own view state — the ground point at the frame's
  centre and a zoom in pixels per cell — turned by a yaw step and tilted by a
  pitch preset. A host switches between the 2D and the 3D view of one
  session without a second view state.
- **The angle tables** (`angles.rs`): 32 yaw steps of 11.25 degrees and five
  pitch presets, 20, 30, 45, 60 and 70 degrees. The isometric preset is yaw
  step 4 (45 degrees) and pitch 1 (30 degrees). Each sine and cosine is an
  integer in 2⁻³⁰, rounded once from the scene's deterministic `sin_cos`.
- **The mesh builder** (`mesh.rs`): the scene as faces — terrain relief, the
  map's edge walls, track draped on the ground, footprints and trains as
  boxes.
- **The track** (`track.rs`): rails, sleepers, drafts, end marks and the
  far line ([below](#track-as-a-railway-visual-task-v5)).
- **The rasteriser** (`raster.rs`): clipping to the frame and a margin,
  edge functions at pixel centres, a depth buffer, and flat shading.
- **The zoom ladder** gains two levels the 3D view needs for models: Z4
  Detail, 128 px per cell, and Z5 Street, 256 (`client_core::view`). The 2D
  view accepts them too and draws them as it draws Z3.

`raster3d` adds no runtime dependency: `cargo tree -p raster3d` names
`client-core`, `raster2d` and `rt3-kit` of the workspace and nothing else.

## Why the frame is the same on every platform

As in [`raster2d`](raster2d-v1.md#why-the-frame-is-the-same-on-every-platform),
with the angles added:

- the camera's sines and cosines are integers; the projection of a world
  point in the scene's fixed point is three integer products and two integer
  divisions (`div_euclid`), in 128 bits, then a 64-bit screen position in
  subpixels and a depth in 256ths of a world unit;
- a face is filled by edge functions in 64-bit integer arithmetic, sampled at
  pixel centres; a sample exactly on an edge is drawn, so adjacent faces
  share their edge without a gap and the depth test orders what overlaps;
- the depth is carried along a row by adds from a per-triangle gradient in
  fixed point (2²⁰ fractional bits). Its error is a tiny fraction of a depth
  unit, far below the whole units that separate the surfaces the view
  stacks; which of two touching faces takes their common pixel is of no
  consequence, and it is the same everywhere. A sliver whose gradient would
  not fit 64 bits takes an exact path that divides at each pixel;
- shading is flat: a face's outward normal against one declared light, with
  the cosine rounded to whole levels of 32. The square root is the one the
  platform's IEEE arithmetic gives (`f64::sqrt`, correctly rounded), as
  `client_core::scene` already relies on.

## The camera

- **Projection.** With the view's centre `c` on the ground, a world point
  `p` in fixed point goes to the screen as
  `sx = dx·cos(yaw) − dz·sin(yaw)` and
  `sy = y·cos(pitch) + (dx·sin(yaw) + dz·cos(yaw))·sin(pitch)`, scaled by
  `px_per_cell / 92` subpixels a unit, `x` right and `y` down. Its depth is
  the distance along the view direction, `(dx·sin(yaw) + dz·cos(yaw))·cos(pitch) − y·sin(pitch)`,
  in 256ths of a unit. At yaw 0 the screen axes are the 2D view's: east is
  right, north is up, and a higher point is higher on the screen.
- **Back faces.** The builder lists a face seen from one side with one
  winding; on the screen a front face has a negative twice-signed area, and
  a triangle turned the other way is not drawn.
- **Turning.** `yaw(step)` and `pitch(index)` wrap; a step is always inside
  the tables. A yaw step is 11.25 degrees because the Windows editor
  measured that step for a placed object's rotation; the original camera's
  own step is not recovered, so the choice is declared.

## Picking: the ray cast

Under an orthographic camera every ray has one direction, so the ray through
a pixel is fixed by the ground point under that pixel at height zero. A
point of the ray at height `h` has its ground point `h / tan(pitch)` back
toward the camera from that one, so a greater height is nearer the camera,
and the ray is below the terrain where `h` is less than the terrain's height
there (`Camera3::pick`).

That difference is piecewise linear along the ray, with its breaks where the
ground line crosses a cell edge or a cell's diagonal, so the cast evaluates
it exactly at those breaks and at both ends of the ray's on-map stretch, from
the camera outward, and takes the first passage from above the ground to
below it: the surface nearest the camera, the one the view draws. The heights
are the scene's fixed-point ones through the engine's own sampler, so what
the cast returns lies on the surface the mesh is built from.

- A ray that leaves the map above the ground has no point: the pixel shows
  the background.
- A ray that starts under the ground (the camera inside a hill at the map's
  near edge) is only picked once it is above it again: the view does not draw
  the terrain's underside.
- Two mappings a host needs: `drag` is the inverse of the projection
  restricted to the ground plane, so the ground under the pointer follows a
  pan; `zoom_anchor` is the ground point a zoom keeps still so that a hit at
  height stays on its pixel.

The first draft of the cast marched from the far end of the ray and took
the first passage it met. That is the surface farthest from the camera: a
pixel whose ground point at height zero lay inside a hill returned nothing.
The round-trip check below was written against it and failed on flat ground
first.

## The scene as faces (declared)

| Element | How it is drawn |
|---|---|
| terrain with a map's painted ground (2026-12-27) | the same triangles, coloured from the picture: [ground-picture-v1.md](ground-picture-v1.md) |
| terrain | two triangles a cell on the decoded sampler's diagonal, `(r, c)–(r, c+1)–(r+1, c+1)` and `(r, c)–(r+1, c+1)–(r+1, c)`, at the corners' heights; a triangle with a water corner is water, flat in colour, as the 2D view draws it |
| terrain mesh at far zooms | blocks of 2, 4 or 8 cells, so a block is at least 16 px on a side (`BLOCK_PIXELS`, `MAX_BLOCK_CELLS`): one cell from the Game zoom in, 2 at Region, 8 at Overview. Only blocks whose ground rectangle meets the frame's are visited |
| the map's edge | a wall from the ground down to 60 units under the lowest point (`SKIRT_DEPTH`), seen from outside the map only |
| saved pieces, at the Game zoom | the measured quad draped on the ground, 2 units above it (`TRACK_LIFT`) |
| player paths, at the Game zoom | each band quad draped the same way, in its grade's colour or the declared player red, with a centre line 2 units wide 1 unit higher (`CENTRE_LINE_HALF_WIDTH`, `CENTRE_LINE_LIFT`) |
| track at every other zoom, and every draft | [Track as a railway](#track-as-a-railway-visual-task-v5) |
| footprints | a box: its roof 30 units over the highest ground under a building and 36 under a station (`BUILDING_HEIGHT`, `STATION_HEIGHT`), its base 8 units into the lowest (`VOLUME_SINK`); a station's roof is the 2D marker's white, a building's the footprint's hatch |
| trains | each vehicle's band quads as a box 14 units high riding 1 unit over the ground (`VEHICLE_HEIGHT`, `VEHICLE_LIFT`); the locomotive is the first vehicle and takes the 2D locomotive's blue, the cars its yellow |
| a placed model (`Item::Model`) | each of its faces textured from its texture: the texel nearest each sample, wrapped over the image, from the largest image whose texels are still a pixel wide (chosen a face); a texel under the alpha cut of 128 is left out and keeps no depth; shaded flat by the face's own slope. What it stands beside is not drawn as declared geometry (milestone 10 C3, [m10-assets-v1.md](m10-assets-v1.md)) |

A ribbon follows the ground at most 46 units apart (`DRAP_STEP`), so a long
segment does not cut through a rise or float over a dip. Every face is
shaded by its outward normal: the light comes from the west, above and
north, with 14 of 32 ambient and up to 18 more.

**Textured faces (milestone 10 C3).** A face that carries a texture
coordinate a corner is clipped like a flat one, the coordinates following
the corners the clipping makes, and filled by the same edge functions: each
sample's depth and its two coordinates are exact quotients of the edge
functions' weighted sums by the triangle's area, as a flat face's depth is
on the exact path. The clipping of the two paths is one function, and the
committed scenario's two hashes below did not move when it was factored
out. A face takes the largest image whose texels are still a pixel wide
(`mip_level`): its area over the texture against its area on the screen.
A committed synthetic model pins two frame hashes in `tests/models.rs`
(`138f4e06…` at the preset, `9ddbfcc0…` from the south at 45 degrees).

### Track as a railway (visual task V5)

Added 2026-12-22 (`track.rs`). All of it is declared geometry. Only the
rails' offset is measured: the wheels of the *Planet* and the *Boxcar*
models stand 47 to 52 sixteenths of a unit from the middle.

| Pixels per cell | Built track | A draft (`SceneInput::draft_track`) |
|---|---|---|
| 64, 128, 256 (`CLOSE_PIXELS`) | a bed 12 units wide, its outer unit each side in the grade's colour (brown for saved track); sleepers 9 × 2.5 units, 8 apart; two rails 3 units either side of the middle, 0.75 wide | dashes 10 units wide, 16 long, 28 apart, in the grade's colour half way to white; pale sleepers; no rails |
| 32 (`STRIP_PIXELS`) | the strip and the centre line of the table above, unchanged | dashes 12 units wide, no centre line |
| 1, 2, 8 | a dark line 3.2 pixels wide with a 1.5 pixel line on it in the path's colour | dashes at least 6 pixels long, no dark line |

- **Ends** (player paths and drafts; for built track at the close zooms, for
  a draft also at the Game zoom). An end within 1 unit of another built path
  or a saved piece, or within 9 of a station's footprint, lies on a pale
  diamond plate reaching 10 units. Any other end has a red buffer stop, a
  bar across the line 7 units high. Two paths that only cross have no mark.
  This is read from the drawn geometry and is not the network's own record
  of joins. A saved piece's ends carry no mark.
- **Heights.** The layers lie 6 (verge), 10 (bed), 14 (plate), 18
  (sleepers), 26 (the rail's dark foot) and 32 (its top) sixteenths of a unit
  over the ground. The top is `TRACK_LIFT`, 2 units, as before: a host that
  stands wheels at the ground plus `TRACK_LIFT` stands them on the rails.
- **Laid on the drawn ground.** Each piece is cut along the edges of the
  terrain mesh's own triangles, blocks of cells at the far zooms included,
  and takes its triangle's plane and shade. The ground then cannot come
  through at a crease, and crossing paths keep one order of layers at every
  turn. The strip of the Game zoom still follows the ground by its corners
  only, every 46 units, and relief can hide a small part of it.
- **Bends** are mitred. Where a bend turns 90 degrees or more, or a leg is
  too short, the legs end square and a wedge fills the outside.
- **Whole at every turn.** A rail and a sleeper are drawn at least a pixel
  wide as seen, for the direction, the pitch and the slope they lie on
  (widened for a slope at most 2 times). Every second or fourth sleeper is
  drawn where they would run together. Where the rails would be under two
  pixels apart, one line stands for both.
- **A saved piece** is a square of about 33 units in the original's saves,
  wider than its railway. At the close zooms and far out its line runs from
  the middle of its first end edge (corners 0 and 1, `rail-v1.md`) to that
  of the other. If the piece shares more of its other two edges with other
  pieces, those are taken as its ends.

**The map's relief is one height a cell.** At the Street zoom a cell is
256 px wide, so the ground there is a few large flat facets: visible in play
and expected of temporary geometry. Ground textures and models are claim C3.

## The frame hash

`raster3d::frame_hash` is SHA-256 of the header
`raster3d-frame 1 <width> <height>\n` followed by the RGBA bytes — not a
`raster2d` header, since one scene drawn in 2D and in 3D is two frames.

The committed C4 synthetic scenario, at its own view and the isometric
preset:

```text
frame-hash 332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a
```

The same scenario from the south at 45 degrees (`--yaw 0 --pitch 2`), a
second point of the camera's tables:

```text
frame-hash fce6143684d4c006b5a7325045660b7f164cdab456a536b0f9f3fa89ddfec6cf
```

Both were printed by one build of the same commit on two platforms:
natively on the owner's Windows host with rustc 1.99.1, and on Linux under
WSL2 with rustc 1.100.1 — the toolchain CI runs
([`m10-windows-run.md`](m10-windows-run.md)). CI pins them again on every
run. Visual task V5 (2026-12-22) left both hashes, and the two of
`tests/models.rs`, as they were: the scenario is drawn at 32 pixels a cell,
where built track is still the strip, and it has no draft.

The 2D frame of the same scenario keeps milestone 9's hash,
`be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.

## Drawn by all cores

Added 2026-12-27. What is to be drawn is listed first, and then filled in bands of whole rows, four for each core, up to 16 cores. A face is given
to the bands it reaches. **The picture is the same to the bit with any number of cores:** in a band each value starts where it would for the whole
frame and is stepped to the band's first row. `tests/cores.rs` holds it for 1, 2, 3, 5 and 16 cores, with ground, models, trees and what moves, at four
zooms; three breaks of the bands each made it fail.

Beside that, and with the same pictures: the host keeps the terrain and does not make it anew for each view; a corner of the ground is
projected once; quotients are taken in 64 bits where every number fits; a row begins and ends where the triangle does. The trees' small
pictures are kept while only the place changes. For that they no longer hang on where the camera stands, so a tree can lie a sixteenth of a pixel from where it lay.

Forty pictures over the map at 1920 × 1080, the world alone without panels, four-core cloud machine, release build; the middle one, before and after:

| View | Before | After, two runs |
| --- | ---: | ---: |
| *Eastern China*, 8 pixels a cell | 100 ms | 39 and 41 ms |
| 32 | 84 ms | 32 and 33 ms |
| 64 | 96 ms | 32 and 31 ms |
| 128 | 71 ms | 32 and 28 ms |
| *British Isles*, 32 | 51 ms | 25 and 24 ms |
| 128 | 75 ms | 21 and 22 ms |

Times scatter there: the old code took 47 to 94 ms for the same flights an hour before. The far view is slowest: it has some 600 buildings in it.

```sh
cargo run --release -p rt3play --example look -- "Eastern China" 1920x1080 <folder> fly=Shanghai,32,0,1
```

## Performance (indicative, not a gate)

Single runs, a release build on the owner's native Windows host (rustc
1.99.1), a 1280 × 800 frame over the *Go West!* heightfield (257 × 385
vertices), by a throwaway probe outside the repository. They are one
machine's first-frame times and vary between runs by a few milliseconds:
they show the order, not a threshold.

| Zoom | px per cell | Terrain mesh | A frame |
|---|---:|---|---:|
| Overview | 1 | 8-cell blocks | 5–9 ms |
| Region | 8 | 2-cell blocks | 15–21 ms |
| Game | 32 | one cell | 18–24 ms |
| Detail | 128 | one cell | 11–13 ms |
| Street | 256 | one cell | 12–15 ms |

The cost is per pixel, not per triangle: the first draft divided in 128 bits
at every pixel and took 45–50 ms at the close zooms. The client's default
window is 800 × 600, under half these pixels. The window redraws only when
something shown changes.

## Checks

```sh
cargo test -p raster3d
cargo test -p rt3ctl --test render_3d
cargo test -p rt3play --test live_view_3d
cargo test --workspace          # includes the three above
cargo tree -p raster3d          # workspace crates only
```

What each would have caught had the code been wrong:

- `the_committed_scenario_has_the_golden_hash` (in `raster3d`, `rt3ctl` and
  `rt3play`, three pins of one constant): any change to the projection, the
  mesh, the winding, the shading or the depth test on any platform. It was
  first run against a placeholder and failed, showing the frame's own hash.
- `each_element_of_the_scene_is_in_the_hash` and
  `turning_the_camera_is_in_the_hash`: an element the renderer dropped, or a
  yaw or pitch it ignored. With the items not drawn, the first fails naming
  the saved piece.
- `picking_is_the_inverse_of_the_projection_at_every_yaw_pitch_and_zoom`:
  32 yaws × 5 pitches × 4 zooms; a point of the surface is projected to a
  pixel and picked back under it, within three subpixels of ground, and the
  hit lies on the sampler's surface. It caught the far-end march above.
- `on_flat_ground_the_cast_agrees_with_the_closed_form`,
  `a_drag_and_a_pan_keep_the_grabbed_ground_under_the_pointer`,
  `the_zoom_anchor_is_where_the_rays_meet_height_zero`: the two host
  mappings against the projection's closed form.
- `the_train_is_drawn_where_its_projection_puts_it`,
  `a_nearer_volume_hides_the_one_behind_it`,
  `the_terrain_covers_the_ground_without_gaps`,
  `the_map_s_edge_walls_close_the_slab`: depth and coverage on the drawn
  frame, by pixel colours.
- In `raster.rs`: one winding drawn and the other not, the nearer of two
  faces kept, no gap on a shared edge, a sliver on the exact path; a
  textured face's samples, its shading and its cut-out, a coordinate past
  the image, its winding and depth rules against flat faces, a clipped
  face's coordinates, and the image it takes (milestone 10 C3).
- `tests/track.rs` (V5), eight checks. On the strip that was drawn before,
  six of the first seven failed; the check of a train on the rails passed.
  They require two like rails with sleepers between them on a close curve;
  a dashed draft beside an unbroken built bed; no ground seen through the
  bed over hills, bends and a crossing at all 160 turns; a whole far line
  at the same turns; a plate at a join, none at a near miss or a crossing;
  and rails across saved pieces' shared edges. The eighth, a rail without a
  break at every turn, was added after an inspected frame showed one dashed
  at the lowest pitch.
- `tests/models.rs`: a committed synthetic model's two golden frames, what
  it stands beside, the 2D view's frame unchanged, a transparent texel.

## Not in this slice

Ground-type textures and trees; smooth shading (a model's own corner
normals are not used), a perspective camera and a GPU backend; labels,
badges and provenance marks in 3D — the 2D view keeps them. Original models
are drawn since milestone 10 C3
([m10-assets-v1.md](m10-assets-v1.md)). The window host's 3D view and the
play loop proven in it are claim C2, landed the same day in
[rt3play-v1.md](rt3play-v1.md); since then the angle tables live with the
view state (`client_core::view`), which this crate reads, and
`Camera3::of(view, width, height)` takes the turn from the view itself.

## Reproduce

```sh
cargo run -q -p rt3ctl -- render --3d                       # the preset
cargo run -q -p rt3ctl -- render --3d --yaw 0 --pitch 2    # from the south
cargo run -q -p rt3ctl -- render --3d --png frame.png       # a viewing aid
```

— Implementer (zai-coding-plan/glm-5.4)
