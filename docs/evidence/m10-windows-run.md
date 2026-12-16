# M10 C1 and C2 on the owner's native Windows host

The 3D offscreen command of milestone 10 claim C1
([#278](https://github.com/diegoami/rt3engine/issues/278)) and the 3D
window of claim C2 ([#279](https://github.com/diegoami/rt3engine/issues/279))
run natively on Windows, as [`m9-windows-run.md`](m9-windows-run.md)
records milestone 9's.
The frame is drawn in integer arithmetic only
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

### Verdict on the Windows half of C2

Met: the native 3D window ran over the committed scenario and over a real
session pair; the pair saved on close and resumed. The owner's own play in
3D is claim C9 and is not claimed here.

— Implementer (zai-coding-plan/glm-5.4)
