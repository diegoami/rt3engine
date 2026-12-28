# Decision 0010 — drawing on the graphics card

Date: 2026-12-27. Owner: diegoami. Status: **accepted**. The owner on 27 December 2026: "Add wgpu". Section
*As it was built* says where the work differs from the proposal.

## The question

The 3D view is drawn by the processor in whole numbers. The original's picture needs perspective, blended textures, some thousand
trees, water and shadows, in a window of 1920 × 1080 at 30 pictures a second. The present way has none of these
and takes 53 to 55 ms a picture at that size over Shanghai (four-core cloud machine, single first pictures; 14 to 48 ms at 1024 × 768).

## Proposal

1. **Add one library, `wgpu`** (31.0, *MIT OR Apache-2.0*), in a new crate `crates/gpu3d` that only `rt3play` uses. It speaks Vulkan
   and OpenGL on Linux, and Direct3D 12 and Vulkan on Windows.
2. **Draw off the screen and read the picture back** into the frame that `rt3play` has today. Window, panels, `--film` and `--screenshot` stay as
   they are, and so does `minifb`. Track B's work on the window is not touched.
3. **The present renderer stays** and is used where no graphics card is found, and with `--software`. Its golden pictures stay the
   check that is the same on every machine.
4. Pictures from a card differ in small ways from card to card. So they are tested by what they show (a tree here, sky there), on
   Mesa's software Vulkan, and never by a digest.

`engine`, `rt3-kit`, `client-core` and `rt3ctl` get nothing. `unsafe_code = "forbid"` stays: the trial needed none of ours.

## Measured, in a throwaway project

| | |
| --- | --- |
| New crates in the build | about 70 on Linux, 83 on Windows; the workspace's `Cargo.lock` has 71 today |
| Licences | MIT, Apache-2.0, Zlib, ISC, BSD-2-Clause, Unicode-3.0: no copyleft |
| Clean release build | 37 s more, four cores |
| Size of a program that draws with it | 6 MB stripped; `rt3play` has 10.7 MB, not stripped |
| Windows | type-checks for `x86_64-pc-windows-gnu`; **not run there** |
| Software Vulkan (llvmpipe) | works here: 1920 × 1080, half a million triangles, read back: 136 ms. Enough for tests, too slow for play |

**Not known:** the time on a real card. Reading back moves 8 MB a picture. I expect a few milliseconds and will measure it on the owner's PC with the first change.
If it costs too much, drawing straight into the window is the next step, and needs `winit` in place of `minifb`.

## What it leaves to the window

Two things of the window on Windows are not solved by this, for `minifb` stays: it does not tell the system that it handles **display scaling**, so a scaled
desktop blows the picture up, and it has no **full screen** (F11). Drawing straight into a `winit` window would bring both. Not tried.

## Not chosen

- **`winit` with `wgpu` at once**: it replaces the window under Track B's hands, and gains only the read-back.
- **OpenGL through `glow`**: smaller, but its calls are `unsafe`, which the workspace forbids, and it needs a second library to open a context.
- **A faster processor renderer**: no new library, but trees, blending and shadows at this size are far from 30 pictures a second.
- **A game engine** (Bevy and the like): several hundred crates for what we do not need.

The owner's yes is to `wgpu`, not yet to `winit`. That is proposed apart, with the times measured on a real card.

## As it was built

- `wgpu` is held at exactly 31.0.1 in `crates/gpu3d/Cargo.toml`, with the features `wgsl`, `vulkan`, `dx12`, `gles` and `std` and no
  others. `Cargo.lock` holds every version. Only `rt3play` depends on the crate.
- It began on trial, behind `--renderer gpu`. The owner ran it on their Windows PC and said on 27 December 2026: "yes, with the graphics
  card, make it automatic". So a real card is taken by itself. `F8`, a button of the launcher and `--renderer cpu` go back to the processor.
- Where there is no card, or it fails in the middle of a game, the processor draws and a line says why.
- The 89 packages that came into `Cargo.lock` for all systems are under MIT, Apache-2.0, Zlib, BSD-2-Clause, ISC or the Unlicense, most of them at our
  choice; one (`unicode-ident`) adds Unicode-3.0, which covers its tables. None is copyleft. (`cargo metadata`, the field `license`.)
- `rt3play` for Linux grew from 10.7 to 18.6 MB, not stripped.

What is drawn and how it is tested: [`gpu3d-v1.md`](../evidence/gpu3d-v1.md).
