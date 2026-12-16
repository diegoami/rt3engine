# Saved locomotive position on the Bath–Gloucester run (#140)

The saved lead car moved between track-piece midpoints during a controlled
run of RT3 1.05. Its two binary32 fields at +0x362 (x) and +0x366 (z) give
the placement in terrain cells. The train record's +0xc4/+0xc0 pair stayed
at Bath through movement, unloading at Gloucester and departure. This
corrects the earlier reading of that pair as the live position. See
[the original train-record pass](train-record-fields-v1.md).

## Capture

The executable was SHA-256
`accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`.
The original main menu reported 1.05. Load a disposable copy of the
populated `b1.gms` fixture (SHA-256
`2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a`).
Use the native game under the [capture lock](../environment.md#conventions).
This run used a restored 32-bit Wine prefix and an isolated Xvfb display
under WSL. Pause using the red speed button. Select train 1 in the train
list, double click it, and hover over the speed gauge. Record the status
line before saving through the file menu while paused. Advance at slow
speed between moving saves and stop when the train arrives. Capture again
during unloading, then continue until the train departs. The pauses were
controlled by mouse input at set wall-time intervals. Exact tick counts
were unavailable.

The UI showed 13 mph at the first moving sample and 0 mph with train 1
unloading at Gloucester. The first train's identifier and first car slot
both stayed at 1. Its destination index stayed at 1 through the stop
and changed to 0 at departure. The underlying save files and screen
captures are private. Their derived readbacks follow.

## Readback

Use the existing rail parsers to read the train, car and track collections.
Resolve the train's first-car slot at +0x41 and read the selected car's
position. For each track piece, divide both end-edge midpoints by 92.
Project the position on the line from corners 0–1 to corners 2–3. The
fraction is the dot product of the position relative to the first
midpoint and the piece axis, divided by the squared axis length. Compare
the distance to each *finite segment* to select the closest piece. The
fraction uses the stored corner order. This experiment measured the
placement field and derived the fraction geometrically.

| Save stem | Current speed (mph) | Lead car x | Lead car z | Closest piece slot | Fraction |
|---|---:|---:|---:|---:|---:|
| 140-moving-01 | 13.79149 | 175.28365 | 101.57466 | 40 | 0.06647 |
| 140-moving-02 | 14.03909 | 175.37808 | 101.95987 | 42 | 0.97085 |
| 140-moving-03 | 15.58313 | 176.00322 | 104.50967 | 49 | 0.71853 |
| 140-moving-04 | 17.51305 | 176.74619 | 107.54014 | 57 | 0.09911 |
| 140-moving-05 (arrived) | 0 | 177.16869 | 110.35287 | 9 | 0.49984 |
| 140-station-06 | 0 | 177.16869 | 110.35287 | 9 | 0.49984 |
| 140-station-07 | 0 | 177.16869 | 110.35287 | 9 | 0.49984 |
| 140-departure-08 | 5.01529 | 177.16220 | 108.98013 | 61 | 0.29508 |
| 140-departure-09 | 5.07110 | 177.15613 | 108.93790 | 61 | 0.41293 |

The train pair stayed at (172.69553, 90.18771), within 0.000002 terrain
cells of Bath's linked track slot 3. The locomotive instead followed the
centreline, with a worst segment residual below 0.000012 terrain cells.
The last two samples vary inside the same piece, slot 61. The train's
speed-limit position cache at +0x59/+0x5d stayed fixed across that step.
Gloucester links to slot 8 and the stopped locomotive lies near the
midpoint of adjacent slot 9. The 13-to-0 mph UI observations agree with
the earlier [speed display trace](train-record-fields-v1.md#current-speed-display-units).

REA on a read-only copy of the archived Ghidra project found the model
position update routine at 0x0041ce80. Independent disassembly confirms
the dword stores to +0x362 and +0x366 at 0x0041d208 and 0x0041d20e.
The train's +0x49/+0x4d words also changed as the train moved. The
routine at 0x004a81b0 resolves them through the track database, and
neither word alone consistently identifies the closest lead-car piece
in these samples. For example, the first save holds 41/39 while the
car projects to 40. At arrival the fields are 9/7.

The run covers one train, one route and the measured centreline segments
on its Gloucester approach and departure. Curved and ambiguous junction
geometry, a dedicated persisted fractional field, per-car loads, loading
settings and train names remain open. No gameplay or save-reader behavior
was changed.
