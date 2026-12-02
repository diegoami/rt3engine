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
- Map rotation in 90° steps is an original feature (`RT3.lng` 1803/1804). It
  is **deferred**: M9 is north-up only, which keeps the golden hash and picking
  simple.

### Zoom levels (declared, tuned in the owner's C6 session)

Zoom is stated in pixels per terrain cell (92 world units). Levels are integers,
so `raster2d` stays integer-exact.

| Level | px per cell | Use | Drawn |
|---|---|---|---|
| Z0 Overview | fit to window (1 or 2) | whole map, jump by click (the original's radar area, `RT3.lng` 1783) | shaded terrain, water, city dots and labels, the player's track as lines |
| Z1 Region | 8 | route planning | adds track quads, station markers, trains as dots |
| **Z2 Game** (default) | 32 | **most play** (owner steering) | adds oriented footprints of all buildings, trains as consists, grade colours while laying |
| Z3 Close | 64 | precise laying near buildings | adds footprint outlines with provenance badges, piece boundaries |

At Z2 a decoded track piece (about 34 world units,
[rail evidence](evidence/rail-v1.md)) is about 12 px long, and a terrain cell is
32 px. The renderer never resamples terrain finer than its cells: at Z2 and Z3
it shades each cell by the bilinear plane the height sampler uses (decoded
triangle split, [cities evidence](evidence/gmp-cities-v1.md#position-on-the-terrain-grid)),
in integer steps.

### How orientation is drawn

These rules are the C4 display rule and the C5 refusal geometry.

1. **Heading convention.** The client turns a stored heading `h` (the Y value
   of the marker's rotation block, taken modulo 2π) into a direction with one
   function, `local_x_axis(h) = (cos h, −sin h)` in world `(x, z)`. On the
   north-up screen, positive `h` turns clockwise. The convention is the one
   traced statically for city markers
   ([rotation axis follow-up](evidence/gmp-cities-v1.md#rotation-axis-and-application-order)).
   A probe over 205 station buildings (see the gaps register, G1/G2) found each
   station's local X axis parallel to its attached track piece in 202 cases.
   That supports the turning sense and the axis modulo π. **It does not fix
   the front, that is, which way along that axis a building faces.**
   C1 is the claim that closes this.
2. **Until C1 is met, every footprint is drawn `declared`:** dashed outline,
   no front marker, and a "declared orientation" entry in the legend. The
   footprint is drawn symmetric about its axis, so the unknown front cannot
   show as a wrong-facing building.
3. **After C1**, footprints are drawn solid, and the front gets a small notch on
   the corroborated side. The single conversion function changes; nothing else
   does.
4. **Footprint extent.** A type's footprint size is not decoded: the
   building-type grid is a measured lead only, gap G3. Until it is decoded,
   extents come from a declared per-family table (house, station small, medium
   and large, service tower or maintenance, industry, port), and the outline
   carries a second badge: "declared extent". Orientation and extent are
   labelled separately because they will be corroborated at different times.
5. **Stations** are buildings in the marker stream. Each is drawn at its
   building marker, joined through the decoded link station record → building
   slot ([rail evidence](evidence/rail-v1.md#station-database-links)). Its
   attached track piece is highlighted when the station is selected. "Parallel
   to its track" is then a property the client can **show** for existing
   stations; the client does not impose it. Building stations is out of M9.
6. **Track from the save** is drawn as the decoded corner quads of each piece
   (the four corner triples at `+20…+56`,
   [footprint correction](evidence/rail-v1.md#measured-track-footprint-correction)),
   so curves and angles appear as the original stored them. **Track laid by the
   player** is the engine's declared model and is drawn in a distinct declared
   style: a centre line with a hatched band. The legend says it is not the
   original's geometry (M9 promise).
7. **Trains** are drawn from the session snapshot: piece and position from
   the declared movement model ([movement evidence](evidence/movement-v1.md)).
   A consist is a chain of rectangles along the track centre line, the
   locomotive first, and carries the declared badge in the legend.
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
| S5 | Info panel: station | yes | name (decoded), station slot (decoded), attached track slot (decoded), building type (decoded), heading value (decoded; meaning per C1), cargo rows (declared economy) | `StationDetail.win` |
| S6 | Info panel: train | yes | consist names (decoded or declared, per boot mode), route stops (decoded), current stop, speed, distance, piece, stopped (declared movement) | `TrainDetail.win` |
| S7 | Info panel: building / industry / city | yes | type and group (decoded), position (decoded), heading (decoded), city label (decoded raw label); production is out of M9 | `BuildingDetail.win` |
| S8 | Cargo list | yes | all 41 cargo states with labelled stock and price columns, a full list by keyboard ([#110](https://github.com/diegoami/rt3engine/issues/110)); declared economy | `Cargo.win` |
| S9 | Company strip | yes | cash, revenue, costs, trips, first profitable trip (declared accounting) | `CompanyDetail.win`, `Ledger.win` |
| S10 | Schedule / dispatch | yes | pick stops from existing stations, dwell, Dispatch (section 4) | `TrainDetail.win` route tab |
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
InputEvent = PointerDown{id, world, button} | PointerMove{id, world}
           | PointerUp{id, world} | Cancel | Key{key, mods}
           | Zoom{steps, anchor_world} | Pan{dx_world, dz_world}
```

The host maps mouse, wheel, keyboard and touch onto it (a pinch becomes `Zoom`,
a two-finger drag becomes `Pan`). Tests drive the core with `InputEvent`
sequences, and C2's checks are such sequences matched against the exact order
list.

### Default bindings (declared)

| Action | Mouse / keyboard | Touch |
|---|---|---|
| Select / inspect | left click | tap |
| Pan | middle drag, or drag in Select; arrow keys | two-finger drag; one-finger drag in Select |
| Zoom | wheel; `+` / `-` | pinch; on-screen buttons |
| Cancel current tool step | `Esc`, right click | Cancel button |
| Undo last build | `Ctrl+Z`, Undo button (original feature, `RT3.lng` 2044/3451) | Undo button |
| Pause / resume | `Space` | top-bar button |
| Step 1 tick / 1 month | `.` / `,` | top-bar buttons |
| Rotate building | `[` `]` (original feature, `RT3.lng` 2208) | reserved; nothing is placeable in M9 |

### Tool state machine

```text
Select ──(Track tool)──▶ TrackIdle ──press──▶ TrackDrafting ──release/click──▶ TrackValidated
   ▲                        ▲  │                 │  ▲ move: rubber band,          │
   │                        │  └──Esc────────────┘  │ grade + refusal preview     │ commit
   │                        │                       └──────(refused: stays,       ▼
   │                        └──────────────────────────── reason shown)    order appended
   │                                                                      (BuildTrack…), chain
   │                                                                      continues from the end
   ├──(Train tool)──▶ TrainPick ──click train──▶ Schedule(S10) ──Dispatch──▶ order appended
   │                     └──"Buy"──▶ BuyTrain(S11) ──confirm──▶ order appended ──▶ Schedule
   └──(Undo)──▶ order appended (RemoveLastBuild) or refusal
```

Every transition that changes the session goes through an engine order. The
log stays the single source of truth, and replay reproduces the session digest
(C3, C5).

### Laying track (declared model)

**What is original and what is ours.** The original lets the player click on a
track end and extend it (tutorial strings `RT3.lng` 3752–3757), colours track by
grade (2857), offers undo for track laying (2044, 3451), and refuses with named
messages, for example water at a track end (737) and water crossings before
suspension bridges (736). **None of its geometry rules are recovered**: grade
limits, curvature, costs and snapping are open (gaps G4 and G8). Everything
below is the engine's declared model, and the client labels it so (M9 promise).

1. **Start.** The press snaps to the nearest of, within 16 px: an existing
   track end (a piece edge with degree 1 in the decoded graph), a station's
   attached piece, or the end of the player's previous segment. With no snap
   the start is free, as in the original. A start in water is refused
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
3. **Bends.** A click adds a vertex and continues. A turn sharper than a
   declared maximum per vertex is refused (`TooSharp`). Double click, or
   release on a snap target, finishes.
4. **Validate and commit.** The core validates the whole polyline (rules below).
   On success it emits **one** order for the path, appended to the log, and
   chains: the end becomes the next start.
5. **Undo** appends a `RemoveLastBuild` order. It is refused with
   `TrainOnTrack` if a scheduled train uses the segment, mirroring the
   original's refusal to bulldoze under a train (`RT3.lng` 423). The log stays
   append-only; undo is an order, not a truncation.

**Validation rules** (each refusal is a named reason, C2 and C5):

| Reason | Rule (declared unless stated) |
|---|---|
| `OutsideMap` | any point outside the decoded terrain grid |
| `InWater` | start or end on a water cell, using the renderer's water rule (height 0 or NaN, [terrain evidence](evidence/gmp-terrain-v1.md#2d-png-render)) |
| `CrossesFootprint{slot, type, provenance}` | a segment intersects a building footprint polygon. The polygon's orientation is the one C1 corroborates, or carries `declared` (C5); its extent is declared until G3 |
| `TooSteep{grade}` | a declared maximum grade between consecutive samples |
| `TooSharp{angle}` | a declared maximum turn per vertex |
| `TooShort` / `TooLong` | path length outside `MIN_TRACK_LENGTH ..= MAX_TRACK_LENGTH` (`orders.rs`) |
| `SelfOverlap` | the polyline crosses itself |
| `NoCompany` | no player company in the session (original feature, `RT3.lng` 335) |

**Engine consequence (C5 work, recorded here, not designed further).** Today
`Order::BuildTrack {from_slot, to_slot, length}` builds a straight declared run
along a synthetic axis (`orders.rs`). The interaction above needs a **declared
world-space path order**, `BuildTrackPath {points, joins}`, which
`DeclaredTrack` would turn into pieces along the polyline and join to the graph
at snapped ends. Footprint and water checks then live in the engine's
validator, so replay re-validates them. The route package left this choice to
slice design (*Common*, item 2). **Recommendation: the polyline order.** The
slot-to-slot order cannot route around a building, so C5's crossing refusal
would leave the player no legal path whenever a building sits on the straight
line.

### Dispatch

The Train tool selects a train, from the save or bought (S11). S10 lists the
existing stations. The player picks at least two stops, sets the dwell (the
declared dwell, default 5 ticks) and presses Dispatch, which appends
`AssignSchedule`. The existing rule that building track or buying a train clears
the schedule (`orders-v1.md`) is shown as a warning before the order, never
discovered afterwards. With the declared stops shown on the map, the first
arrival opens the trip receipt (S12).

## 5. Run controls, save, resume, quit

- **Run controls** reuse the observer's declared controls: start, pause, step
  `n` ticks (1 and 30 on buttons), speed 1–120 ticks per second. **Finished is a
  visible state**: when the session's horizon is reached the clock shows
  "finished", Play is disabled, and the reset or continue choice is offered.
  This is the lesson of
  [#108](https://github.com/diegoami/rt3engine/issues/108). A play session has
  no horizon unless the launch screen sets one.
- **Save** writes the joined checkpoint and the order log **transactionally**
  (C3, [#112](https://github.com/diegoami/rt3engine/issues/112)) into the
  user's data directory, never into `RT3_HOME`. The toast shows the session
  digest's first 12 hex digits and the tick. The original's own save is not
  written (milestone 13).
- **Quit** with unsaved orders asks Save, Discard or Cancel.
- **Resume** (S1 or S15) lists checkpoints with map, tick, game date and digest
  prefix. After loading it shows the digest again, so the player can see that
  resume is bit-for-bit (C3, C6). Refusals are named:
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
  table. Copies of original strings are never committed.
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
| [#111](https://github.com/diegoami/rt3engine/issues/111) first-trip receipt | proposal | **Adopt as design element S12**, and offer it to the owner as an optional aid for C6 (below). Not a claim unless the owner adds one | it gives the owner's session a concrete, checkable moment (receipt against the headless run) without changing the gate |

## 9. Screen and state inventory for C2, C4 and C5

The tests the claims name can be written against these entries.

| Entry | Claim | Testable as |
|---|---|---|
| `InputEvent` sequences → order list | C2 | track: press on a track end, two clicks, double click → exactly one `BuildTrackPath`, its points snapped; Esc mid-draft → no order |
| Each refusal reason in section 4 | C2, C5 | a sequence that triggers it → that enum, no order appended, the state stays `TrackDrafting` |
| `CrossesFootprint` with a rotated footprint | C5 | synthetic footprint at a non-multiple of 90°: a path that clears the axis-aligned box but hits the rotated polygon is refused, and the mirror case passes. This catches a picker that ignores heading |
| Undo | C2, C5 | build then undo → `RemoveLastBuild` appended; the session digest equals the digest before the build, and the log keeps both orders (if the joined digest is made to cover the order count, the test asserts that instead and says so); undo under a scheduled train → `TrainOnTrack` |
| Dispatch | C2 | Train tool → pick train → two stops → Dispatch → exactly `AssignSchedule{stops, dwell}` |
| Scene from the C4 synthetic scenario | C4 | the scene list holds terrain, two oriented footprints (one at a non-multiple of 90°), a track and a train, each with its provenance; `raster2d` hash equals the golden hash |
| Provenance styles | C4 | a footprint tagged declared renders differently from the same footprint tagged corroborated (hash differs), so a renderer that drops the tag fails |
| Save → quit → resume | C3, C6 | digest after resume equals digest before save; the toast shows it |
| Finished state | (design) | stepping to the horizon → state `Finished`, Play disabled |

## 10. Proposed claim adjustments (for the owner; not applied)

None of these is applied. Each would be a dated change to `docs/milestones.md`
in its own reviewed pull request, decided by the owner. The recommended default
for every item is to leave the claim as it is, unless noted.

1. **C1, "zero direction".** The probe in the gaps register (G1/G2) shows that
   the station–track relation fixes the turning sense and the axis modulo π.
   It cannot fix the front. *Proposal:* state in C1 that "zero direction"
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
