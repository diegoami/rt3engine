# Milestone 9 — rendering-route design package

Prepared 2026-12-02 for the owner decision required by
[decision 0001](decisions/0001-founding-decisions.md) (item 2) and
[milestones](milestones.md) (selection rule 3). **This package decides
nothing.** The engine stays headless-first until the owner records the route
(`docs/decisions/0005-…`, to be written by the owner's act). Everything below is
grounded in the repository at `a35df8f` and the local installation; claims
about the original's internals that are not in `docs/evidence/` are marked
*unverified*.

## The question

The first playable slice (milestone 9) must let the owner **lay track
interactively, run trains on an original map, and save/resume**, on the actual
native client. Which presentation route carries that slice?

- **Route A — native 3D first.** A wgpu-class renderer drawing the terrain mesh,
  the original's 3D models and textures, with a perspective camera.
- **Route B — 2D first.** A native desktop window drawing a top-down map from
  decoded data (terrain heightfield shading, declared glyphs for track, trains,
  cities, stations), with the same input and save/resume path. A 3D renderer
  stays a later, separate presentation layer.

- **Route C — isometric (RT2-style) on the 3D layer.** A fixed orthographic
  camera preset (about 30° elevation, 45° azimuth) over the same wgpu scene as
  Route A, so the look the owner remembers from Railroad Tycoon 2 (RT1 was
  2D, RT2 isometric, RT3 full 3D) is reached without a free perspective camera.
  It starts with untextured, oriented building footprints and extruded
  volumes, and gains real `.3dp` meshes when that decoder exists. The same
  presentation layer later unlocks the free 3D camera (end target).

Browser play is a stretch goal for any route and never a gate (decision
0001, item 3).

**Owner statements recorded here (2026-12-02, conversation, not yet a
decision record):** the end target is 3D; most play is zoomed in, so the
slice must read well at game zoom; building orientation matters (a station sits
parallel to the track, buildings never overlap, track never crosses a
building); buildings are sparse and varied (industries, houses, stations);
and **the owner plays on a native Windows build**, not WSLg. The owner also states that a 2D view is worth building under any route, as an alternative view that may ship in the final game (browser and mobile reach, a map/overview mode); the 2D layer is therefore a product feature, not throwaway work, and Route A's "throwaway" row applies only to a view that is later removed.

## What the repository already has (facts)

| Area | State | Source |
|---|---|---|
| Terrain heightfield | Decoded for every v9701 map, rendered north-up as an 8-bit RGB PNG | `crates/rt3-kit/src/render.rs`, `docs/evidence/gmp-terrain-v1.md` |
| Cities and buildings | Structural records decoded; semantics not claimed | `docs/evidence/gmp-cities-v1.md` |
| Rail data | Track graph from a *declared* connectivity rule; piece orientation/endpoint fields, station-to-path link **open** | `docs/evidence/rail-v1.md`, issue #62 |
| Simulation | Fixed-tick session, orders with order log and checkpoints, deterministic replay | `engine::session`, `engine::orders`, `docs/evidence/orders-v1.md` |
| Observer | Loopback browser page over a live session (read-only plus run controls) | `crates/rt3ctl/src/observe_cmd.rs`, `docs/evidence/observer-v1.md` |
| Save | Original save **read** (M8); native checkpoints; no original save write | `docs/evidence/save-entry-v1.md` |
| 3D assets | `Data/3D` (all seven archives): 3,459 `.3dp` model entries (`rt3_3DPF` 2,834, `rt3_3DPW` 401, `rt3_Expansion` 224), 1,823 DDS textures (DXT-compressed by inspection), 231 TGA; PK4 container read; **no `.3dp` decoder, no DDS decoder and no `.3dp` format evidence**. `Data/Shaders/*.g` exist and are unread | `docs/evidence/pk4-format-v1.md`; per-extension counts reproduced by `rt3ctl pk4 list --archive <file>` over each `Data/3D/*.PK4` (not a committed artifact) |
| 2D assets | `Data/2D` (all archives): 2,010 DDS, 608 `.imb`, 46 `.win`, 1 TGA; PK4 read; image/UI formats not decoded | same reproduction over `Data/2D/*.PK4` |
| Dependencies | Zero runtime dependencies in `engine`/`rt3-kit`; `rt3ctl` has `serde_json` only; `unsafe_code = "forbid"` workspace-wide | `Cargo.toml`, `crates/*/Cargo.toml` |
| Placed buildings | Type, position and rotation decoded from the building marker stream (`rt3ctl map buildings`; 2,044 markers over 18 maps; rotation *meaning* not corroborated) — only once PR #130 has merged | `docs/evidence/gmp-building-markers-v1.md` (PR #130) |
| Machine | WSL2 with WSLg (`DISPLAY`, `WAYLAND_DISPLAY` set), `/dev/dxg` present, **no `/dev/dri`**, 16 cores; Mesa GL libraries present; the oracle already renders via DXVK on lavapipe (software Vulkan) | `docs/environment.md`, local probe |

Two consequences are independent of the route:

1. **Interactive track laying cannot rest on original track geometry.** The
   piece orientation/endpoint fields are not decoded (#62). The slice lays track
   under the engine's *declared* graph model (as M6 did) and must say so.
2. **The interaction core is route-independent**: world picking, a tool state
   machine (select tool → click stations/points → validated order), order-log
   append, checkpoint save/resume. It should live in a presentation-free crate
   so either route (and a later second route) is a thin view over it.

## Comparison

| Criterion | A — native 3D first | B — 2D first |
|---|---|---|
| New format work before anything is visible | `.3dp` mesh/skeleton decoder (static RE of `RT3.exe`/`d8tx.dll`, then oracle validation), DDS (DXT) decoder, material/shader mapping (`Data/Shaders/*.g` exist; semantics unread), terrain-to-mesh with texture splats | None required: terrain heightfield and decoded records exist; glyph drawing is ours |
| Size/risk of unknowns | High: three new RE streams on the critical path of a milestone whose gate is a human session; each has no evidence yet (*unverified* effort) | Low: unknowns are interaction design, not formats |
| Original look and feel | Closest *achievable*, and the only route that can show original models, but bounded by the same undecoded `.3dp` format and unread shaders as the effort row, so the look is not known in advance | Schematic; original 3D art is absent until a later layer |
| Interactive track laying | Needs 3D picking (ray vs terrain, snapping) and camera control, on top of the declared-model constraint both routes share | Picking is a 2D inverse transform; snapping is plain geometry. Both routes pick against the *declared* track model (see Common) |
| Native dependencies | wgpu + a window crate (large transitive tree, GPU driver surface) | A window crate plus either a CPU framebuffer or a thin GPU layer; far smaller surface |
| Machine fit (WSL2, no `/dev/dri`) | Real GPU path uncertain; likely software Vulkan (slow) in WSLg, or a native Windows build (needs the Windows companion toolchain, decision 0004) | CPU rasterisation is fine at map scale; works under WSLg as is |
| Testability (headless gates) | Hard: pixel output depends on drivers; needs offscreen render and tolerance policy | Easy: software rasteriser is deterministic; frame hashes feasible; input→order logic unit-testable |
| Throwaway work | Little, if formats land; large if they stall and the slice slips | The 2D view is replaced (not extended) by a later 3D view; the interaction core, picking in world coordinates, save/resume and order path are kept |
| Time to owner playing something | Gated by RE completeness | Gated by interaction and save/resume only |
| Fidelity claims | Rendering is not a fidelity claim either way (`BACKLOG.md` claim levels) | Same; clearly labelled schematic |
| Later opt-in 3D (M14+) | Already there | Added as a second presentation layer over the same client model |

## Recommendation (the implementer's; the owner decides)

**Route B for milestone 9**, with the 3D route kept as an explicitly scheduled
later layer, not dropped:

- The milestone gate is *the owner plays and saves/resumes*. The risk to that
  gate is interaction and persistence, not pixels; Route A moves three
  unscoped reverse-engineering streams onto its critical path.
- Route B reuses what exists (terrain render, session, order log, checkpoints,
  observer's snapshot schema) and keeps every gate deterministic.
- The cost is honesty about look: the slice is schematic, labelled as such, with
  no claim of original visual fidelity.
- Preparing for A without committing to it: split the client into a
  presentation-free `client-core` (picking in map coordinates, tool state
  machine, view state, checkpoint orchestration) and a thin 2D view.
  Independently of the route, bounded RE on `.3dp` can proceed as headless work
  (#8/#62 style), feeding a later 3D layer.

### Layered design and Route C (added after owner steering)

The owner's steering (end target 3D; a 2D or isometric view is welcome if it
can later reach browser and mobile; RT2's isometric look worked well) suggests
one architecture that all three routes fit:

- `client-core`: presentation-free (picking in map coordinates, tool state
  machine, view state, checkpoint orchestration), no graphics dependency.
- One `wgpu` renderer with a **2D map layer first** (shaded terrain, oriented
  footprints, track, trains) and a **3D scene layer later**; the isometric
  camera is a preset of the scene layer, not a separate renderer.
- Hosts: native Windows window (the owner's machine, see below); a WebGPU
  browser host and a touch host are later, non-gating.

**Recommendation update.** Route C is the best fit for the owner's stated look
and end target, **provided** its first stage stays untextured. Stage 1
(M9 slice): top-down or isometric view of shaded terrain, oriented footprints
from decoded markers, track, trains. Stage 2: `.3dp` meshes and textures.
Stage 1 needs no new format decoder except the **orientation work**, which
becomes the first headless dependency: corroborate building heading semantics
(sense and zero direction) and decode track/station orientation (#62), because
placing a station parallel to track and keeping track off buildings is
impossible without it. Without that, the slice would show invented
orientation. If the owner prefers the lowest risk, B (top-down) remains the
same stage 1 with a different camera preset.

**Native Windows build.** The owner plays on native Windows, so the client
must build and run there (the Windows companion toolchain, decision 0004);
WSLg is only a development convenience. wgpu uses D3D12 or Vulkan on Windows
directly, which removes the missing `/dev/dri` concern for the owner's run;
the headless gates stay on Linux with a software or CPU path.

**Default if the owner does not choose differently:** Route C stage 1 (the
isometric preset over the layered design), re-evaluated at milestone 10's
scoping; B is the fallback if orientation decoding stalls.

## What each route commits the slice to

### Common (any route)

- **Inputs:** an original map (`RT3_HOME`) and the populated track save fixture
  as the starting scenario, as `rt3ctl sim boot` does.
- **New work common to both routes** (none of this exists today; it is slice
  work, not a given):
  1. *Joining boot and orders.* `sim boot` starts a `Session` from a save
     (`crates/engine/src/session.rs:215`) with no order log or checkpoint; the
     M6 `OrderState` (`crates/engine/src/orders.rs`) is a separate mechanism
     over station slots, and its checkpoint holds no economy, company or AI
     state (`docs/evidence/orders-v1.md`, *Open*). A resumable play session
     needs a checkpoint of the *joined* session state and a log that drives it.
  2. *Interactive build input.* `Order::BuildTrack` carries `{from_slot,
     to_slot, length}`; `DeclaredTrack::new` lays pieces along a synthetic
     x axis in `BUILD_STEP_UNITS` steps (`orders.rs:26-62`); the evidence states
     the declared geometry is not the original track. There is no point
     picking, world-coordinate input or snapping anywhere in the engine. The
     slice either extends the order set with a declared world-space
     representation (new, declared, reviewed work) or restricts the player to
     picking station slots. That choice is part of slice design, not decided
     here.
  3. *Transactional persistence.* Order-log and checkpoint writes are not
     transactional (`orders-v1.md`, *Open*; issue #112); save/resume depends on
     fixing that.
  4. *Run controls in the client*, reusing the observer's declared controls
     (start/pause/step/speed), which today have no order or checkpoint path.
- **Interaction:** choose track tool → pick the endpoints the engine can
  express (see item 2) → engine validates and records a build order; choose
  consist/schedule → dispatch; run controls. Every action appends to the order
  log.
- **Save/resume:** the joined checkpoint plus order log; resume reproduces the
  same state hash as continuing the original run (M6 replay discipline). A
  native checkpoint is not an original `.sav` (that is milestone 13).
- **Human acceptance:** the owner plays one session — lays a track, runs a
  train, saves, quits, resumes — on the actual client; the session is recorded
  in an evidence doc like `observer-v1.md`.
- **Out of scope for M9:** stations/buildings as buildable objects, industry
  upgrades, stock market, competitors beyond v0, campaign objectives
  (milestone 10), MCP, original save write, enhancements.
- Open issues #107–#112 are inputs to slice design, not claims: #107
  (first-run guidance), #109 (readability), #110 (cargo inspection) and #111
  (a one-train "first trip receipt") are proposals; #108 (observer state after
  the last tick) is an observer defect; #112 (checkpoint write failure) is a
  defect the slice's save/resume depends on (item 3 above). Any adopted
  proposal is written as a claim after the decision.

### Route A additions

`.3dp` decoder with evidence; DDS decode; terrain mesh + texturing; camera and
3D picking; shader/material mapping; GPU/driver policy for the owner's machine;
offscreen-render test policy.

### Route B additions

Window + input crate and a CPU or thin-GPU framebuffer; map view (pan/zoom,
terrain shading from the existing renderer, glyph set for track/trains/cities/
stations); frame-hash tests on a fixed scenario; font/glyph policy for UI text
(text itself from `RT3.lng`, per conventions).

### Route C additions

Everything in Route B's list (map layer, input, glyph/UI policy), plus: the
`wgpu` renderer and an orthographic isometric camera preset with pan/zoom;
oriented footprint volumes from decoded markers (stage 1); orientation
corroboration (see above); painter/depth ordering for tall objects; a Windows
build-and-run check. `.3dp` and DDS decoders are stage 2 and not on the M9
critical path.

## Dependency policy (any route)

Adding a runtime dependency requires justification in its change (decision 0001
item 5). Candidates, to be verified at implementation time and not adopted by
this document: a window/input crate (e.g. `winit`), a software framebuffer
(e.g. `softbuffer`) for Route B, `wgpu` for Route A. Versions are chosen then,
with the transitive tree size reported. The client lands in a new
crate (e.g. `rt3ui`, anticipated by decision 0001) so `engine` and `rt3-kit`
stay dependency-free.

## Claims to be fixed after the decision

After the owner records the route, a change to `docs/milestones.md` adds the
numbered claims (C1…Cn), each with its check, and a "not in this release" list,
before any slice code (`PRINCIPLES.md`, *Milestones*). The expected shape under
Route B or C stage 1, offered as a starting point only (a Route C claim set
would add a C0 *orientation* claim — decoded heading/track orientation
corroborated against an independent source — before the view claims, and a
Windows build-and-run check):

1. **C1 Client core:** presentation-free tool/picking/view logic with unit tests
   over a synthetic scenario (input sequence → exact order list).
2. **C2 Native view:** the window renders the map and trains; a fixed scenario's
   frame hash is asserted in a headless gate.
3. **C3 Interactive build and dispatch:** track laid by input appears in the
   order log and in the session; replay of the log reproduces the state hash.
4. **C4 Save/resume:** a session saved mid-run resumes to the same continuation
   hash; refused/corrupt checkpoints are rejected with named reasons.
5. **C5 Owner play acceptance:** the owner's recorded session on the actual
   client, in an evidence doc.

## Decision to record (owner)

| Field | Value |
|---|---|
| Question | Rendering route for milestone 9: A native 3D first, B 2D first, or C isometric on the 3D layer |
| Recommended default | **C stage 1 (untextured, oriented)** over the layered design, B as fallback, 3D meshes at stage 2 |
| Reason | The M9 gate is a human play/save/resume session; A puts three unscoped RE streams on its critical path; B and C stage 1 reuse decoded data and keep gates deterministic; C matches the owner's remembered look and the 3D end target |
| Machine | **Native Windows build** (owner statement, 2026-12-02); WSLg is development only |
| Evidence | A comment signed by the owner, or the owner's merge of a change recording `docs/decisions/0005-…` (`PRINCIPLES.md`, *Owner decisions*) |

## Until the decision

Headless work that directly helps milestone 9 under either route may proceed:
the rail record fields and station-to-path link (#62) and map/record work (#8)
remove the declared-model caveat that interactive track laying otherwise has to
carry. Anything specific to a presentation route waits.
