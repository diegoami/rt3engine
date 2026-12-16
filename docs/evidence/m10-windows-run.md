# M10 C1 on the owner's native Windows host

The 3D offscreen command of milestone 10 claim C1
([#278](https://github.com/diegoami/rt3engine/issues/278)) run natively on
Windows, as [`m9-windows-run.md`](m9-windows-run.md) records milestone 9's.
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
second camera's hash, and milestone 9's 2D hash unchanged. The live window
in 3D is claim C2 and is recorded here when it lands.

— Implementer (zai-coding-plan/glm-5.4)
