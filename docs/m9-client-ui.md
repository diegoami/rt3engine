# Milestone 9 — 2D client interface design

Prepared 2026-12-02 for issue
[#134](https://github.com/diegoami/rt3engine/issues/134). This is a design
document. **It adds no claim and changes none.** Milestone 9's claims C1–C6
are fixed in [`milestones.md`](milestones.md); this document describes an
interface that meets them and lists, at the end, adjustments the owner may want
to make to those claims. Its companion is the gaps register
[`m9-gaps.md`](m9-gaps.md): the reverse-engineering and data gaps that this
interface depends on.

Inputs: decision [0005](decisions/0005-m9-render-route.md) (2D first, layered,
native Windows), the route package [`m9-render-route.md`](m9-render-route.md),
the evidence in [`evidence/`](evidence/), and the owner's steering of
2026-12-02, recorded in the route package. In summary: the end target is 3D,
most play is zoomed in, and orientation matters.

## Provenance labels used here

Every element the client draws or says carries one of these:

| Label | Meaning | Example |
|---|---|---|
| **decoded** | Read from original data by a reviewed reader with evidence | building marker position and stored heading value ([evidence](evidence/gmp-building-markers-v1.md)) |
| **corroborated** | Decoded *and* its meaning confirmed against an independent source (C1) | none yet for orientation |
| **declared** | Our own rule, stated as ours | the M6 straight track model, dwell, fares, every threshold in this document |
| **original feature** | The original game has this interaction, known from its string table or window list; its rules are **not** recovered | station rotation while placing, undo for track laying |

Original interface assets are references only. This document cites `RT3.lng`
string **IDs** and `.win` window **names**, never their text or bytes. The
client reads `RT3.lng` from the user's installation at run time
(`rt3_kit::typed::LanguageFile`), per the project's language convention.

## 1. Layers

Decision 0005 fixes the split: a presentation-free `client-core`, a renderer
whose 2D layer comes first, and hosts. This section says what goes where.

```text
 engine (Session, orders, checkpoint)      rt3-kit (formats, markers, rail)
                 \                              /
                  client-core  (no graphics, no window, no I/O of its own)
                  |  world model view · picking · tool state machine
                  |  order drafts + validation · panel models · scene builder
                  |  persistence orchestration (through a host trait)
                  v
            Scene (presentation-free draw list, world coordinates)
           /                          |                         \
  raster2d (CPU, integer,      window host (Windows first;     later: scene3d (wgpu),
  gates and golden hash, C4)   live view, not hash-checked)    isometric preset, then free 3D
```

**`client-core`** (C2) owns everything a player's decision passes through:

- **World view state:** pan centre in world units, zoom level, the selected
  object, the active tool. It holds no pixel buffer.
- **Picking:** `pick(world_point) -> Option<ObjectRef>` against building
  footprint polygons, track quads, train extents and labels, in that priority
  order. **The presentation layer turns a pointer position into a world point**
  (2D: an affine inverse; isometric or 3D later: a ray cast against the
  heightfield). That keeps the core independent of the camera, so the later 3D
  layer reuses the same picking and tools unchanged.
- **The tool state machine** (section 4). It turns input events into order
  drafts, validates them, and produces either an engine `Order` or a refusal
  with a named reason.
- **Panel models:** rows of `(label, value, provenance)` for each info panel.
  Renderers lay them out; they do not compute them.
- **The scene builder:** from the session and view state it produces a `Scene`,
  a sorted list of world-space primitives: terrain reference, water, track
  quads, footprint polygons, train bodies, labels, overlays such as the
  rubber band, refusal marks and selection. Each carries its provenance label,
  so a renderer cannot draw a declared element as if it were decoded.
- **Persistence orchestration:** save, resume and quit flows, calling the
  engine's joined checkpoint (C3) through a `Host` trait that supplies file
  access. The core never touches the filesystem itself, which keeps it
  buildable for `wasm32` later.

**`raster2d`** draws a `Scene` into an RGBA buffer using integer arithmetic only
(C4's bit-identical rule). The gates and the C4 golden hash use it, and so does
the Windows offscreen command that must reproduce the Linux hash.

**The window host** shows the live view on native Windows, first through a CPU
framebuffer that blits `raster2d` output or through a thin GPU path; which one
is chosen in the implementing change (decision 0001, item 5). It translates OS
input into core `InputEvent`s and is not hash-checked.

**Shared with a later 3D/isometric layer:** `client-core` in full, the `Scene`
semantics, picking in world space, tools, panels and persistence. **Not
shared:** projection, rasterisation, painter or depth ordering, and the ray cast
that turns a pointer into a world point.

**Browser and mobile constraints** (non-gating, decision 0001 item 3), honoured
now because they are cheap now and expensive later:

- The core uses no threads, no wall clock and no direct file I/O. The host
  supplies ticks and storage.
- Every action is reachable by pointer press, drag and release plus a visible
  button. No action is right-click-only or hover-only.
- Hit targets are at least 32 logical px at every zoom, enlarged by the picker's
  tolerance rather than by the drawn size.
- Panels are a side column on wide screens and a bottom sheet below 720 logical
  px (lesson from [#109](https://github.com/diegoami/rt3engine/issues/109)).

## 2. Coordinates, zoom and orientation drawing

### World and screen

- World positions are `[x, y, z]` with `y` the elevation; `x / 92` is the
  terrain column and `z / 92` the row (decoded,
  [cities evidence](evidence/gmp-cities-v1.md#position-on-the-terrain-grid)).
  The client works in world units throughout.
- The view is **north-up**, matching the existing terrain PNG: display rows
  reverse the stored order (corroborated on three maps,
  [terrain evidence](evidence/gmp-terrain-v1.md#2d-png-render)). Screen
  transform: `sx = (x − x₀)·k`, `sy = (z₀ − z)·k`, where `k` is pixels per world
  unit.
- Map rotation is an original feature: `RT3.lng` 1803/1804 name rotation
  controls, with no step size recovered. It is **deferred**: M9 is north-up
  only, which keeps the golden hash and picking simple.

### Zoom levels (declared, tuned in the owner's C6 session)

Zoom is stated in pixels per terrain cell (92 world units). Levels are integers,
so `raster2d` stays integer-exact.

| Level | px per cell | Use | Drawn |
|---|---|---|---|
| Z0 Overview | fit to window (1 or 2) | whole map, jump by click (the original's radar area, `RT3.lng` 1783) | shaded terrain, water, city dots and labels, the player's track as lines |
| Z1 Region | 8 | route planning | adds track quads, station markers, trains as dots |
| **Z2 Game** (default) | 32 | **most play** (owner steering) | adds oriented footprints of all buildings, trains as consists, grade colours while laying |
| Z3 Close | 64 | precise laying near buildings | adds footprint outlines with provenance badges, piece boundaries |

At Z2 a saved track piece is about 12 px long (the populated fixture's median
origin step is about 34 world units, [rail evidence](evidence/rail-v1.md#declared-rule)),
and a terrain cell is 32 px. The renderer never resamples terrain finer than
its cells: at Z2 and Z3 it shades each of a cell's two triangles by the plane
the decoded height sampler selects for it (the shared diagonal from corner
`(row, col)` to `(row + 1, col + 1)`,
[cities evidence](evidence/gmp-cities-v1.md#position-on-the-terrain-grid)),
in integer steps.

### How orientation is drawn

These rules are the C4 display rule and the C5 refusal geometry.

1. **Heading convention.** The client turns a stored heading `h` (the Y value
   of the marker's rotation block, taken modulo 2π) into a direction with one
   function, `local_x_axis(h) = (cos h, −sin h)` in world `(x, z)`. On the
   north-up screen, positive `h` turns clockwise. The convention is the one
   traced statically for city markers
   ([rotation axis follow-up](evidence/gmp-cities-v1.md#rotation-axis-and-application-order)).
   A probe over 205 station buildings (see the gaps register, G1/G2) found
   the station's local X axis parallel to its attached track piece in 202
   cases. The probe supports the turning sense and the axis modulo π; it is
   not evidence, and **it does not fix the front**, that is, which way along
   that axis a building faces. C1 is the claim that closes this.
2. **Orientation provenance is per object, not global.** Each footprint in
   the `Scene` carries its own orientation label. It is `corroborated` only
   if its building falls inside the scope C1's evidence actually covers: the
   types or families the editor correlation exercised, or every building if
   that evidence shows all buildings share one transform path. Everything
   else stays `declared`. That includes the stations whose axis disagrees
   with their track (the three G2 outliers, or whatever the landed test
   finds). C4's rule that each unverified orientation carries the declared tag
   applies object by object.
3. **A `declared` footprint** has a dashed outline, no front marker, and a
   "declared orientation" legend entry. It is drawn symmetric about its axis,
   so an unknown front cannot show as a wrong-facing building. **A
   `corroborated` footprint** has a solid outline and a small notch on the
   corroborated front. Both use the single conversion function of rule 1;
   only the per-object label differs.
4. **Footprint extent.** A type's footprint size is not decoded: the
   building-type grid is a measured lead only, gap G3. Until it is decoded,
   extents come from the type's own footprint grid at a declared scale
   (92 / 48 units per sample; the declared per-family table is the fallback),
   and the outline
   carries a second badge: "declared extent". Orientation and extent are
   labelled separately because they will be corroborated at different times;
   a footprint with corroborated orientation still carries "declared extent"
   until G3 closes.
5. **Stations** are buildings in the marker stream. Each is drawn at its
   building marker, joined through the decoded link station record → building
   slot ([rail evidence](evidence/rail-v1.md#station-database-links)). Its
   attached track piece is highlighted when the station is selected. Whether a
   station is parallel to its track is a **measured, per-object relation with
   exceptions** (202 of 205 in the probe). The client shows it for the
   station in the panel (S5); it neither assumes nor imposes it. Building
   stations is out of M9.
6. **Track from the save** is drawn as the measured corner quads of each piece
   (four corner triples starting at `+20`, `+32`, `+44` and `+56`, spanning
   `+20…+64`,
   [footprint correction](evidence/rail-v1.md#measured-track-footprint-correction)),
   so each piece appears where its stored corners put it. Whether a curve is a
   chain of straight quads or something else, and how junctions route, stay
   open (G4). **Track laid by the
   player** is the engine's declared model and is drawn in a distinct declared
   style: a centre line with a hatched band. The legend says it is not the
   original's geometry (M9 promise).
7. **Trains** are drawn from the session snapshot, which places them with the
   declared movement model ([movement evidence](evidence/movement-v1.md)).
   A consist is a chain of rectangles along the track centre line, the
   locomotive first, and carries the declared badge in the legend.
   **Where a saved train is drawn**
   ([#149](https://github.com/diegoami/rt3engine/issues/149)). The movement
   model's point is **not** a world position. For a saved piece it
   interpolates the legacy origin tuple (`+12/+16/+20`), whose third value is
   the first corner's `x`, not a `z`. Read as `[x, y, z]`, it puts a train
   on the populated save about 83 terrain cells off its track. The client
   therefore never draws that point. It takes from the snapshot only the
   path segment (piece *pᵢ* to piece *pᵢ₊₁*) and the fraction *f* along it,
   and maps them onto world geometry.

   **Snapshot contract.** Today's observer train JSON carries one graph
   piece index, the cumulative distance and the legacy point, which is not
   enough. For each running train the session snapshot must expose:
   - `path_slots`: the train's path as saved track slots, in travel order.
     A graph piece index maps to its slot through the order of the track
     collection's records (`TrackGraph::from_collection`), so the client
     reaches each piece's quad by slot;
   - `segment`: the index *i* of the leg *pᵢ → pᵢ₊₁* the train is on;
   - `fraction`: *f* in `[0, 1]`, the train's distance into that leg over
     the leg's length, both on the movement model's own (legacy) lengths;
   - `at_end`: true when the distance has reached the path's end. The pose
     is then the last piece's world centre, facing along the last leg.

   The engine side (exposing these from `Movement` and `Path`) is C4/C5
   implementation work ([#149](https://github.com/diegoami/rt3engine/issues/149)).
   With them the client maps the train onto world geometry:
   - a piece's **world centre** is its anchor `(+12, +16)` read as world
     `(x, z)`. The anchor is the centroid of the corners in `x` and `z` to
     within 0.003 units in every measured record
     ([footprint correction](evidence/rail-v1.md#measured-track-footprint-correction));
   - a segment's **centre line** runs from the world centre of *pᵢ* through
     the midpoint of the edge the two pieces share to the world centre of
     *pᵢ₊₁*. The train is drawn at fraction *f* of that polyline's length,
     pointing along it. For convex quads the line stays inside the two
     pieces;
   - the elevation `y` is not needed by the north-up 2D view. A later 3D
     layer takes it from the corners once G4 settles that component's
     meaning.
   - **fallback.** The declared graph joins pieces by proximity and record
     order and never tests shared edges. When a leg's two quads share no
     edge, a quad is not convex, or an anchor lies outside its quad, the
     centre line is the straight segment between the two world centres,
     drawn in the declared style with a badge naming the reason. The train
     can then sit off the drawn quads, and the badge says so. On the
     populated save all 60 legs share an edge and all 61 quads are convex
     with their anchors inside (round 1 of
     [PR #151](https://github.com/diegoami/rt3engine/pull/151)).

   Player track is laid from world points (section 4), so the same mapping
   holds there trivially. The movement model's path lengths, and so a
   train's travel time per piece, are still measured on the legacy tuple:
   that is declared timing, labelled as such, and it does not move the drawn
   train off its track. Rebuilding the path on world anchors is engine work
   that changes the session digests, so it belongs with C3 and C5, not with
   the client.
8. **Painter order** in `raster2d` is fixed: terrain, water, track, footprints,
   trains, labels, overlays. Within a kind the order is world `z` descending,
   then `x`, then slot, so the order is total and the frame hash is stable.

## 3. Screens and panels

The original's window list (`Data/2D` `.win` names such as `tracklay`,
`StationDetail`, `TrainDetail`, `TrainBuy`, `Overview`, `Ledger`, `FileOpt`)
shows the shape of a full RT3 interface. M9 builds the subset its promise
needs. The others are listed so that later milestones slot in rather than
re-layout.

| ID | Screen / panel | M9 | Content (provenance) | Original counterpart |
|---|---|---|---|---|
| S1 | Launch | yes | choose installation (`RT3_HOME`), map, starting save, or resume a checkpoint; checks that the save belongs to the map (existing observer refusal); first-run help ([#107](https://github.com/diegoami/rt3engine/issues/107)) | `setup.win`, `FileRqst.win` |
| S2 | Main map view | yes | section 2 | `Game.win` |
| S3 | Top bar | yes | date and tick, run controls, speed, player cash, finished state; Save, Resume, Quit | `GameUppermost.win` |
| S4 | Tool palette | yes | Select, Lay track, Train (buy and dispatch), Undo; greyed placeholders for Station and Bulldoze labelled "not in this release" | `tracklay.win`, `StationPlace.win`, `Bulldoze.win` |
| S5 | Info panel: station | yes | name (decoded), station slot (decoded), attached track slot (decoded), building type (decoded), heading value (decoded; meaning per C1), orientation provenance (`declared` or `corroborated`, per object), **track alignment**: the angle between the station's axis and its attached piece, shown as aligned or not aligned with that angle (a probe relation, labelled `declared` until G2's test lands, `open` for a station with no attached piece), cargo rows (declared economy) | `StationDetail.win` |
| S6 | Info panel: train | yes | consist names (decoded or declared, per boot mode); **saved route**, read-only, as the save stored it (decoded stops and current index); **running schedule**, the declared schedule the session actually runs (stops, dwell, current stop), set by the player's `AssignSchedule` or by the boot rule; speed, distance, piece, stopped (declared movement). The two are shown apart and never merged | `TrainDetail.win` |
| S7 | Info panel: building / industry / city | yes | type and group (decoded), position (decoded), heading (decoded), city label (decoded raw label); production is out of M9 | `BuildingDetail.win` |
| S8 | Cargo list | yes | all 41 cargo states with labelled stock and price columns, a full list by keyboard ([#110](https://github.com/diegoami/rt3engine/issues/110)); declared economy | `Cargo.win` |
| S9 | Company strip | yes | cash, revenue, costs, trips, first profitable trip (declared accounting) | `CompanyDetail.win`, `Ledger.win` |
| S10 | Schedule / dispatch | yes | pick stops from the stations on the train's chain only, dwell, Dispatch (section 4, *Supported topology*) | `TrainDetail.win` route tab |
| S11 | Buy train | yes | locomotive and car names from the typed catalogue (decoded names; no price inferred, as in M6) | `TrainBuy.win` |
| S12 | Trip receipt | yes, as design | on arrival: fare, operating cost, net cash change, ticks elapsed (declared accounting) ([#111](https://github.com/diegoami/rt3engine/issues/111)) | none |
| S13 | Message line and toasts | yes | refusals with named reasons, hints, save and resume results (section 6) | `GameMessage.win` |
| S14 | Legend | yes | provenance styles (decoded, corroborated, declared orientation, declared extent, declared track), grade colours | none |
| S15 | Save / resume dialog | yes | section 5 | `FileOpt.win` |
| — | Newspaper, stock market, ledger detail, overview modes, editor, multiplayer | no | later milestones | `Newspaper.win`, `StockBuy.win`, `Overview.win`, `EditorPanel.win`, `multiplayer.win` |

### Layout (wide screen)

```text
+------------------------------------------------------------------------------+
| S3  [Save][Resume][Quit]   Mar 1830 · tick 1234   [|>][||][>|1][>|30] x4  $2,397 |
+------+-------------------------------------------------------+---------------+
| S4   |                                                       | S5/S6/S7      |
| Sel  |                 S2  map view, north-up                | info panel    |
| Track|         (Z2 game zoom: footprints, track, trains)     | label  value  |
| Train|                                                       |  [provenance] |
| Undo |                                                       |               |
| ---- |                                                       | S8 cargo /    |
| Stn ░|                                                       | S9 company    |
| Doz ░|                                                 [Z0]  | (tabs)        |
+------+-------------------------------------------------------+---------------+
| S13 message: "Refused: track crosses VictorianStationMed (declared extent)"  |
| S14 legend:  ── decoded   ┄┄ declared orientation   ▒ declared track   G/Y/R |
+------------------------------------------------------------------------------+
```

On a narrow screen (below 720 logical px) the tool palette becomes a bottom bar,
and S5–S9 become a bottom sheet over the map.

Visual mockups, schematic and drawn from synthetic data (no original imagery),
are in the owner-only artifact **"RT3 M9 client interface mockups"**
(<https://claude.ai/artifact/2Ki1pdHvochjdyuivJDhd8>): the main view at Z2
game zoom, laying track with grade feedback and a `CrossesFootprint` refusal,
and the narrow layout with a trip receipt. They illustrate this section and
sections 2 and 4; this document is the authority.

## 4. Interaction model

### Input events

The core consumes one event type for all hosts:

```text
InputEvent = PointerDown{id, world, button, t_ms} | PointerMove{id, world, t_ms}
           | PointerUp{id, world, t_ms} | Cancel | Key{key, mods}
           | Zoom{steps, anchor_world} | Pan{dx_world, dz_world}
```

The host maps mouse, wheel, keyboard and touch onto it (a pinch becomes `Zoom`,
a two-finger drag becomes `Pan`) and stamps pointer events with `t_ms` from its
own clock. **Gestures are recognised in `client-core`**, by a pure recogniser
that turns pointer events into `Click{world, count}`. A press and release
within 8 px is a click. A second click within 400 ms and 8 px of the first is
emitted as `Click{count: 2}`; the first is emitted as `Click{count: 1}` as soon
as it is released (both values declared). Because the timestamps arrive in the
events, recognition is deterministic. Tests drive the core with `InputEvent`
sequences, and C2's checks are such sequences matched against the exact order
list.

### Default bindings (declared)

| Action | Mouse / keyboard | Touch |
|---|---|---|
| Select / inspect | left click | tap |
| Pan | middle drag, or drag in Select; arrow keys | two-finger drag; one-finger drag in Select |
| Zoom | wheel; `+` / `-` | pinch; on-screen buttons |
| Track: add a vertex | click (press and release within 8 px) | tap |
| Track: commit the draft | double click; click on a snap target; `Enter` | double tap; tap on a snap target; Commit button |
| Cancel current tool step | `Esc`, right click | Cancel button |
| Undo last build | `Ctrl+Z`, Undo button (original feature, `RT3.lng` 2044/3451) | Undo button |
| Pause / resume | `Space` | top-bar button |
| Step 1 tick / 1 month | `.` / `,` | top-bar buttons |
| Rotate building | `[` `]` (original feature, `RT3.lng` 2208) | reserved; nothing is placeable in M9 |

### Tool state machine

```text
Select ──(Track tool)──▶ TrackIdle ──click: start──▶ TrackDrafting
                            ▲                         │ move: rubber band to the pointer,
                            │                         │   grade and refusal preview
                            │                         │ click (not on a snap target): add vertex, stay
                            │◀──Esc / Cancel──────────│
                            │                         │ commit (double click, click on a snap
                            │                         │   target, Enter, Commit button)
                            │                         ▼
                            │                   validate whole draft
                            │                    │ ok                     │ refused
                            │                    ▼                        ▼
                            │          BuildTrackPath appended    stays in TrackDrafting,
                            │          (end becomes the next      reason in S13,
                            │           start: TrackDrafting)     no order appended
   Select ──(Train tool)──▶ TrainPick ──pick train──▶ Schedule (S10) ──Dispatch──▶ AssignSchedule
                               └──Buy──▶ BuyTrain (S11) ──confirm──▶ BuyTrain ──▶ Schedule (S10)
   Select ──(Undo)──▶ RemoveLastBuild appended, or refusal
```

The tool acts on recognised clicks, and each gesture yields exactly one
outcome:

- **`Click{1}` away from a snap target** adds a vertex there.
- **`Click{2}`** commits the draft as it stands. The first click of the pair
  has already added its vertex at that point, so the draft ends there; the
  second click adds nothing.
- **`Click{1}` on a snap target** commits at once, with that end snapped, and
  the tool goes on drafting from the new end. A `Click{2}` that completes the
  same pair is **absorbed**: it neither commits again nor starts anything. A
  double click on a snap target therefore yields one commit.
- **`Enter` or the Commit button** commits like `Click{2}`. Touch users have
  the double tap and the Commit button, which appears in S4 while a draft
  exists.

Every transition that changes the session goes through an engine order. The
log stays the single source of truth; together with the order ticks of section
5, replay reproduces the session digest (C3, C5).

### Supported topology (declared)

**Superseded in part by #360:** the player's own track takes branches and closes
loops, and a train runs the shortest way
([track-branches-v1.md](evidence/track-branches-v1.md)). What follows still holds for
saved track.

The declared movement model runs a train on **one simple chain**: it rejects a
graph with any piece of degree above two, and one without exactly two ends
(`crates/engine/src/movement.rs`). The interaction respects that rather than
letting the player build what the engine cannot run:

- **Snap targets** are a chain end (a piece of degree one), and the
  **connection points** of a station with no attached track. A station
  attached to an interior piece is **not** a target, because joining there
  makes a junction.
- **The graph used.** Today the session's declared graph joins pieces by the
  origin rule (the values at `+12/+16/+20`,
  [rail evidence](evidence/rail-v1.md#declared-rule)). The measured corner
  edges ([footprint correction](evidence/rail-v1.md#measured-track-footprint-correction))
  give the same 60 joins on the populated fixture. That does not establish
  that the two agree in general. **Proposal:** snapping, topology checks and
  movement all use one graph, the corner-edge graph as a declared input. The
  C5 work either switches movement to it or asserts that both graphs agree on
  every fixture it runs; it does not snap on one graph and move on the other.
- **A station's connection points** (declared) are the two points on its
  axis (`local_x_axis(h)`, section 2), each at the footprint's declared
  half-length plus 8 world units from the anchor. They lie outside the
  footprint polygon. That makes a legal approach possible; it does not exempt
  the path, and every segment still goes through the crossing check, so a
  segment that reaches a connection point through the station is refused. Only
  the axis is needed, not the front: the probe supports the axis, and the
  points are drawn `declared` with the footprint.
- **A committed path** must have at least one snapped end. It extends a chain,
  joins two chain ends into one chain, or connects an unattached station. A
  path with no snapped end is refused (`Unconnected`). A path that ends on an
  interior piece is refused (`JunctionUnsupported`), and so is one that closes
  a chain into a loop (`LoopUnsupported`). These are limits of the declared
  model, stated as such in the message, not claims about the original.
- **A station is on a chain** if its decoded attached piece lies on it, or a
  committed path ended at one of its connection points. Only those stations
  are offered as stops (S10).

On the populated fixture, the saved line is one chain with its two passenger
stations on interior pieces (`rail-v1.md`, *Resolved train destinations*). The
fixture's sequence is in *End-to-end sequences* below. A new route to another
station needs a starting save with an unattached station (section 10, item 4).

### Laying track (declared model)

**What is original and what is ours.** The original lets the player click on a
track end and extend it (tutorial strings `RT3.lng` 3752–3757), colours track by
grade (2857), offers undo for track laying (2044, 3451), and refuses with named
messages, for example water at a track end (737) and water crossings before
suspension bridges (736). **None of its geometry rules are recovered**: grade
limits, curvature, costs and snapping are open (gaps G4 and G8). Everything
below is the engine's declared model, and the client labels it so (M9 promise).

1. **Start.** The first click snaps to the nearest snap target within 16 px
   (see *Supported topology*), or to the end of the player's previous path.
   With no snap the start is free, as in the original, but then the far end
   must snap (`Unconnected` otherwise). A start in water is refused
   (`InWater`, message by `RT3.lng` 737).
2. **Drafting.** While the pointer moves, the core keeps a **polyline draft**
   from the start through the pointer. It shows, live:
   - segment length in world units and in declared pieces (at most
     `BUILD_STEP_UNITS` = 30 units each, `crates/engine/src/orders.rs`);
   - grade from the decoded terrain sampler, coloured green, yellow or red at
     declared thresholds, **and printed as a percentage**, because colour is
     never the only channel;
   - a refusal preview. The first failing rule turns the band red, marks the
     offending point and names the reason in S13.
3. **Bends.** A click away from a snap target adds a vertex and continues. A
   turn sharper than a declared maximum per vertex is refused (`TooSharp`).
4. **Commit.** A commit gesture (bindings table) validates the whole polyline
   (rules below). On success it emits **one** `BuildTrackPath` for the path,
   appended to the log, and the end becomes the next start. On refusal nothing
   is appended and the draft stays editable.
5. **Undo** appends a `RemoveLastBuild` order. It is refused with
   `TrainOnTrack` if a scheduled train uses the segment, mirroring the
   original's refusal to bulldoze under a train (`RT3.lng` 423). The log stays
   append-only; undo is an order, not a truncation.

**Validation rules** (each refusal is a named reason, C2 and C5):

| Reason | Rule (declared unless stated) |
|---|---|
| `OutsideMap` | any point outside the decoded terrain grid |
| `InWater` | start or end on water. Declared point rule: a point is water if any corner of the sampler's triangle under it is water by the terrain PNG's rule (height 0 or NaN, [terrain evidence](evidence/gmp-terrain-v1.md#2d-png-render)), so a cell with mixed corners counts as water on each triangle that touches a water corner |
| `CrossesFootprint{slot, type, provenance}` | a segment intersects a building footprint polygon. The polygon's orientation is the one C1 corroborates, or carries `declared` (C5); its extent is declared until G3 |
| ~~`TooSteep{grade}`~~ | removed by milestone 10 claim C6 (2026-12-17): the grade is measured and banded, never refused ([m10-grade-v1.md](evidence/m10-grade-v1.md)) |
| `TooSharp{angle}` | a declared maximum turn per vertex |
| `TooShort` / `TooLong` | path length outside `MIN_TRACK_LENGTH ..= MAX_TRACK_LENGTH` (`orders.rs`) |
| `SelfOverlap` | the polyline crosses itself |
| `Unconnected` | neither end snaps to a target (*Supported topology*) |
| `JunctionUnsupported` | an end meets an interior piece; the declared movement model runs one chain |
| `LoopUnsupported` | the path would close a chain into a loop |
| `NoCompany` | no player company in the session (original feature, `RT3.lng` 335) |

**Engine consequence (C5 work, recorded here, not designed further).** Today
`Order::BuildTrack {from_slot, to_slot, length}` builds a straight declared run
along a synthetic axis (`orders.rs`). The interaction above needs a **declared
world-space path order**, `BuildTrackPath {points, joins}`, which
`DeclaredTrack` would turn into pieces along the polyline and join to the graph
at snapped ends. Footprint, water and topology checks then live in the engine's
validator, so replay re-validates them. The route package left this choice to
slice design (*Common*, item 2). **Recommendation: the polyline order.** The
slot-to-slot order cannot route around a building, so C5's crossing refusal
would leave the player no legal path whenever a building sits on the straight
line.

### Dispatch

The Train tool selects a train, from the save or bought (S11). S10 lists only
the stations on one chain (*Supported topology*). The player picks at least two
of them in order, sets the dwell (the declared dwell, default 5 ticks) and
presses Dispatch. The existing rule that building track or buying a train clears
the schedule (`orders-v1.md`) is shown as a warning before the order, never
discovered afterwards. The first arrival opens the trip receipt (S12).

**Engine consequence (C5 work).** Today `Order::AssignSchedule {dwell_ticks}`
takes its two stops from the built track's endpoints (`orders.rs`). Dispatch
as designed needs `AssignSchedule {train, stops, dwell_ticks}`. The stops are
station slots on one chain, each placed by its distance along that chain, and
the train is bound to that chain and starts at the first stop. Refusals:
`StopNotOnChain`, `StopsOnDifferentChains`, `TooFewStops`, `UnknownTrain`.

### End-to-end sequences (for C2 and C5 tests)

**Synthetic scenario**, with two unattached stations A and B and no track:

1. Track tool; `Click{1}` on A's east connection point A₁ (starts, snapped);
   `Click{1}` at a free point V (adds a vertex); `Click{1}` on B's west
   connection point B₀ (snap target: commits), then the absorbed `Click{2}` of
   the same double click →
   `BuildTrackPath {points: [A₁, V, B₀], joins: [station A, station B]}`,
   with no `CrossesFootprint`. The scenario places V so that both segments
   approach their connection points from outside and clear both station
   polygons. An endpoint outside a footprint is not enough on its own: a
   segment that reaches A's east point from the west passes through A, and the
   segment rule refuses it.
2. Train tool; Buy; choose a locomotive and cars → `BuyTrain {…}`.
3. S10 offers A and B (both on the new chain); pick A then B, dwell 5;
   Dispatch → `AssignSchedule {train: 1, stops: [A, B], dwell_ticks: 5}`.
4. Play; on arrival at B the receipt (S12) shows fare, cost and net.

The order list after step 3 is exactly those three orders, in that order. The
mirror case, a path with no snapped end, yields `Unconnected` and no order;
dispatch with a stop not on the chain yields `StopNotOnChain`. A variant ends
the path with `Click{1}` at V₂ away from any target, then `Click{2}`, then
`Enter`. It yields one `BuildTrackPath` ending at V₂, and the `Enter` commits
nothing, since the draft from V₂ is empty.

**Populated fixture (C6 candidate)**, one chain with Bath and Gloucester on
interior pieces and the saved player train:

1. Track tool; `Click{1}` on the chain end beyond Gloucester (snaps); `Click{1}`
   at V; `Click{2}` → one `BuildTrackPath` extending the chain. As in M6,
   building clears the running schedule, and the warning says so first.
2. Train tool; pick the saved train; S10 offers Bath and Gloucester (both on
   the chain); dwell 5; Dispatch →
   `AssignSchedule {train: saved, stops: [Bath, Gloucester], dwell_ticks: 5}`.
3. Play past one arrival; Save; Quit; Resume. The resumed digest equals the
   saved one, and continuing matches the uninterrupted run (C3's check).

The extension carries no traffic of its own, because no new station can be
built in M9. Whether this is a meaningful C6 session is the owner's question
in section 10, item 4.

## 5. Run controls, save, resume, quit

- **Run controls** reuse the observer's declared controls: start, pause, step
  `n` ticks (1 and 30 on buttons), speed 1–120 ticks per second. **Finished is a
  visible state**: when the session's horizon is reached the clock shows
  "finished", Play is disabled, and two choices are offered: **Extend
  horizon** and **New session**. The observer's Reset control is **not**
  offered in the client. This is the lesson of
  [#108](https://github.com/diegoami/rt3engine/issues/108).
- **One horizon, in months, bounds clock and economy together.** Before
  #147 the session held two bounds: the clock stopped at `horizon_ticks`
  (months × ticks per month), and the economy stepped a month only while its
  month was below `rules.months`, so raising only the tick bound would have
  let the clock run while the economy stayed frozen in its last month. The
  engine now holds one month count, `horizon_months`, from which both bounds
  derive: the clock may step to `horizon_months × ticks_per_month`, and the
  economy steps every month below `horizon_months`. **No horizon** means
  both are unbounded (up to `u32::MAX` months); making it the default for
  play unless the launch screen sets one is client work. The canonical
  session text carries `horizon_months` (or "none")
  ([session-digest-v1.md](evidence/session-digest-v1.md)).
- **Extend horizon is an order.** The horizon is session state, so raising it
  appends `SetHorizon {months}` to the log, with its `at_tick` like any order.
  It raises both bounds at once. Replay applies it at that tick, before stepping
  past the old bound, so replay and the live run reach the same tick, month and
  digest. The order count rises, so Quit sees the extension as unsaved. The
  horizon in force is the boot horizon, changed only by `SetHorizon` orders;
  the checkpoint records it with the session tick. Refusal: `HorizonNotRaised`
  if `months` is not above the current horizon.
- **New session never rewinds a log.** It asks Save, Discard or Cancel for the
  current session, then boots again from the starting save with a fresh order
  log and checkpoint, starting at tick 0. Replay therefore only ever steps
  forward. Check: after New session, the new log starts empty at tick 0, and
  the previous checkpoint still resumes to its own digest.
- **Time is part of the log.** Run controls are not orders, but their effect
  is recorded: every order line carries `at_tick`, the session tick at which it
  was applied, and the checkpoint records the session tick at save. Replay
  starts from the boot state, steps the deterministic session to each order's
  `at_tick`, applies the order, and finally steps to the checkpoint's tick. A
  stretch of play with no orders is therefore reproduced by the checkpoint's
  tick alone. This is the mechanism C3's resumed-versus-uninterrupted digest
  check exercises.
- **The digest covers order-derived state.** The session snapshot digest (C3)
  must distinguish every accepted order's effect, not only the clock, the
  companies, the trains, the economy and the AI next-start counters that
  `Session::state_line` covers today (session version 3, which also hashes
  the horizon and each applied session order with its tick,
  [session-digest-v1.md](evidence/session-digest-v1.md)): the player's
  declared track paths, bought consists, and each train's chain binding
  and running schedule (stops, dwell). Check: two sessions that differ only
  in one accepted `BuildTrackPath`, saved at the same tick before any
  dispatch, have different digests; a replay whose log drops or alters
  that order fails digest verification before the train moves. Tracked
  with G12
  ([#147](https://github.com/diegoami/rt3engine/issues/147)).
- **Save** writes the joined checkpoint and the order log **transactionally**
  (C3, [#112](https://github.com/diegoami/rt3engine/issues/112)) into the
  user's data directory, never into `RT3_HOME`. The toast shows the session
  digest's first 12 hex digits and the tick. The original's own save is not
  written (milestone 13).
- **Quit** asks Save, Discard or Cancel when the session differs from the last
  save: its tick or its order count is not the saved one. Running a trip
  without a new order therefore also counts as unsaved.
- **Resume** (S1 or S15) lists checkpoints with map, tick, game date and digest
  prefix. After loading it shows the digest again, so the player can see that
  resume is bit-for-bit. This toast is a player-facing aid only. The claim's
  checks are C3's own: a resumed run against the uninterrupted run's session
  digest, the perturbation tests, and the fault-injection tests for
  interrupted writes (`milestones.md`, C3). Refusals are named:
  `CheckpointCorrupt`, `CheckpointVersion`, `LogMismatch` (the #112 case),
  `MapMismatch`, `InstallMissing`.
- View state (pan, zoom, selection, tool) is **not** part of the session digest.
  It is saved beside the checkpoint as a convenience and is ignored by replay.

## 6. Messages, refusals and text

- Every refusal is an enum value in `client-core` or the engine, never a
  formatted string. The message line renders it. Tests assert the enum.
- Text comes from `RT3.lng` at run time where the original has an equivalent
  string, and the client keeps an `id → reason` table. Examples: 737 for
  `InWater`, 335 for `NoCompany`, 423 for `TrainOnTrack`. Reasons the original
  does not express, such as `CrossesFootprint`, every `declared` badge and the
  digest toast, use the client's own English strings, marked as such in the
  table. Copies of original strings are never committed. The table is `client_core::messages::TABLE` (#144).
- Messages name the object, its type and its provenance, for example "track
  crosses VictorianStationMed (declared extent)". The player can then tell an
  engine rule from an uncertain decode.

## 7. Accessibility and readability

Adopted from [#109](https://github.com/diegoami/rt3engine/issues/109) and
general practice, as design rules for the client:

- UI scale follows the OS DPI and a user setting (100–200%); the minimum body
  text is 14 logical px.
- Text and essential glyphs keep a contrast of at least 4.5:1 against their
  background. Track and footprint styles are checked against both the lightest
  and the darkest terrain shade.
- Colour is never the only channel: grade shows a percentage, provenance uses
  line style plus a badge, and refusals show an icon plus text.
- Every action is reachable by keyboard, with visible focus. Panels and the
  cargo list are keyboard-navigable, and focus survives the next state poll
  (#110's acceptance).
- No horizontal scrolling at 360 logical px wide (#109's acceptance carried
  over).

## 8. Dispositions of #107–#111

| Issue | Kind | Disposition | Reason |
|---|---|---|---|
| [#107](https://github.com/diegoami/rt3engine/issues/107) first-run guidance | proposal | **Adopt in the client** as S1's first-run help (pick the installation, then a map and a matching save, what success looks like, what to do if the save has no usable track). **The README part stays #107's own documentation task**, done when the client exists to describe | M9's promise is a player using the client; the README should point at it, and doing that before the client lands would describe something not built |
| [#108](https://github.com/diegoami/rt3engine/issues/108) observer stays running | defect | **Stays open as an observer defect**, fixed on its own; **the client adopts the lesson**: finished is a state (section 5) | a defect in a shipped surface is not a design proposal; the client must not repeat it |
| [#109](https://github.com/diegoami/rt3engine/issues/109) readability | proposal | **Adopt as client design rules** (section 7); **defer the observer change**, which is not the M9 surface | the same rules serve both surfaces, but M9 gates the client |
| [#110](https://github.com/diegoami/rt3engine/issues/110) cargo inspection | proposal | **Adopt in S8** (full list, labelled stock and price, keyboard reachable); **defer the observer change** | as #109 |
| [#111](https://github.com/diegoami/rt3engine/issues/111) first-trip receipt | proposal | **Adopt as design element S12**, and offer it to the owner as an optional aid for C6 (below). Not a claim unless the owner adds one. **Update 2026-12-07:** the owner asked for it in the observer, and it is there (`docs/evidence/observer-v1.md`, *Dispatch and the trip receipt*); the client's S12 is still design | it gives the owner's session a concrete, checkable moment (receipt against the headless run) without changing the gate |

## 9. Screen and state inventory for C2, C4 and C5

The tests the claims name can be written against these entries. **This table
is a map from the design to the claims' checks, not a shorter acceptance
list:** each claim's full check is the one `milestones.md` fixes, and the rows
below point to it.

| Entry | Claim | Testable as |
|---|---|---|
| `InputEvent` sequences → order list | C2 | the end-to-end sequence of section 4 → exactly `BuildTrackPath`, `BuyTrain`, `AssignSchedule` in that order; click on a chain end, click (vertex), `Enter` → one `BuildTrackPath` with its first point snapped; the same with the Commit button and with a double tap; Esc mid-draft → no order |
| Each refusal reason in section 4 | C2, C5 | a sequence that triggers it → that enum and no order appended, and the tool stays in the state it was in: a refused start (`InWater`, or `OutsideMap` on the first click) leaves `TrackIdle` with no draft; a refused vertex (`TooSharp`) leaves `TrackDrafting` without that vertex; a refused commit leaves `TrackDrafting` with the draft unchanged |
| Saved train on its track | C4 | fixture-free, through the normal path from `Movement` state to the snapshot to the scene builder: two 30-unit square pieces centred at world `(10, 100)` and `(40, 100)`, sharing the edge `x = 25`, so their legacy tuples' third values (the first corners' `x`, −5 and 25) average 10, far from `z = 100`. At `fraction` 0.5 the train is drawn at `(25, 100)`; a renderer that reads the movement point as `[x, y, z]` draws it at `(25, 10)` and fails. Also: at the path's end the pose is the last piece's centre; a pair with no shared edge draws the straight declared segment with its badge. Install-backed (self-skips without `RT3_HOME` and `RT3_TRACK_SAVE`): on the populated save, the saved player train at several ticks is drawn inside the union of the quads of its two segment pieces (section 2, item 7) |
| `CrossesFootprint` with a rotated footprint | C5 | synthetic footprint at a non-multiple of 90°: a path that clears the **unrotated** footprint (the same rectangle at heading 0) but hits the rotated polygon is refused, and the mirror case passes. This catches a picker that ignores heading |
| Undo | C2, C5 | build then undo → `RemoveLastBuild` appended; the session digest equals the digest before the build, and the log keeps both orders (if the joined digest is made to cover the order count, the test asserts that instead and says so); undo under a scheduled train → `TrainOnTrack` |
| Topology refusals | C2, C5 | path ending on an interior piece → `JunctionUnsupported`; closing a loop → `LoopUnsupported`; no snapped end → `Unconnected` |
| Dispatch | C2 | Train tool → pick train → two stops on its chain → Dispatch → exactly `AssignSchedule{train, stops, dwell_ticks}`; a stop off the chain → `StopNotOnChain` |
| Scene from the C4 synthetic scenario | C4 | C4's check as `milestones.md` fixes it: the committed synthetic scenario file (small heightfield, two oriented footprints with one at a non-multiple of 90°, a track, a train); its frame hash against the committed golden hash; moving the footprint, the track and the train in turn changes the hash each time; the test needs no private fixtures and cannot skip; the same offscreen hash on the owner's Windows host, with the live-window screenshot, in `docs/evidence/m9-windows-run.md`. The design adds that each scene element carries its provenance |
| Provenance styles | C4 | a footprint tagged declared renders differently from the same footprint tagged corroborated (hash differs), so a renderer that drops the tag fails |
| Save → quit → resume | C3, C6 | in the client: the digest after resume equals the digest at save, and the toast shows it. This is a UI check; C3's own checks (resumed against uninterrupted run, the perturbation tests, fault injection) are what meet the claim |
| Extend horizon | C3 | run to the horizon, Extend horizon (appends `SetHorizon {months}`), step past the old bound by at least one month boundary: **the economy month advances past the old bound** and the session text differs from a run that stopped there; save, quit, resume: the resumed tick, month and digest equal the live run's; Quit right after an extension prompts; replay from boot passes the old bound; an unbounded session advances the economy month at every month boundary |
| Time in the log | C3 | save at tick *t* after a stretch with no orders; replay reaches tick *t* and the same digest; Quit after unsaved ticks prompts |
| Digest covers orders | C3, C5 | two sessions differing only in one accepted path, at the same tick before dispatch, have different digests; a log with that order dropped or altered fails replay |
| New session | C3 | after New session the log is empty at tick 0, and the old checkpoint still resumes to its digest |
| Gesture recognition | C2 | timestamped pointer events → `Click{1}`, `Click{2}`; a double click on a snap target yields one commit; a double click away from targets yields one commit ending at that point |
| Finished state | (design) | stepping to the horizon → state `Finished`, Play disabled |

## 10. Proposed claim adjustments (for the owner; not applied)

None of these is applied. Each would be a dated change to `docs/milestones.md`
in its own reviewed pull request, decided by the owner. The recommended default
for every item is to leave the claim as it is, unless noted.

1. **C1, "zero direction".** The probe in the gaps register (G1/G2) supports
   the turning sense and the axis modulo π through the station–track relation;
   it is a probe, not evidence. It cannot fix the front. *Proposal:* state in C1 that "zero direction"
   means the full heading modulo 2π, including which way the model faces.
   Otherwise the turning-sense evidence alone could be read as meeting it.
   *Recommended:* make this clarification. It tightens C1 and does not weaken
   it.
2. **C4 and C5, footprint extent.** Both claims speak of footprints, but the
   per-type extent is undecoded (G3). *Proposal:* say that extent carries its
   own `declared` tag until decoded, separate from orientation. *Recommended:*
   make this clarification, because otherwise a reviewer cannot tell whether a
   declared extent meets C4.
3. **C5, the order shape.** C5 does not name the order. The polyline order of
   section 4 is design, not a claim. *Recommended:* no change.
4. **C6, the starting scenario.** Stations are not buildable in M9, and the
   populated fixture's two stations are already joined by track. *Open question
   for the owner:* which starting save gives a meaningful "lay track" step? For
   example, a save with two unconnected stations, or laying a second line
   beside the existing one. *Recommended:* the owner names the scenario before
   C6 is scheduled. This choice is outside any claim's text.
5. **#111 receipt as a C6 aid.** *Proposal:* the owner's C6 record includes
   one trip receipt checked against the headless run. *Recommended:* optional;
   no claim change.
