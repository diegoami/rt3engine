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

## Water above the sea (`bridges` 2, #613)

Until 2026-12-26 water was a height of 0, so the Great Lakes and every river inland were land
to the player's track. In the original they are water by the map's own table, and Track C has
played it there ([water-track-played-v1.md](water-track-played-v1.md)). New games of every map but
*Go West!* have `boot.bridges: 2`:

- **The table alone says what is water,** for track, stations, the route search, the scripted
  player and the drawing. Lakes and rivers are drawn as water, on the small map too.
- **A river is bridged at any time; a lake from 1895,** a wide one on a suspension bridge whatever
  is picked.
- **No station has a shore cell among the eight about its own.** It may touch the outer cells of a
  river. Its own track lies on no water.
- **A drag let go over water lays its part on land,** up to the shore, and so does one to the far
  bank of a lake before 1895. The window draws and prices that part, and says why it ends there.
  A drag that begins in water lays nothing. This is the window's own and holds in older games too.
  At the sea it is **declared** to be the same: the original was played at lakes and rivers.
- **The deck stands over the bank it begins at** (40, or 120 for a suspension bridge) and at least
  10 over the highest ground on its way.
- **A ramp of 20 pieces or more is tried steeper:** 6.25, 7.5, then 8.75 a piece.

Held against the played figures, on *Germantown*, *Normal*. The lines are near Track C's and not
the same, for its page gives places on the screen:

| | Original | Here |
| --- | --- | --- |
| Lake Winnebago where it is 9 cells wide: the bridge | 26 pieces, $520,000 | 26 pieces, $521,500 with trees; 24 on a line beside it |
| its two ramps | $442,000 | $389,000 and $453,000 on two lines |
| a ramp at Lake St. Clair | 17 or 18 pieces, $336,000 to $440,000 | 17 and 19 pieces, $279,000 and $350,000 |
| a wooden piece | $5,000 | $5,000 |

So the ramps are dear here as there. At Lake St. Clair they are lower than the played ones, on
another line of 36 pieces for its 62. How much of that is the ground was not looked at.

A game made before keeps `bridges` 1 and its digests; `tools/fixtures/session-bridges-1` is one
whose line runs straight over Lake Winnebago. In a new game that order is refused, and the
search goes round.

## A game's version

New games from a map have `boot.bridges` and the table of open water in their
digest. Absent, in every game made before and in a start from a save, track lies on the
water and costs what track costs, as it did. Both kinds of digest are pinned.

## Where it differs from the original

| Here | The original |
| --- | --- |
| water is a height of 0, as for stations and the ends of a path | the shore class, or a river flag. ~~Rivers and lakes above sea level are no water here~~ since `bridges` 2 as in the original |
| water under 33.3 units, one piece, is filled in: no bridge, the price of track | looks at the middle of each piece |
| a narrow bridge is built and has a deck of at least four pieces | refuses a far bank less than four pieces away |
| the deck may be lower, so that a ramp of 8.75 a piece still reaches the ground before the path ends | refuses, or tries the steeper ramps (since `bridges` 2 here too) |
| the deck's height is measured from the water, until `bridges` 2 | from the ground at the start |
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
