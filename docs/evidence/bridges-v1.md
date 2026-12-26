# Bridges over water (v1)

2026-12-23 · [#377](https://github.com/diegoami/rt3engine/issues/377). Implemented in
`engine::bridge` (which water, which kind, how high), `engine::route`,
`raster3d::track` and `rt3play::world::bridges`. Claim level: the kinds, the widths,
the year, the prices, the deck heights and the models are the original's as **read** in
[track-laying-rules-v1.md](track-laying-rules-v1.md) and
[track-structures-v1.md](track-structures-v1.md), with the differences below; **no
original game was run**.

## What it does

A path has no new order. Every stretch of it that lies in water between two dry points
is a bridge, found from the path and the terrain wherever it is needed: by the session
for its price and its refusal, by the draft's preview, by the views.

- **Kind.** Wood. Over open water wider than 666 units (7.24 cells), a suspension
  bridge. Open water is a cell of shore class 1, 3, 4 or 5 in the map's own table
  ([terrain-cell-state-v1.md](terrain-cell-state-v1.md)); a river of any width is
  crossed on wood.
- **Year.** Open water of any width is crossed from 1895. Before it the path is refused
  (`OpenWater`, with the width and the year) and the window says why and what to do. A
  river is crossed at any time.
- **Price** in a game with costs: $150 a unit of water for wood and $601 for
  suspension, in place of the $70 of track. The book value counts it and undo pays it
  back.
- **Height.** The deck is level, 40 units over the water for wood and 120 for
  suspension, or as high as the highest ground under it. Ramps fall 5 a piece (0.15) to
  the ground on either side. Grades and trains use these heights.
- **Route** takes a bridge where there is no way over land, or where it is cheaper.

**Since #394** new games of every scenario but *Go West!* pay for the pieces of a bridge's deck,
$4,500 and $18,000 each on Easy, and for its ramps as banks of earth
([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)). Route then weighs its steps by their price.

## A game's version

New games from a map have `boot.bridges: 1` and the table of open water in their
digest. Absent, in every game made before and in a start from a save, track lies on the
water and costs what track costs, as it did. Both kinds of digest are pinned.

## Where it differs from the original

| Here | The original |
| --- | --- |
| water is a height of 0, as for stations and the ends of a path | the shore class, or a river flag. **Rivers and lakes above sea level are no water here and take no bridge** ([#613](https://github.com/diegoami/rt3engine/issues/613)), but for a rival's line since `rivals` 9 |
| water under 33.3 units, one piece, is filled in: no bridge, the price of track | looks at the middle of each piece |
| a narrow bridge is built and has a deck of at least four pieces | refuses a far bank less than four pieces away |
| the deck may be lower, so that a ramp of 8.75 a piece still reaches the ground before the path ends | refuses, or tries the steeper ramps |
| the deck's height is measured from the water | from the ground at the start |
| ~~the player chooses no kind; no stone, steel or double track~~ Since #427 as in the original ([building-structures-v1.md](building-structures-v1.md)) | the track pane offers wood, stone, and steel from 1865 |
| a bridge may bend; a span that bends more than 4 units from a model is drawn as the declared shape | straight, piece by piece |
| trains keep their speed | wood 0.5, suspension 0.9 of it |

No station stands on a deck or a ramp and no branch leaves one. The player builds no
bridges over dry valleys; tunnels and overpasses since #427 ([building-structures-v1.md](building-structures-v1.md)). Those that stand on a map are taken over since #420 ([standing-railways-v1.md](standing-railways-v1.md)). A ramp counts as very steep in the engine's
own grade bands, which are true slopes.

## The route search

It may run straight over water in its eight directions, from the last dry vertex to the
next one. It weighs a crossing by its price against track's. The search also weighs
grades, which cost the company nothing, so where its first answer has a bridge it looks
again: over land alone, and with bridges at four times their cost (declared). Of the
ways found it takes the cheapest. If there is none over land near by it looks up to 150
cells to the side instead of 60. This is not a proof of the cheapest way.

Measured on the development machine, optimised:

| Line | Before | Now | Time before, now |
| --- | --- | --- | --- |
| *Go West!*, Boston to Buffalo | 46,317 units | the same way | 0.14 s, 0.23 s |
| *Italy*, Rome to Milan | 23,313 units | the same way | 0.06 s, 0.12 s |
| *Italy*, Rome to Venice | none | 17,434 units, one wooden bridge | 0.15 s |
| *Italy*, Rome to Palermo | none | 39,420 units by the Strait of Messina, two wooden bridges | 0.27 s |

## Drawing

| Part | What | Claim |
| --- | --- | --- |
| wooden bridge | `BridgeSTWood_Section` every two pieces, `BallastCapST_Cap` at both ends | names and order measured in the maps |
| suspension bridge | `BridgeSTSuspension_CapR10`, sections of ten pieces, and `CapL10` or `Cap12` to `Cap18` for what is left | as above |
| their texture | `Infrastructure` | **inferred**: the models' coordinates fall on its planks, stones and girders; the name was not traced in the executable |
| where a model stands | its bounds fitted to its span; the last end turned about | declared; the stored poses are not decoded |
| rails and sleepers on the deck, the ramps' banks of earth | the view's own | declared |
| without an installation, or in a draft | planks on posts; two steel towers with straight cables | declared |
| 2D view and far zooms | a pale casing beside the track | declared |

The models are in `rt3_3DPW.PK4`; none of their data is in the repository.

## Checks

- `crates/engine/tests/bridges.rs`: both kinds either side of 666 units, rivers, a cut
  corner, 1894 and 1895, prices, book value, undo, replay, the deck and its ramps, what
  may not stand on them, and five maps for the route search.
- `crates/engine/tests/prices.rs`: a game without bridges pays the price of track over
  water, with the digest the engine gave it before this change.
- `crates/rt3ctl/tests/playthrough_eastern_canada.rs`: two older games' digests.
- `crates/client-core/tests/bridge_draft.rs`: the preview by year, the draft's shape,
  the original's division into spans.
- `crates/rt3play/tests/bridges_3d.rs`: the deck's pixels over the water at three zooms
  and none on it, a train on the deck, a model for every span.
- `crates/rt3play/tests/other_scenarios.rs`: *Italy*'s three lines laid with the mouse
  in a sandbox by what the window says next. Its gold also asks for a book value of $30M,
  which a sandbox does not reach.

```sh
cargo test -p engine --test bridges --test prices
cargo test -p client-core --test bridge_draft
cargo test -p rt3play --test bridges_3d --test other_scenarios
```
