# Our 3D picture beside the original's (v1)

2026-12-27 · Track D. Twelve pairs, the original 1.05 on the left and `rt3play`'s view on the right, on *British Isles* and
*Eastern China*. The pictures show the original's art, so they are private: `.cache/track-d/pairs/` of the session that made them.

## The original's ground is not white

Earlier captures of the 3D view, [the interface reference](original-ui-reference.md) among them, show a white or pink ground.
**That is no winter and no missing file.** The shipped `Data/Configuration/engine.cfg` holds 1 in the word at byte 196. The program
(`0x0051ef20`) then clears its flag for hardware lighting, makes none of its shaders, and draws the ground on an older path, which
Wine 9 shows without its texture. With 0 there, in the staged copy, the same program under the same Wine draws the ground whole.
The words at bytes 4 and 8 are the picture's width and height; 1024 × 768 was used.

*Not tried:* what native Windows shows with the word at 1; other Wine versions.

## The differences, the worst first

| # | The original | Ours on this day |
| --- | --- | --- |
| 1 | The ground is a painted picture of the whole map: woods, fields, bare hills, snow, brown earth in *Eastern China*'s west | One flat green on every map |
| 2 | A perspective camera, from the whole map to a few units over the grass, with a horizon | Parallel projection, looking down 20° at least: no horizon, no depth |
| 3 | Smooth ground, lit softly over each cell | Each half cell has one shade, so squares and stairs show |
| 4 | Dark sea with the bed showing at the shore, waves along the coast, rivers as smooth ribbons with a current | One bright blue, in stairs of whole cells; rivers wider than the original's |
| 5 | Trees by the thousand near the camera, in woods, along rivers and in towns; crop fields | None |
| 6 | Sky with clouds, colours by the hour, sun and glare; the land's edge stands against the sky | None; black beyond the map |
| 7 | Grain of grass or earth close by | None |
| 8 | Shadows of trees and buildings; brown worn earth around buildings | None |
| 9 | Buildings lit from the sun's side | Same models, much darker, one shade a face |
| 10 | Track with a stone bed that stands over the ground, sleepers and rails with their textures | Plain coloured strips; good in shape |
| 11 | Smoke from chimneys and engines | None |
| 12 | Town names in white with stars, growing with nearness and fading with distance | Small boxed letters, coin signs over industries |

Since then: the first and the ninth are gone, the third and the fourth in part ([ground-picture-v1.md](ground-picture-v1.md)), and the fifth is gone but
for shadows ([woods-v1.md](woods-v1.md)).

In the pair of the train, our view of the save shows *Gloucester*'s station as a plain box and no train. **Found and mended:** a game begun
from a save has each of its stations under a new number, and the view drew the save's mark for it as a second building, without a type. The box
stood around the station's own model and hid the train. Such a station now also keeps its own style, where it was drawn as a clapboard one.

## The original's camera, measured

Read from the running program's own matrices at 1024 × 768: perspective, 96.7° across and 80.3° from top to bottom, nearest plane
at 8 world units, in the same world units as ours. A focus on a town put the eye 597 units over sea level, looking down 34.5°.

## What this Wine cannot tell

- Speed: it draws in software. Not measured.
- The exact colours of a real graphics card of 2003. Texture filters and fog may differ a little.
- Smoothing of edges, and sizes over 1024 × 768, were not tried.

Pictures from the owner's own PC would settle the colours. Best are the same places: London and Shanghai by *F*, then *Shift+Tab*.

## Reproduce

Stage the original (`tools/oracle/drive.py … --profile vanilla-105`), put 0 in the word at byte 196 of the **staged** copy's
`engine.cfg`, never in the installation, and give the driver these keys: `key f`, `type London`, `key Return`, `key shift+Tab`, `shot london`.
Our side needs no window:

```sh
cargo run --release -p rt3play --example look -- "British Isles" 1024x768 <folder> london=London,32,0,1
```
