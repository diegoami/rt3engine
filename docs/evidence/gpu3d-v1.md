# The 3D view on the graphics card

Date: 2026-12-27. Issue #677, decision [0010](../decisions/0010-graphics-card.md). Code: `crates/gpu3d`,
`crates/raster3d/src/lens.rs`, `crates/rt3play/src/on_card.rs`.

`rt3play --renderer gpu` draws the 3D view on the graphics card. It is on trial and off by default. It is display
alone: no rule, order or digest of the simulation is touched, and the processor's renderer and its golden pictures are as they were.

## For the player

    rt3play.exe --renderer gpu --frame-times

`F9` shows and hides the same line in the upper right of the world, for example

    NVIDIA GeForce RTX 3060 (Dx12)  1920x780  world 6.1 ms  picture 11.4 ms  longest 14.0 ms

(the figures here are made up). First who draws: the card and the way to it, or `processor`. Then the size of the world's
picture. *World* is the 3D view with its names and tags. *Picture* is that with the window's panels. Both are the middle one of the last 60
pictures, and *longest* is the longest of them. 33 ms are 30 pictures a second.

Where no card is found, or it fails during a game, the processor draws and a line on the console says why; a failure in a game is
said in the window too. A program that only acts as a card (Mesa's llvmpipe, Microsoft's Basic Render Driver) is
not taken: it is slower than the processor's own way. `--renderer software` takes it all the same, for trials.

## The camera

| | value | basis |
| --- | --- | --- |
| Perspective, 80.3 degrees from top to bottom | focal length 1.1852 of half the height | the original's own projection matrix, read from its memory |
| Near plane | 8 units | the same |
| Distance | a cell in the middle of the picture is as wide as the zoom says | declared: zooms, turns and tilts stay as they are |
| Height it turns about | the mean of the ground round the middle, a sixth of the distance to each side | declared |
| Eye | at least 30 units over the ground | declared |

The camera is `raster3d::Camera3` with a lens. Picking, dragging, zooming, names and tags ask the same calls as before, and those
answer in perspective. So the pointer, the tools and the picture cannot disagree. Names and coins
of what is drawn at less than 0.3 of the middle's size are left out, for on the horizon they would stand one over the other.

The original's range, from the whole map to beside a train, is **not** done: the zooms are ours.

## What is drawn

| | how | basis |
| --- | --- | --- |
| Ground | every cell, the map's own painted picture, smooth normals, the light of `raster3d` at noon | [`ground-picture-v1.md`](ground-picture-v1.md) |
| Grain | the original's `GroundDetail`, as much as the picture's fourth value leaves | the original's shader text. Its size (184 units), strength (1.6) and fading (1,500 to 6,000 units) are chosen by eye |
| Sea and rivers | the map's water table, smooth between cells, the bed showing near the shore, brighter at a low angle | table: the map. The rest is declared |
| Trees | the original's models at the original's places | [`woods-v1.md`](woods-v1.md). Drawn as far as 3 pixels high: declared |
| Buildings, bridges, trains | the models and places of the processor's view | as there |
| Track, drafts, boxes | the faces of the processor's view | as there; its rails show from the middle zoom on |
| Borders | lines on the ground | as there |
| The map of a cargo | its colours in place of the picture, no trees | [`cargo-map-v1.md`](cargo-map-v1.md), from cell to cell without steps |
| Sky and clouds | the original's `Clouds`, from a pale horizon to blue | colours measured on one picture of the original |
| Haze | from 9,000 units on, 55 % at the most | declared |

Not done yet: waves, narrow rivers, shadows, smoke, the sky by the hour, worn earth, track with the original's texture.

## Laying out

A view that moves gives the card the camera and the trains, and nothing else. What stands still is laid out round a place as
far as it is 3 pixels large, and again when the view has left that place by half its distance from the ground (500 units at the
least), or when something is built or a month begins. The track with its bridges is laid out apart from the rest, so that a line being
drawn, or one that grows before a watcher, costs only itself.

Over Shanghai on the cloud machine, with other work running beside it: buildings and houses 10 ms, track 2 ms, handing over 10 ms. Which trees
stand is worked out anew only when something is built or a month begins: 33 ms.

## Checks

| | |
| --- | --- |
| `crates/raster3d/tests/lens.rs` | what a pixel picks lies on that pixel and on the ground, and nothing stands before it, for 210 cameras over steep hills; the zoom's scale; a zoom keeps its point; what is behind the eye is not on the picture; track lies on the ground and is the same for every turn |
| `crates/gpu3d/tests/card.rs` | a thing is drawn where the camera says; near hides far; faces have one side; clear texture is seen through; the ground's picture lies north up; water, trees and lines are in their places; a lost card gives a reason. With one sample a pixel, and where things stand, models and trees with the four of a real card too |
| `crates/rt3play/tests/session_host_3d.rs` | track laid, a train bought and sent off by clicks in perspective, and the orders replay to the same digest; wheel and drag keep the ground under the pointer; with a lost card the picture is the processor's to the byte; the 2D view is the same |
| `crates/rt3play/tests/window_on_card.rs` | over a map of the installation: a cargo's map colours the ground and leaves it as it was, and the game's digest stays |

The tests that need a card run on Mesa's software Vulkan. Where there is none they print `skipped:` and check nothing.
A picture differs from card to card, so no digest of one is kept.

## Times

Cloud machine with four cores, no graphics card: Mesa's llvmpipe draws, one sample a pixel. China, forty pictures of a moving view.

| | processor's view | llvmpipe |
| --- | --- | --- |
| Shanghai, 32 pixels a cell, 1920 x 1080 | 32 ms | 130 ms, slowest tenth 208 ms |
| the same, 320 x 200 | not measured | 46 to 52 ms, slowest tenth 66 to 79 ms |
| a line being drawn there, the view at rest | 25 ms (1920 x 1080) | 24 ms (320 x 200) |

At 320 x 200 nearly all is work on corners, which a real card does itself, and laying out, which it does not.
**Not known: the time on a real card, and whether it runs on Windows at all.** It type-checks for `x86_64-pc-windows-gnu`.
