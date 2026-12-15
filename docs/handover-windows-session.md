# Handover: a native Windows session with the original game

For the owner's other Windows machine (not the one the project started on),
with the original game installed. Written 2026-12-14 at `main` after PR #246.
Nothing here needs the cloud session; the session produces **saves and
screenshots** and reads them back with `rt3ctl`. Nothing from the game enters
git ([decision 0004](decisions/0004-windows-companion.md),
[artifacts.md](artifacts.md)).

## What the session is for

Everything still open in the reverse-engineering backlog that static reading of
`RT3.exe` cannot settle needs the running original. In order of value:

| # | Experiment | Unblocks | Time |
|---|---|---|---|
| A | The **editor heading series**: place a station and a house at known rotations, save, capture | G1 [#135](https://github.com/diegoami/rt3engine/issues/135), deferred from milestone 9 | 2 to 3 h |
| B | **Does the original refuse steep track or sharp turns?** Lay track on measured slopes | G8 [#142](https://github.com/diegoami/rt3engine/issues/142); the owner's decision on the 5 % grade refusal | 1 to 2 h |
| C | **Water**: lay track and stations on cells where the original's water test and ours disagree | G11 [#145](https://github.com/diegoami/rt3engine/issues/145); the owner's decision on the `InWater` rule | 1 h |
| D | **A moving train**: two saves a few ticks apart, with the on-screen speed | G6 [#140](https://github.com/diegoami/rt3engine/issues/140): speed unit, fraction along a piece | 1 h |
| E | **Track geometry**: a straight run, a curve and a junction, on flat and sloped ground, a save after each | G4 [#138](https://github.com/diegoami/rt3engine/issues/138): curves, junctions, the `+68` sentinel | 2 h |
| F | **Trees**: add and remove trees, save, diff | G11: tree placement | 30 min |

The [milestone plan](milestones.md) records the owner's deferral of A for the
first playable release. The Windows session collected station and house
saves and measured the rotation step. Resume from those saves when G1 is
picked up. B and C each inform an owner decision.

## Set-up

1. **A disposable copy of the game** (never the real installation). The
   installation is on Drive as `rt3drive:rt3engine/RT3.tar.gz` (unpacks to a
   folder `RT3/`); unpack it to, say, `D:\RT3-oracle`. Set `RT3_HOME` to it.
   If the game does not start from a copy, install the GOG game to a second
   folder instead. Windows may report a missing DirectX 8.1 acceleration:
   dismiss it with OK and check a playable window follows; never bypass the
   device check.
2. **The repositories**: `rt3engine` (this one, `main`) and
   [`rt3engine-windows`](https://github.com/diegoami/rt3engine-windows)
   (AutoHotkey v2 helpers: click, key, text, window capture). The helpers are
   optional: the experiments can be done by hand, and screenshots by the
   Windows snipping tool. The companion's own notes say its scripts' positive
   path is not yet re-verified (it awaits "verified save-path isolation"), so
   treat them as building blocks and check each save landed where you meant.
3. **Rust** (stable, MSVC or GNU target) to build the reader:
   `cargo build --release -p rt3ctl`. `rt3ctl` and `rt3play` already built and
   ran natively on the owner's first Windows host
   ([m9-windows-run.md](evidence/m9-windows-run.md)). The commands below are
   `target\release\rt3ctl.exe …`.
4. **Private output folder**: `$env:RT3_PRIVATE_OUT` (for example
   `%LOCALAPPDATA%\RT3Engine-private`), where saves and screenshots go. They
   go to Drive afterwards (`rt3drive:rt3engine/saves/<experiment>/`, e.g.
   `saves/c1/` for A) and never into git. rclone with the `rt3drive` remote
   is the owner's own login (`rclone config create rt3drive drive scope=drive`);
   the token is never typed into a file or pasted anywhere.
5. **Fixtures** (optional, for comparison): `python3 tools/artifacts.py pull saves`
   needs Python and rclone; without Python,
   `rclone copy rt3drive:rt3engine/saves <dir>` does the same.
6. **Display**: the helper scripts want an 800 × 600 client; the game's own
   resolution setting is in its options. Captures of a DirectX window can come
   out blank; open each image once to check.

Where the game writes saves: in the copy's `Data\Saved Games` (the real
installation's folder must stay unchanged). Name each save for its
experiment and step (`b-slope-05.gms`) so the files explain themselves.

## Experiment A: the editor heading series (C1)

Follow [c1-heading-protocol.md](evidence/c1-heading-protocol.md) exactly. In
short: Extras, Editor, New Map from Scratch (320 × 320), **Locked** rotation
mode, place at least eight stations (a small station) with one more press of
the rotate key each, then the same for a house with an unmistakable front
door, on a loose grid at least four cells apart, never touching the camera,
one window capture per series, one save per series. A pilot first (two
buildings, one press apart) shows the step. Then `rt3ctl map heading-draft`
and, once the manifest has the pixel points, `rt3ctl map heading-fit`. The
check exits 0 when C1's evidence holds.

## Experiment B: steep track and sharp turns (G8)

The question: what does the original *refuse*? Our engine refuses above 5 %
and 45° turns; the original's strings have no such refusal
([track-refusals-v1.md](evidence/track-refusals-v1.md)) and its own track
exceeds 5 % often. Settle it by trying.

1. Pick a shipped map with hills (Poland or East Coast). Play it as a normal or
   sandbox game with enough cash; open the track tool.
2. List places by slope with the reader (the slope of the ground between
   neighbouring cells; a cell is 92 world units):

   ```
   cargo run --release -p rt3ctl --example terrain_sites -- "%RT3_HOME%\maps\Poland.gmp"
   ```

   It prints four sample places for each band (flat, 2 to 5 %, 5 to 8 %,
   8 to 15 %, over 15 %), each as a terrain cell `(row, col)` and a world point
   `(x, z) = (col, row) × 92`. **First calibrate the orientation**: the editor
   shows the cursor's position (strings 3149) and the minimap or a coast
   tells you which way rows run; confirm with one landmark before using the
   list. If the editor's X, Y are in cells rather than world units, divide by
   92.
3. At one place per band, lay one straight piece **across** the slope (not
   along the contour). Record for each: accepted or refused, the status text
   in red if any (a screenshot of the cursor text), and the **colour** of the
   laid track (green, yellow, red). Then save.
4. Lay a run that turns by about 30°, 45°, 60° and 90° on flat ground; record
   which are refused and the text.
5. Read the saves back:

   ```
   cargo run --release -p rt3ctl --example track_limits -- "%RT3_HOME%" "<save>.gms"
   ```

   It prints each piece's grade and the largest turn; match them to what you
   recorded. **Record the thresholds**: the steepest grade accepted, the one
   at which the colour turns yellow and red, and the sharpest accepted turn.

Report: a short table (place, slope, accepted, colour, text) and the saves.

## Experiment C: water (G11)

The question: which cells does the original call water? Our declared rule is
"height 0"; the original reads a stored cell state, and the two disagree on
about one cell in ten ([terrain-cell-state-v1.md](evidence/terrain-cell-state-v1.md)).

1. `terrain_sites` (above) also prints two lists: cells that are **water to
   the original but above height 0** (probably rivers and lakes) and cells at
   **height 0 that are not water to the original** (sea-level land).
2. At four of each, try to lay a track piece and place a station. Record
   accepted or refused and the text (the "over water" strings are 734 to 737).
3. Look at the map there: is the first list a river, a lake, a shore? Is the
   second dry land? A screenshot of each place settles the inference in the
   evidence note.
4. Save after the tries.

## Experiment D: a moving train (G6)

1. Start a game with a train running a two-station route (any map with a
   station pair). Pause with the train **between stations on a straight
   piece**, save; note the speed shown on the train's panel (and its unit).
2. Unpause for about five seconds, pause, save again, note the speed.
3. `sim boot --saved-position` reads where each train stands; the train's
   record fields `+0xc4`, `+0xc0` (position in terrain cells), `+0xcc` (speed)
   are in [train-record-fields-v1.md](evidence/train-record-fields-v1.md). The
   two saves show a moving train's position **between** pieces (the fraction
   along a piece) and the saved speed against the displayed one, which fixes the
   unit.

## Experiment E: track geometry (G4)

Three saves from a fresh flat map and three from sloped ground: one straight
run of about eight pieces; one curve; one junction (a branch). After each, save.
`rt3ctl save diff --path-a <before> --path-b <after>` shows what each addition
wrote ([controlled-save-diff-v1.md](evidence/controlled-save-diff-v1.md)); the
questions are in [m9-gaps.md](m9-gaps.md) G4 (curve pieces, junction routing,
the `-131072` field at `+68`).

## Experiment F: trees (G11)

In the editor on a fresh map, save; add trees to one region with the tree tool,
save; remove them, save. `rt3ctl save diff` on the pairs shows where trees
live.

## What to bring back

- The saves and screenshots, to Drive `saves/<experiment>/` (private).
- For each experiment a few lines: what was done, the date, the host, what the
  game said (texts and colours). Plain notes are enough; the cloud session turns
  them into evidence notes and tests.
- The manifest for A, committed by the owner as the protocol says.

## What this handover cannot promise

- **Orientation and units of the editor's X, Y** are not known; step B.2 and
  C.1 calibrate them. If rows run the other way the sample places are mirrored,
  not wrong.
- **The sample lists are by cell, not by what the screen shows.** A listed
  place can be under a building or beyond the playable edge; pick another from
  the same band.
- **The helper scripts** may need adjusting on this machine (window title, the
  800 × 600 client, German or other locale). Doing a step by hand is fine.
- **Which game tool places the first series** (A) is unverified for stations:
  the protocol's pilot decides, and it names the fallback.
- **Money and rights**: laying track in a game needs cash and territory
  rights (strings 738 and 739); use a sandbox or editor-start map, or add cash,
  so a refusal is the rule you are testing and not a bill.
- **The oracle (Wine) does not run in the cloud container**, so nothing here
  has been rehearsed against the game; this session is the first time.

## Decisions that wait for the owner (not for this session)

1. Drop the 5 % grade refusal and keep only the bands (B's result informs it).
2. Replace the declared `InWater` rule with the original's (C's result).
3. Make `--saved-position` the default at boot (it changes existing digests).

## Reading what comes back

```
rt3ctl map buildings <map-or-save>                # building markers and headings
rt3ctl map heading-draft <save> --series … --type …
rt3ctl map heading-fit <manifest.json> --saves <dir>
rt3ctl save diff --path-a <a> --path-b <b> [--json]
rt3ctl sim boot --save <save> --months 1 --saved-position --path <RT3_HOME>
cargo run --release -p rt3ctl --example track_limits  -- <RT3_HOME> <map-or-save>...
cargo run --release -p rt3ctl --example terrain_sites -- <map.gmp>
cargo run --release -p rt3ctl --example terrain_water_rules -- <maps>...
```
