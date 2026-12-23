# What the original's own track says about the declared laying limits (#142)

Status: measured 2026-12-08 on nine shipped maps and two saves. A contradiction
of the declared grade limit, not a decode of the original's rule
([m9-gaps.md](../m9-gaps.md), G8). The turn limit is not contradicted.

The engine declares three laying limits (`crates/engine/src/track.rs`, all
labelled `declared`): a sharpest turn of 45°, a steepest grade of 5 %, and a
green band up to 2 %. This note checks them against track the original laid.

## Method

`crates/rt3ctl/examples/track_limits.rs` reads each map (`.gmp`) or save
(`.gms`) and, for each declared track piece
([rail-v1.md](rail-v1.md)):

- **grade:** the elevation difference of the piece's two end edges (the
  middle component of its corners, taken as elevation) over the length of its
  axis;
- **turn:** the angle between the axes of two pieces whose anchors are less
  than 45 units apart, folded to 0–90° (an axis has no front);
- **elevation against terrain:** the piece's mean elevation minus the
  terrain height under its anchor, and the grade of the *terrain* between the
  same two end edges (heights read from the map's grid at 92 units a cell, by
  the engine's triangle rule).

```sh
cargo run -p rt3ctl --example track_limits -- "$RT3_HOME" \
  "$RT3_HOME"/maps/*.gmp "$RT3_TRACK_SAVE"
```

It reads and prints; nothing is written.

## Result

| File | Pieces | Grade p50 / p90 / max | Over 5 % | Of those, ground over 5 % | Elevation − terrain, mean (worst) | Largest turn |
|---|---:|---|---:|---:|---|---:|
| `b1.gms` (British Isles) | 61 | 0.011 / 0.077 / 0.267 | 10 | 8 | 5.8 (13.5) | 8.9° |
| the owner's save | 70 | 0.017 / 0.108 / 0.174 | 15 | 12 | 6.6 (16.7) | 2.7° |
| `Eastern Canada.gmp` | 36 | 0.016 / 0.040 / 0.065 | 3 | 3 | 5.7 (8.3) | 0.0° |
| `Rhodes Unfinished.gmp` | 75 | 0.062 / 0.159 / 0.223 | 43 | 38 | 6.4 (10.6) | 6.1° |
| `Poland.gmp` | 1,666 | 0.023 / 0.082 / 0.334 | 334 | 279 | 8.3 (65.8) | 11.6° |
| `East Coast, USA.gmp` | 555 | 0.058 / 0.194 / 0.449 | 294 | 255 | 10.3 (59.8) | 5.9° |
| `Southern Pacific.gmp` | 2,055 | 0.047 / 0.194 / 1.005 | 985 | 834 | 8.5 (192.8) | 9.3° |
| `Greenland Growing.gmp` | 5,626 | 0.068 / 0.227 / 1.587 | 3,197 | 2,781 | 18.6 (269.4) | 40.3° |
| `Dutchlantis.gmp` | 50 | 0.308 / 0.323 / 0.323 | 37 | 28 | −150.7 (282.4) | 0.0° |
| `Japan Trembles.gmp` | 1,533 | 0.035 / 0.196 / 0.681 | 677 | 552 | −3.5 (377.7) | 17.3° |
| `War Effort.gmp` | 6,269 | 0.046 / 0.163 / 1.146 | 3,044 | 2,722 | −12.3 (926.1) | 42.4° |

In the two saves and the six maps down to Greenland, a piece's elevation lies
a steady 5.7–18.6 units above the terrain under its anchor, so elevation and
terrain share units. The last three maps do not (a negative mean, a worst of
hundreds): in those files the middle corner component is not terrain-relative
for every piece, and their grades are unreliable.

**Correction (2026-12-23, #139):** the pieces far under the ground on those maps are
tunnels, and their elevations are sound
([track-structures-v1.md](track-structures-v1.md#geometry)).

## Reading

1. **Turn.** No joined pair turns more than 42.4°, under the declared 45°.
   Nothing contradicts the turn limit; the largest turns sit near it only on
   the two biggest maps.
2. **Grade.** Original-laid track exceeds 5 % often, and mostly because the
   ground does: in the eight files with consistent elevation, 4,210 of the 4,881
   pieces over 5 % lie on ground that is itself steeper than 5 % under their
   end edges (80 % to 100 % in each file, 86 % overall). The
   original lays track that follows the terrain over such slopes. The declared
   5 % refusal (red band, refused order) would refuse track the original's own
   campaign maps contain. In `b1.gms`, the track the game itself laid in an
   ordinary play session reaches 26.7 % over one piece; in the owner's save,
   17.4 %.
3. **Not shown.** Whether the original *refuses* above some grade (`RT3.lng`
   736/737 are the water refusals, not grade ones:
   [track-refusals-v1.md](track-refusals-v1.md)) or only prices it; whether a grade is measured per
   piece, per sample or per run (the engine measures between consecutive
   chain samples, coarser than a 33-unit piece, so its figure is smoother than
   this one); and whether the shipped maps' pieces were laid by the original's
   rule at all (they were authored, perhaps in the editor), and what the
   last three maps' elevations are (above). The two saves, laid in play,
   agree with the maps.

## What it changes

Nothing in the engine. The declared limits stay as M9 promises them
([m9-gaps.md](../m9-gaps.md), G8). The grade limit is the one the corpus
contradicts; whether to loosen it (and to what) is a design decision for the
owner, and the thing to settle first is the original's refusal rule, which
needs the oracle or the `tracklay.win` handler.
