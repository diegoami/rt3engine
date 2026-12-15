# C1 — building heading: the editor session and its check (protocol v1)

Written 2026-12-06 for [#135](https://github.com/diegoami/rt3engine/issues/135)
(gap G1 of [m9-gaps.md](../m9-gaps.md)). **Status, 2026-12-15:** the Windows
editor session measured the rotation step. Visual corroboration remains
open and the owner deferred C1 in the [milestone plan](../milestones.md).
The check is `rt3ctl map heading-fit`; the claim test is
`crates/rt3ctl/tests/c1_heading.rs`, which reports *C1 NOT CORROBORATED* and
passes until the observations of a real session are committed.

## What C1 asks

[Milestone 9, C1](../milestones.md): the heading of a building marker, *its
zero direction and its turning sense*, is corroborated against an
independent source. The marker stores one angle `h` about Y
([gmp-building-markers-v1.md](gmp-building-markers-v1.md)). The independent
source here is the original game's own editor: buildings placed at
rotations the editor chooses, saved, and *looked at*.

The session settles one of eight readings of `h` per building type (the
model's **front** is the side its door, entrance or platform opens on):

| | local axis the front faces | turning sense of `h` |
|---|---|---|
| readings | `+X`, `-X`, `+Z`, `-Z` | `+` (the city trace: a positive quarter turn takes local `+Z` to world `+X`) or `-` |

With `t = ±h`, local `+X` is the world vector `(cos t, −sin t)` and local `+Z`
is `(sin t, cos t)`, in world `(x, z)`. Sense `+` is what the client draws
(`client_core::scene::local_x_axis`, `engine::site::rectangle`); the check
fails if the evidence says `-` (the client then changes, with the evidence).

It also measures what one press of the rotate key adds to `h` (the step and
its sign).

**Not claimed by this session** (still open in G1): where a model's origin
sits relative to its footprint; the X and Z rotations (always zero in the
corpus); the original's picking of a 2D sprite by heading (G9).

## What the editor offers

From `RT3.lng` (read from the installation, strings by number): *2202* "Place
a non-station building", *2203* "Scroll through building styles", *2197–2201*
place a small, medium or large station, a service tower, a maintenance
facility, *2205/2206* **Locked** — "it will strictly adhere to the rotation
specified by the circle above", *2207* **Flexible** — "it will rotate itself as
needed to orient to track or avoid obstacles", *2208* "Click to rotate the
building. You can also use the bracket keys `[` and `]`". Editor mode shows
the cursor's X, Y in the upper right (*3149*). Use **Locked**; Flexible lets
the game choose the rotation and proves nothing.

*Unverified until the session:* that these controls apply to stations as well
as to ordinary buildings, and what one press of `[`/`]` adds. The pilot below
finds out. If a station cannot be placed in Locked mode in the editor, place
the station series in a game with the station tool and the rotate keys
(*374*–*377*, *3434*/*3435*), and say so in the manifest's notes.

## Where to run it

Either, in a **disposable copy** of the installation (never `RT3_HOME`):

- the Wine oracle, **under the capture lock**
  ([environment.md](../environment.md#conventions),
  `tools/oracle/capture_lock.py`; `tools/oracle/drive.py` takes a stage file
  of `click`, `key`, `type`, `shot` and `wait` lines), the prefix and Xvfb
  as in [artifacts.md](../artifacts.md), step 4; or
- native Windows with the companion
  [rt3engine-windows](https://github.com/diegoami/rt3engine-windows)
  ([decision 0004](../decisions/0004-windows-companion.md)): the AutoHotkey
  helpers there press keys, click and capture the window; a DirectX 8.1
  warning is recorded and dismissed, not bypassed.

Saved files, captures and anything else from the game stay out of git and go
to the owner's Drive (`saves/c1/`, [artifacts.md](../artifacts.md)). The
repository gets only the manifest of derived numbers.

## Procedure

Use the editor as the city probe did
([gmp-cities-v1.md](gmp-cities-v1.md), *Editor region label and industry weight*, *Controlled saves*):
Extras → Editor → New Map → From Scratch, accepting 320×320 — flat ground,
nothing in the way.

**0. Pilot.** Place one building with no rotate press; press `]` once and
place a second; save as `c1-pilot.gmp`. Run

```sh
rt3ctl map buildings c1-pilot.gmp
```

and read the two headings. Their difference is **one press's step** and its
sign (heading is stored unwrapped; read it modulo a turn). Note whether `[`
and `]` are opposite. If the step is a quarter turn or larger, a full turn is
four placements; if smaller (an eighth, a sixteenth turn), take about eight
presses' worth around the turn. If both placements got the same heading the
game chose it: you are in Flexible mode, or the tool does not take the
circle.

**1. Two series**, one save each, in the same way:

| series id | what | why |
|---|---|---|
| `station` | a small station (2197) | the asymmetric building with a known relation to track (G2: the track lies on a fixed local side of every station) |
| `house` | a non-station building with an unmistakable front door (2202; scroll the styles, 2203) | shows whether non-station buildings turn the same way |

For each series, in a fresh map:

- Use **Locked** mode. Place **at least eight** buildings of the one type
  (four if the step is a quarter turn), the first with no press, each next
  with **one more press** than the one before (`[` for the other sense of
  the key, if you want it: say which you used). The presses count is the
  series' `presses` field; start it at 0.
- Lay them on a 3×3-style grid, **at least four cells (368 units) apart**,
  on level ground, **not in one row**, all inside the visible area. The
  check calibrates the camera from the buildings' own saved positions and
  needs them spread in two directions.
- **Do not touch the camera** (rotate, zoom, scroll) after the first
  placement of the series. Every point read from the capture must come from
  that one view.
- When all are placed, take **one capture of the window** with every building
  fully visible and unobscured (`shot`, then `tools/oracle/xwd2png.py`, or
  the companion's capture), then save as `c1-station.gmp` or `c1-house.gmp`.
- Optionally, for the house series, add placements at non-multiple-of-90°
  angles if the circle can be set freely (14% of shipped headings are such
  angles): the mapping is then shown for any angle, not only the cardinal
  ones.

**2. Read the captures.** In an image viewer that shows pixel coordinates,
for each building in its series' capture note two points, in the capture's
own pixels (origin top left):

- `base_px`: the middle of the building on the ground (its centre);
- `front_px`: the middle of its **front face**: for a house the face with the
  main door, for a station the entrance face; describe the feature in the
  manifest note. Choose the point on the ground-level edge of that face, not
  the roof.

Point at the same feature on every building of the series. The tolerance is
30°, so a pixel or two does not matter; a wrong face does.

**3. Draft the manifest.** For each save:

```sh
rt3ctl map heading-draft c1-station.gmp --series station --type <TypeName>
```

(`<TypeName>` is the building's type in the save, as `rt3ctl map buildings`
prints it.) It prints the series' skeleton: the markers of that type in slot
order with their saved heading and position, the file's SHA-256 and the
presses counted from 0. Merge the series into one file and add what the
operator knows:

```json
{
  "version": 1,
  "provenance": {"tool": "original 1.05 editor", "route": "wine | windows",
                 "date": "YYYY-MM-DD", "notes": "mode Locked; front feature ..."},
  "saves": [{"file": "c1-station.gmp", "sha256": "…"}, {"file": "c1-house.gmp", "sha256": "…"}],
  "claim": {"sense": "+", "step_radians": 0.7853981634,
            "fronts": {"station": "+z", "house": "-x"}},
  "series": [{
    "id": "station", "save": "c1-station.gmp", "type": "VictorianStationSml",
    "placements": [{"slot": 1, "presses": 0, "heading": 0.0,
                    "position": [x, y, z], "base_px": [412, 300],
                    "front_px": [431, 318], "capture": "c1-station.png"}]
  }]
}
```

`claim` is the operator's conclusion from looking at the captures: the
sense, the heading one press adds (signed; from the pilot), and each series'
front axis. The check confirms or contradicts it; it does not make it.
`capture` names the private PNG; it is never committed. Fill in every
`base_px` and `front_px` (the parser refuses `null`).

**4. Run the check** (needs no installation):

```sh
rt3ctl map heading-fit docs/evidence/c1-heading-observations-v1.json \
    --saves "$RT3_C1_SAVES"
```

Without `--saves` only the observations are judged; with it each placement is
also tied to the private file (hash, type, position, heading). Exit status 0
means **C1 evidence holds**.

**5. Commit and record.** Commit the manifest as
`docs/evidence/c1-heading-observations-v1.json`; upload the saves to Drive
`saves/c1/`; write `docs/evidence/gmp-building-heading-v1.md` naming the
independent source (the original editor), the front feature, the reproduction
commands above and the tool and route; then, in a separate change, update the
G1 row and text in [m9-gaps.md](../m9-gaps.md), the *Open* paragraph of
[gmp-building-markers-v1.md](gmp-building-markers-v1.md), and the footprint
labels (orientation `corroborated`, extent still `declared`).

## What the check does

For each series (`fit_series`):

1. fits an affine map from world `(x, z)` to pixels over the placements' saved
   positions and `base_px` (least squares); refuses a series with fewer than
   four placements, positions on a line, or a placement more than 30 px off
   the map;
2. turns each `front_px − base_px` into a world direction through the map's
   inverse;
3. keeps the readings whose predicted front direction is within 30° of every
   observation.

Then (`check`): each series has **exactly one** fitting reading and it is the
operator's claim; every series fits the same sense; the claim's sense is the
client's; the saved headings follow `h0 + presses · step` to 0.001 rad with
the claimed step; and the series include a station and a non-station
building. Ambiguity (several readings fit) is not a result: add placements at
headings that tell them apart.

`--saves` adds the private binding (`check_saves`): every file is the one the
manifest hashes, and every placement is the marker the file holds.

## Outcomes

| outcome | meaning | action |
|---|---|---|
| holds, claim sense `+` | the traced convention is corroborated for stations and the other building; the fronts are known | commit; record; update G1 |
| the observations fit sense `-` | the traced convention is wrong for buildings | the check fails on purpose: change `local_x_axis`, `engine::site::rectangle` and the golden hashes with the evidence, then commit the manifest |
| two series fit different senses | the buildings do not share a transform | report; do not average |
| ambiguous | too few or too alike headings | place more, at other headings |
| no reading fits | the front is not on a local axis, a capture point is wrong, or perspective error exceeds the tolerance | recheck the points; a diagonal front is a finding: record it; do **not** widen the tolerance to pass |
| step does not follow | the key does not add a constant step | record what it does; the claim's step is the operator's reading, change it only if the saved headings show it |
| calibration refused | the view moved, buildings are collinear, or the capture is not of one view | redo the series |

C1 is met only by the committed observations of a real session passing
`heading-fit`, the private binding passing, and the evidence document above;
a re-scope of C1 is the owner's, dated and reasoned
([milestones.md](../milestones.md)).

## How the check itself is tested

`crates/rt3ctl/tests/c1_heading.rs`, no installation needed except where noted:

- each of the eight readings is recovered alone from a synthetic camera
  (tilted, foreshortened, sheared) that the check has to calibrate from the
  placements, also with ±20° of eye error; a front read half a turn out fits
  nothing; non-discriminating headings leave several readings and are
  reported ambiguous; each calibration refusal (too few, collinear, poor,
  non-finite) is named;
- the readings' meaning is pinned independently of the code that fits them:
  the traced quarter turn (`+Z → +X`), and the axes of the rectangle the
  engine's site and the scene draw;
- every wrong claim (front, step, sense, missing series, series mix) is
  named, and a manifest that parses is refused when malformed;
- the save binding over the fixture save (`RT3_TRACK_SAVE`, skipped and
  reported without it): a drafted series is accepted, and a changed hash,
  heading, position, type, slot, unlisted or missing save each refused;
- the committed-observations test (public half) and the save-binding test
  (private half, `RT3_C1_SAVES`) report *C1 NOT CORROBORATED* / skip until
  the files exist.

Failure-first: the sense sign flipped in the reading, the tolerance widened
to 100°, the calibration given the axes swapped, and the heading comparison in
the save binding removed each turned tests red, then were restored.

## Reproduce

```sh
cargo test -p rt3ctl --test c1_heading            # the check's tests
rt3ctl map heading-draft "$RT3_TRACK_SAVE" --series house --type VictorianHouse12
rt3ctl map heading-fit docs/evidence/c1-heading-observations-v1.json --saves "$RT3_C1_SAVES"
```
