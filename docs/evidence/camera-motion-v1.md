# How the camera moves by hand (v1)

2026-12-29. The owner: *"higher, lowering the camera and turning around feels a little jerky compared to the original"*. Code: `crates/rt3play/src/host/motion.rs`. The path of the original's camera, how far down it looks from how far off, is in [camera-path-v1.md](camera-path-v1.md).

## The original

Vanilla 1.05 under Wine, 1024 x 768, *Germantown*, the clock stopped. Its camera object (`0x0062be68`; heading at `+0x10`, eye at `+0x1c`) was read some 250 times a second while keys and mouse were sent. A new picture came every 12 to 19 ms.

| By hand | What the view does |
|---|---|
| **Right drag across,** 200 pixels | turns 60.9 degrees, 0.305 a pixel, with no steps |
| The same all at once, 60 pixels | 5.5, 3.85, 2.7, 1.89, 1.32 degrees in the pictures after it: **30 % of what is left each time.** Settled after a quarter of a second |
| **SHIFT + left** held for a second | 119.5 degrees, evenly, at full speed within a tenth of a second. Stops at once |
| The same tapped | 2.5 degrees |
| **One step of the wheel** | runs out in the same way, faster: 0.62 of the way is left after 14 ms, settled after 0.2 seconds |
| SHIFT + up held for 0.6 seconds | 2.75 times nearer, evenly, and runs out |
| **Right drag up and down** | moves it along its one path, height, distance and tilt together, and runs out |
| The same, 50 pixels at a time from the farthest | 33,600 off, then 25,330, 19,148, 14,520, 11,052, 8,444, 6,485, 5,011, 3,869, 2,893, 2,058, 1,364, 813, 404, 140 and the nearest, 36: some 750 pixels from end to end, with the tilt of the path from each |
| Right arrow held for 0.8 seconds | 8,000 units at a height of 17,150, evenly, at once |

*Not measured:* moving at the window's edge (nothing moved in the window under Wine), the *free* camera of *Scroll Lock*, other heights for the arrow, a faster or slower machine. An earlier drag of 200 pixels had given 47.6 degrees; this one was read picture by picture, twice, with 0.30 each time.

## What was wrong here

**The steps, not slow pictures.** The view knew 32 turns and 5 heights, and a key or 24 pixels of a drag jumped 11.25 degrees at once. *Germany* after 26 years, 57 trains and 3,404 pieces of track, 1280 x 800, four cores, milliseconds a picture, middle and longest:

| | Before | Now |
|---|---|---|
| Through a card: laying out while it turns | 0.0 / 0.1 | 0.0 / 0.1 |
| the names and the rest | 3 to 5 | 3 to 5 |
| The processor's picture, turning | 48 / 61 | 48 / 62 |
| the same, standing still | 13 / 19 | 16 / 20 |
| Largest jump with a held key at 16 ms | 11.25 degrees | 1.9 degrees |

This machine has no card; a program stood in for one and took 180 to 210 ms a picture, which says nothing of a real one. **The processor's picture is still slow while it turns,** some 20 a second here: the jumps are smaller there, and it is not smooth.

## Here now

- **The view runs after where it was sent,** by e to the minus of the time through 49 ms for turn, height and arrows and 30 ms for the zoom. That is the original's 30 % at its own pictures, and the same at any number of them: 8, 16, 32 and 80 ms a picture end at the same angle.
- **A right drag across** turns 0.305 degrees a pixel. **Up and down** it goes the original's path through a card, height, distance and tilt together, as far for each pixel as measured (`raster3d::dragged`), and the ground in the middle stays. **Q, E** turn 120 degrees a second while they are down, **R, F** raise 60; a tap does 2.5. The key's repeats do nothing.
- **The tilt stops** at 20 and 70 degrees, and the path at its ends. Neither wraps.
- **While one watches** the bot or a kept game it is the same: the view is the hand's as soon as that moves it. The flights are as they were.
- **The wheel, + and −** glide through a card, about the ground under the pointer, or in the middle for the keys. **The arrows** go half the window's width a second, as before, but evenly.
- **The buttons** of the window go to the next step as before, and glide there. *Reset* is there at once.
- **It turns about the ground in the middle,** without a card too, where the drag used to let it slip on high ground.

**Declared, and other than the original:** R and F tilt the view by itself, for which the original has no key; the processor's picture, whose zooms are few, tilts at a drag up or down as well; a held key runs out for a tenth of a second where the original's stops at once; the speeds of R and F and of the arrows.

**Where there are still steps:** the 2D view does not turn, and its zooms are its own. The processor's 3D picture turns and tilts freely and has six zooms, which it goes between at once.

No part of this is in a game: no order, no digest.

Tests: `crates/rt3play/tests/window_camera.rs`; `on_the_card_a_drag_goes_the_originals_path`; a drag while one watches in `watch.rs`; and two in `motion.rs`, one of them against the original's own pictures. Changed, since a key and 24 pixels are no step any more: three in `session_host_3d.rs` (what a press and a drag come to; the wheel's range after each step has run out), one in `window_guide.rs` (it waits for the button's glide).
