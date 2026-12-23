# A playable native 3D railway

2026-12-22 · [Combined backlog](../../BACKLOG.md#native-3d-play-backlog-2026-12-22) · [Interaction tasks](playability-tasks.md) · [Recording key](../evidence/original-ui-reference.md#coverage)

At normal play zoom a newcomer should recognize a town beside the water,
place a station, trace the railway out of town and see the locomotive leave.
Keep the world in view while the player decides what to do. Use the recordings
to compare what the player can see and accomplish. Use the [illustrated gameplay guide](gameplay-guide.md) first, then the
[original widget bindings and tasks](original-widgets.md).

## Screen composition

Use original capture 69 and guide chapters 3–10 for the radar at lower
left, nine-button grid, file and speed row, activity pane and bottom help.
Use capture 47 and chapters 12–17 for the separate locomotive window.
Chapters 18–21 show the expanded train detail with its own map.
Measure the client area excluding borders and video padding. Derive
widget placement from verified window rectangles and these screens.
Record unresolved offsets. Keep native-only controls identifiable.
Do not infer a new arrangement from the earlier catalog sketch.

Put temporary reasons beside
the candidate and the full remedy in the help strip. Keep the last refusal
available when the pointer moves to help. At smaller supported sizes allow
a labelled expansion or paging within the pane. Never drop the only way to
commit, cancel, resume or reach a stop. A sheet must consume its own clicks.
Keep world picking relative to the actual viewport.

## Assets and scope

- Follow [decision 0007](../decisions/0007-m10-native-3d-first.md).
  Read the owner's installation through `RT3_HOME`. Reuse the
  [vehicle and station loaders](../evidence/m10-assets-v1.md) and
  [image bag and DDS readers](../evidence/ui-assets-v1.md). Resolve each
  icon, font or model by verified resource and role. Record source name,
  scale, crop or origin, and fallback in the owning evidence. Validate
  glyph metrics and alpha before switching. The window container reader
  alone does not establish widget behaviour.
- Keep the existing plain fallback for unresolved roles. Use authored
  stand-ins in CI and for public screenshots. Keep extracted art, derived
  crops, original recordings and installation-backed frames private.
  Exercise missing, malformed and partial resources. Keep visible labels
  and usable controls even if a texture fails. Report the fallback once.
- Preserve the [orthographic renderer](../evidence/raster3d-v1.md),
  2D diagnostics, existing golden checks, picking, replay and save format.
  Isolate new presentation paths where necessary. Never bless changed
  hashes without explaining and verifying the change. Compare identical
  orders and ticks with assets enabled and disabled.
- V1–V7 support human play under the current [M10 claims](../milestones.md).
  V8–V10 are later candidates for explicit scope. No GPU requirement,
  simulated scenery, invented prices, new economic behaviour or claim of
  pixel parity. The [first-player test](implementation-plan.md#a-first-players-test)
  and C9 stay distinct.

## Visual task bodies

Use each heading as an issue title with the shared asset and test rules
above. Each check starts on the previous build. If the behaviour already
exists, demonstrate a targeted regression fails the check and keep the
working behaviour. Use visible window controls via polling and rendered
frames. Check state independently. Record the red and green results.

### V1 Establish the playable 3D view

E1 00:11–00:22 and 01:50 show the coast and Boston. Use the objective town
coordinates, heightfield, water flags and existing camera. Exclude new
terrain formats.

- [ ] Open a fresh paused 3D scenario with Boston in view. Dismiss Start
  and see land, water, town name and a valid site clear of overlays.
  Preserve a returning player's view where available.
- [ ] First test an opening centred away from Boston. Require the projected
  label and a clickable valid site inside the unobstructed world. Repeat
  after Start at baseline and a larger size. Confirm no order or tick change.

### V2 Build the map controls and activity pane

E1 04:09 and 07:06 show the overview and activity controls together.
Use the shared layout and hit testing from [UI layout](../evidence/ui-layout-v1.md).
Follow U1 and capture 69 for the original control art, state and layout.
Exclude automatic reconstruction of unverified widget types.

- [ ] Meet the composition above. Exercise every tool, time control,
  briefing and session action with both art sources. Keep help legible
  and labels separate at baseline, minimum size and higher display scale.
- [ ] First assert the unobstructed world rectangle and lower tool targets
  against today's side column. Drive clicks and cross-boundary drags
  through the drawn targets. Check no accidental placement or lost action.

### V3 Give the player mouse camera controls

E1 01:50–01:54 shows the change from area to station scale. Use Camera3's
existing yaw, pitch, zoom and inverse pick. Exclude perspective here.

- [ ] Offer visible rotate, tilt, zoom and reset controls alongside pan,
  wheel and town focus. Reset returns to a usable view of the selected
  town. Preserve the selected point through a rotation.
- [ ] First require the visible reset target from a rotated view. Exercise
  both towns at near and far zoom, project and pick the same site, and
  check that camera inputs leave the log and paused tick alone.

### V4 Make towns and stations recognizable

Compare E1 01:54 and 05:09. Use actual scene footprints and known building
types with the station loader. Exclude new industries and occupancy rules.

- [ ] Show station orientation, nearby buildings and highlighted catchment.
  Use verified local models for identified types and existing fallback geometry
  for unknown structures. Never depict an unknown industry as a station.
  If a town lacks building data use a distinct town marker. Add no fake sites.
- [ ] First drive Station over a fixture with mixed known and unknown types
  and hide the distinction to prove the check fails. Verify type selection,
  visible silhouettes, coverage, heading and the exact saved footprint after
  placing and reloading. Check Boston and Buffalo privately.

### V5 Draw readable railway track

E1 04:09–04:13 and R 01:15 show extensions and junctions. Build display
geometry from existing paths and snap points. Exclude track rule changes,
bridge construction and new connectivity.

- [ ] Draw a continuous bed, paired rails and spaced sleepers at close zoom.
  Simplify at distance. Distinguish draft, built path and join by shape
  as well as colour. Keep rail above terrain and beneath wheels.
- [ ] First require distinct rails on a close curved fixture with the old
  strip. Drive Route and a manual draft over slopes and a junction. Inspect
  several angles for gaps, flicker and false joins. Cancel and verify no order.

### V6 Follow a moving train

E1 07:06, E2 12:00 and E13 64:00 keep route information near the train.
Use the player route, existing coupled models, clock and roster. Exclude
new service, cargo or animation mechanics.

- [ ] Focus centres the train clear of the pane. A visible Follow toggle
  keeps it there as it moves. Pan releases follow. Pause holds the view
  and leaves the active stops and current or next stop readable.
- [ ] First advance beyond a static focus and require the locomotive to
  remain in the central half of the viewport. Drive dispatch, Continue,
  Focus, Follow, Run and Pause. Verify motion relative to track, coupled
  cars, stop update and unchanged orders from camera actions.

### V7 Demonstrate the first playable build

Use the [existing proof](../evidence/ui-play-proof-v1.md) and the comparisons
below. This is the first **optional** request for usability feedback.
No sign-off, release review or C9 verdict is requested here.

- [ ] First run the old journey against a requirement for a pre-purchase
  process restart and visible movement. Verify that tick-zero gold alone
  fails. Then use an isolated native desktop or a window polling harness
  plus actual process restart on the same pair. Identify which was used.
- [ ] Starting fresh, follow P1–P4 with the mouse, recover from a refusal,
  save and quit after Route, relaunch, resume, buy, correct a one-stop
  refusal, dispatch and see the medal. Continue and follow the moving
  train, pause and identify the next stop. No title reads or hidden inputs.
- [ ] Supply a runnable Windows build or reproducible launch path, exact
  revision, checks, known gaps and comparison record. Verify real local
  models in Go West! and authored fallbacks separately. Run the [no-key check](original-widgets.md#no-key-acceptance). A fixture-only
  demonstration does not reach this checkpoint. Continue to P5 without
  waiting for optional feedback. C9 was the owner's
  own play; since the owner's decision of 2026-12-23 it is an automated run.

## Comparison record for V7 and P5

| Private reference | Native state to compare | What must be visible |
| --- | --- | --- |
| E1 01:50 and 01:54 | Town focus and station | Coast, site, orientation and which town is served |
| E1 04:09 and 04:13 | Refused and accepted extension | Pointer reason, intended join and uninterrupted map |
| E1 06:17 | Train setup | Ordered choices, route and next action |
| E1 07:06 and E13 64:00 | Dispatch and pause | Selected service, train, both stops and clock state |
| Captures 54–58 | Return before buying | Same railway, date and pending objective |

Record viewport, display scale, asset source, camera, action count,
retries, result and remaining discrepancy per row. Compare a repeatable
pan and follow run at both 800 × 600 and 1280 × 960 on the same machine.
Report median and 95th percentile frame times, input stalls and missed
clicks against the baseline. Fix missed actions and unreadable targets
before inviting feedback. Pair private views locally. Publish only derived
notes and authored fixture views.

## Later visual work

### V8 Texture the landscape and add vegetation

Use R 01:15 and the heightfield. Verify ground and vegetation data before
mapping local textures. Leave unverified materials on the existing fallback.
Exclude changes to terrain simulation and collision.

- [ ] Distinguish water, banks, open land and woods while keeping tracks
  and picks visible. Keep decorative placement deterministic.
- [ ] First disable material selection on a mixed shoreline fixture.
  Check the resulting failure, then pan and zoom through visible controls
  with missing and present textures. Compare picks and replay digests.

### V9 Add an optional perspective camera

Use E13 64:00 for the close railway view. Retain the current orthographic
default and inverse picker. Exclude a mandatory renderer replacement.

- [ ] Toggle projection without losing focus, clip near objects correctly
  and pick the same station from both views.
- [ ] First drive a missing projection toggle, then verify near and far
  picks over relief, reset and the unchanged orthographic golden frame.

### V10 Animate the train and its surroundings

Use E13 64:00 for smoke placement and the existing model parts and clock.
Treat timing as a native design choice. Exclude physics and engine orders.

- [ ] Add wheel movement and steam exhaust for supported locomotives.
  Keep unsupported models static. Pause freezes effects.
- [ ] First drive Run on a static close-up and require a wheel phase
  change relative to the moving body. Check Pause and repeated playback
  at equal ticks for identical results with unchanged simulation digests.
