# M10 C1, C2 and C3 on the owner's native Windows host

The 3D offscreen command of milestone 10 claim C1
([#278](https://github.com/diegoami/rt3engine/issues/278)), the 3D
window of claim C2 ([#279](https://github.com/diegoami/rt3engine/issues/279))
and the original's models of claim C3
([#280](https://github.com/diegoami/rt3engine/issues/280))
run natively on Windows, as [`m9-windows-run.md`](m9-windows-run.md)
records milestone 9's.
The frame is drawn in integer arithmetic only (as claimed then; mesh and shading
use `f64`, see C1's correction of 2026-12-20)
([`raster3d-v1.md`](raster3d-v1.md)), so the hash a Windows build prints is
the one a Linux build prints.

## Run 1 (2026-12-16)

Recorded by the implementer on the owner's host: Windows 10.0.26300, a
13th-generation Intel Core i9-13900H, rustc 1.99.1 (58cf8f9c3 2026-10-13),
the `main` branch with the `raster3d` crate, a release build.

### The steps

1. Build the command and the client:

   ```powershell
   cargo build --release -p rt3ctl -p rt3play
   ```

   It finished in 11 s.

2. Draw the committed synthetic scenario in 3D at the isometric preset:

   ```
   target\release\rt3ctl.exe render --3d
   ```

   The output:

   ```
   scenario committed C4 synthetic scenario
   frame 256x192
   view 3d yaw 4 pitch 1
   frame-hash 332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a
   ```

3. **Expected hash:** `332a105ed6be41fa23b647900a99da41bee3844e6bf307f18204e83504f6055a`.
   The same commit built and run on Linux (WSL2, rustc 1.100.1, the toolchain
   CI runs) prints it too.

4. A second point of the camera's tables, from the south at 45 degrees:

   ```
   target\release\rt3ctl.exe render --3d --yaw 0 --pitch 2
   ```

   ```
   scenario committed C4 synthetic scenario
   frame 256x192
   view 3d yaw 0 pitch 2
   frame-hash fce6143684d4c006b5a7325045660b7f164cdab456a536b0f9f3fa89ddfec6cf
   ```

   Linux prints the same.

5. The 2D command is as milestone 9 recorded it, and prints milestone 9's
   hash:

   ```
   target\release\rt3ctl.exe render
   ```

   ```
   scenario committed C4 synthetic scenario
   frame 256x192
   frame-hash be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63
   ```

6. The tests the gates run, which assert the same three hashes from the
   libraries and from the command:

   ```powershell
   cargo test --release -p raster3d -p rt3ctl -p rt3play --test golden --test depth --test picking --test render_3d --test live_view_3d
   ```

`--png <file>` writes the frame as a viewing aid; it is not hashed and is
not committed, as in milestone 9.

### Verdict on the Windows half of C1

Met: the native Windows build prints the 3D golden hash at the preset, the
second camera's hash, and milestone 9's 2D hash unchanged.

## Run 2 (2026-12-16): the 3D window, and playing a session in it

Claim C2 (#279), on the same host and build: `cargo build --release -p
rt3ctl -p rt3play` finished in 8 s. The window opens in the 3D view.

### The committed scenario in the window

1. `target\release\rt3play.exe --frames 120 --screenshot <png>` prints
   `frames 120` and exits 0: the window drew 120 frames of the committed
   scenario in 3D. `--2d --frames 120` does the same in 2D.

2. The window's first frame is 800 × 600, the window's size, while the
   offscreen command draws the scenario's own 256 × 192 frame, so the two
   PNGs are not compared; that the window's drawing path is the hashed one
   is `rt3play`'s `live_view_3d` test, which pins the 3D golden hash through
   `rt3play::draw_3d`. The PNG is a viewing aid and is not committed.

### A real session in the 3D window

1. A fresh pair from the track fixture (`rt3ctl`, which owns the pair's
   format and the session, is not in this change, so a pair made before it
   is still readable):

   ```powershell
   target\release\rt3ctl.exe sim session init --checkpoint <pair>\session.json --log <pair>\orders.jsonl --save <RT3_TRACK_SAVE> --months 120 --seed 7 --path <RT3_HOME>
   ```

   ```json
   {"finished":false,"horizon_months":120,"month":0,"orders":0,"state_sha256":"e0d51dc63ef1f5cfaec4a1ea95d7612d7c08708a4bab4690647047fa345a493a","tick":0}
   ```

2. Open it for 240 frames, about five seconds, with a screenshot of the
   first frame:

   ```powershell
   target\release\rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --path <RT3_HOME> --frames 240 --screenshot <png>
   ```

   ```
   frames 240 tick 8 orders 0
   ```

   The first frame shows the fixture's map in 3D at the Region zoom: the
   relief-shaded land, the water, and the save's buildings as boxes.

3. The window saved on close, and the CLI resumes the pair:

   ```powershell
   target\release\rt3ctl.exe sim session resume --checkpoint <pair>\session.json --log <pair>\orders.jsonl --path <RT3_HOME>
   ```

   ```
   tick 8 month 0 horizon 120 orders 0
   state_sha256 45c133f185dd3e58045f776dcabb42ff3693309825b7f554f4a1d8bcc483ee93
   ```

### How to play in 3D

Build, make a pair, open it (all three without `--frames` to keep the
window open):

```powershell
cargo build --release -p rt3ctl -p rt3play
target\release\rt3ctl.exe sim session init --checkpoint <pair>\session.json --log <pair>\orders.jsonl --save <RT3_TRACK_SAVE> --months 120 --seed 7 --path <RT3_HOME>
target\release\rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --path <RT3_HOME>
```

`init` takes a whole number of months, at least 1: `--months none` is
refused (`sim session init: --months needs a whole number, got none`). For
a session with no horizon, set it on the pair before opening it; `resume`
then reports `horizon none`:

```powershell
target\release\rt3ctl.exe sim session set-horizon --checkpoint <pair>\session.json --log <pair>\orders.jsonl --months none --path <RT3_HOME>
```

- `V` switches between the 3D and the 2D view: one session, one view.
- The wheel, `+` and `-` zoom about the pointer; left or middle drag, or
  the arrow keys, pan; `Q` and `E` turn the camera, `R` and `F` raise and
  lower it; a drag with the right button turns it.
- The tools and the rest are as in milestone 9: `F1` Select, `F2` Track,
  `F3` Train; in the Track tool click points and finish on a station point
  or a track end, or double-click, or `Enter`; in the Train tool `B` buys,
  `1`–`9` add the offered stops, `D` dispatches; `S` saves, `P` pauses,
  `Ctrl+Z` undoes, `Esc` cancels; closing the window saves.
- `--size <width>x<height>` and `--tick-ms <n>` are as before; `--2d` opens
  in the 2D view.
- With an installation the 3D view draws the original's models for trains
  and stations, and says so in its first line; `--boxes` keeps the declared
  boxes instead.

### Verdict on the Windows half of C2

Met: the native 3D window ran over the committed scenario and over a real
session pair; the pair saved on close and resumed. The owner's own play in
3D is claim C9 and is not claimed here.

## Run 3 (2026-12-17): the original's models in the window

Claim C3 (#280), on the same host and build (`cargo build --release -p
rt3ctl -p rt3play` finished in 13 s), at the branch of the models' pull
request.

### The steps

1. A fresh pair from the track fixture, as in run 2, then a train of the
   catalogue bought and dispatched through the CLI (the order is the
   canonical JSON the log holds):

   ```powershell
   target\release\rt3ctl.exe sim session order --checkpoint <pair>\session.json --log <pair>\orders.jsonl --order '{"buy-train":{"cars":["Boxcar","Boxcar"],"locomotive":"Planet Loco"}}' --path <RT3_HOME>
   target\release\rt3ctl.exe sim session order --checkpoint <pair>\session.json --log <pair>\orders.jsonl --order '{"assign-schedule":{"dwell_ticks":5,"stops":[1,2],"train":1}}' --path <RT3_HOME>
   target\release\rt3ctl.exe sim session step --checkpoint <pair>\session.json --log <pair>\orders.jsonl --ticks 50 --path <RT3_HOME>
   ```

   `stops` are the stations on the save's chain (`[0,1]` is refused:
   `DispatchRefused: StopNotOnChain { station: 0 }`).

2. Open it for 240 frames with a screenshot of the first frame:

   ```powershell
   target\release\rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --path <RT3_HOME> --frames 240 --screenshot <png>
   ```

   ```text
   the original's models are drawn
   frames 240 tick 58 orders 2
   ```

   It exited 0 in 5 s. The first frame is the fixture's map at the Region
   zoom, the save's other buildings as boxes and the stations as pale
   specks; a train is a few pixels at that zoom. The models up close are
   `session_models`' viewing aids ([m10-assets-v1.md](m10-assets-v1.md)).

3. The window saved on close, and the CLI resumes the pair:

   ```text
   tick 58 month 1 horizon 120 orders 2
   ```

4. With `--boxes` the same pair prints `declared geometry is drawn (no
   models were loaded)` and runs 240 frames.

### Verdict on the Windows half of C3

Met: the native window draws a session's trains and stations with the
original's models, by the executable's own rules, and the pair is kept. What
the models look like is not judged here beyond the test's assertions; the
owner's own look is claim C9.

— Implementer (zai-coding-plan/glm-5.4)

## How to play *Go West!* from its start (claims C4 to C7)

The mouse alone starts and continues this game since
[ui-launch-v1.md](ui-launch-v1.md): double-click `tools\play.cmd`. The
commands below still work.

Written 2026-12-17 for the owner's play (claim C9, not claimed here); the
commit to build is the one named in the milestone report. Build as above,
then make a pair from the map, with no save, and open it:

```powershell
cargo build --release -p rt3ctl -p rt3play
target\release\rt3ctl.exe sim session init --checkpoint <pair>\session.json --log <pair>\orders.jsonl --map "Go West!" --months 324 --path <RT3_HOME>
target\release\rt3play.exe --checkpoint <pair>\session.json --log <pair>\orders.jsonl --path <RT3_HOME>
```

The scenario starts in January 1840 with 250,000 and no track, station or
train ([m10-scenario-start-v1.md](m10-scenario-start-v1.md)). The title shows
the date, the objective (connect Boston and Buffalo: gold by 1856, silver by
1861, bronze by 1866) and the outcome
([m10-objective-v1.md](m10-objective-v1.md)); the scenario ends in January
1867 whatever the months say. Boston is at the east end of the map (column
340, row 99) and Buffalo at the west (column 6, row 149); the original's
models are drawn for stations and trains. The game opens at overview zoom
with both objective towns labeled. The gold square below each name marks
the town centre. Zoom around that square to choose a station site. The clock
is paused on open and reopen, as shown in the title. Build while paused and
press `P` when you want time to run.

1. `F4` (Station tool): click near Boston to build a station there, and near
   Buffalo to build the other. `T` and `G` turn the heading by 45 degrees
   (the title shows it); a refusal is named in the title
   (`StationOverlapsBuilding`, `StationInWater`, ...). It is free. A station
   serves the cities within four cells of it ([m10-stations-v1.md](m10-stations-v1.md)).
2. Press `F2` (Track tool), then `L` to lay a route in the window. It uses
   the first station built for each objective town and saves the route as
   one order. The title confirms when the route is laid or explains a
   refusal. Finish or cancel a manual draft before pressing `L`.

   For terminal use, save and close the window, then run (stations are
   numbered from 1 in the order you built them)

   ```powershell
   target\release\rt3ctl.exe sim session route --checkpoint <pair>\session.json --log <pair>\orders.jsonl --from 1 --to 2 --path <RT3_HOME>
   ```

   and open the pair again; the track is there, as one order in the log, with
   the grades the search found (up to 74 %; [m10-grade-v1.md](m10-grade-v1.md)).
   To lay it by hand, press `F2` and click a station's connection point (on its axis, a
   little outside the building), then points across the map, and finish on
   the other station's point. There is no grade refusal: the title shows the
   draft's grade and its band, and the way between the two cities is steep in
   places (a search found one with grades up to 74 % over 119 vertices,
   46,000 units; [m10-grade-v1.md](m10-grade-v1.md)). Pan with the arrow
   keys or by dragging as you go; the draft is kept.
3. `F3` (Train tool): `B` buys the first train (a Planet Loco with two
   Boxcars); `1` and `2` add the two stations offered as stops, once track
   joins them; `D` dispatches. The dispatch is the connection, and the
   medal is the year's.
4. `S` saves; closing the window saves; opening the pair again resumes it.
   The pair also passes `rt3ctl sim session resume`.

A train bought under names that are not the catalogue's gets no models, so
use the one-key buy.
