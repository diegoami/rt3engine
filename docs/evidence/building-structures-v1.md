# Building double track, bridges of three kinds, tunnels and overpasses (v1)

2026-12-24 · [#427](https://github.com/diegoami/rt3engine/issues/427). Implemented as
`engine::laying` (how a path is laid, tunnels, overpasses), `engine::track` (`double.rs`: which pieces are double),
`engine::session` (`double.rs`: a second track, and the map's limit), and `rt3play::host` (`laying.rs`: the window).

Claim levels: **corroborated** where two independent records agree, **inferred** where the
code reads so and nothing contradicts it, **unknown** where neither helps. Addresses are of the
executable, base `0x00400000`; `RT3.lng` numbers are the strings a function shows. **No original game was run.** What the engine does
instead is under [*Declared*](#declared). The numbers of laying itself, and how they were read, are in
[track-laying-rules-v1.md](track-laying-rules-v1.md); this record adds what was still open there.

## What the original does

| What | Level | Where |
| --- | --- | --- |
| **The pane:** single, double and bulldoze; wood and stone before 1865, wood, stone and steel from then on; how often tunnels and bridges over valleys are built; overpasses on or off | inferred; the pictures and the layout are the game's | `0x0050d2d0`, `0x0050e5c0`, controls 39002 to 39013 |
| It begins with one track, wood, tunnels and bridges on *Average*, overpasses on. A click on a frequency goes one down, and from *Never* to *Common* | inferred | `0x00484590`, `0x00402cb0` |
| A suspension bridge is never offered to a player | inferred | control 39017, the editor's |
| **Price a piece**, beside the ground's: wood and overpass $5,000, steel $10,000, stone $15,000, suspension $20,000, tunnel $25,000 | **corroborated** by what the maps record as paid | `0x0048abf0` |
| **Double track costs 1.666 times as much**, on the ground and on a structure | **corroborated**: a double steel piece 16,660, a double electric tunnel piece 42,649 | `0x0048abf0` |
| **A second track beside one that is there costs 1.5 times the difference**, so that doing it later is dearer by half | inferred | `0x0048abf0` |
| How: by laying with *Double* on along the company's own track. Each piece passed is made double. Nothing is asked first; Undo makes it single again | inferred | `0x0049bd40`, `0x0048f4c0`, `0x00489e90` |
| **Wood never carries two tracks**, and a wooden bridge is refused | corroborated by the help text (3838) | `0x0048f4c0` |
| A stone, steel or suspension bridge, a tunnel and an overpass get their second track **as a whole** | inferred | `0x004a2c70` |
| A piece between a double and a single one is one *in between*, at the double's price | inferred | `0x00490200` |
| **Speed on a bridge**: wood 0.5, steel 0.75, suspension 0.9, stone all | inferred, and in order with the help texts (3838 to 3840) | `0x005f3a50` |
| **What a bridge spans**: up to 20 pieces of open water, whichever of the three was picked. Over more the bridge is a suspension bridge | inferred, and corroborated by the maps: every suspension run is longer and every other run over open water shorter | `0x004a1bd0` |
| The rail stands 40 over the water with steel and wood, 50 with stone and 120 with suspension | inferred | `0x005f3414` |
| **A tunnel** begins where the track would climb over a piece by more than an angle: 0.7 with *Rare*, 0.35 with *Average*, 0.2 with *Common*; where the ground four pieces on is no lower; and where the hill is 175 or more over the entrance, with no river on it. It ends at the first place beyond that is no higher than the entrance and nearly level, is at least five pieces long, slopes by less than 0.5, and needs three plain pieces before it | inferred | `0x004a3810`, `0x004a0d20`, `0x004a1440` |
| It is lined with brick before 1920 and with concrete from then on, at one price | inferred | `0x004a1820` |
| **An overpass** is built with the setting on where two lines cross at more than 34°. Its rail is 31 over the lower one, and the ramps rise by 5, 6.25, 7.5 or 8.75 a piece, the first that gets there within 20 pieces. Otherwise, or where a junction or an end is in the way, the lines cross on the level | inferred, and measured on *Greenland Growing* and *War Effort*, whose overpasses are 2 or 3 pieces | `0x00495720`, `0x00495b80`, `0x00492610` |
| **A map can limit how much track is laid**: a word of the map turns it on, a company starts with 50 pieces, and the events set or add (effect 16, *track pieces that may be built*). A new piece takes one, a double one two, a second track one more; undo and the bulldozer give them back; laying stops where none is left | inferred; five maps have the word and events for it | `+0x4aaf` (2576), `0x00428420`, `0x004240a0`, `0x00431b20`, `0x00493cf0` |

The five are *Central Pacific*, *Italy*, *Japan Trembles*, *Greenland Growing* and *Southern Pacific*; the first three are offered. **Not found:** whether the ramp of a double structure is priced in any other way, and what trains do at a level crossing.

## In the engine

Two orders beside `build-track-path`, which stays as it was and means one track, on wood, over the hills and across other lines:

- `lay-track`: a path with `double`, `bridge` (`wood`, `stone`, `steel`), `tunnels` (`never` to `common`) and `overpasses`. **It names only what the path makes use of**; a path that uses none of it is a `build-track-path`.
- `double-track`: stretches of pieces that get a second track. A structure gets it as a whole, and what is double or on wood is passed over.

Older logs have neither, so no game changes by them, and older games can be given them. They are kept, replayed, resumed and undone as all orders.

- **Bridges.** The kind that was picked carries the track over rivers, and over open water of up to 20 pieces; more takes a suspension bridge. Open water still waits for 1895, as before.
- **Price, upkeep, book value and miles** follow the original's factors, on the ground and on structures. A double piece counts twice for miles. A map's price of bridges and of tunnels (effects 64 and 65) holds.
- **Trains** go at the speed the kind of bridge allows. Two that meet pass each other on two tracks, on built track as on what stood.
- **What refuses:** a steel bridge before 1865; too little cash, with the price; a second track where all is double, or on wood alone; and no track left to lay.
- **Taking down** a piece takes both its tracks. A structure goes as a whole.
- **The limit** is `boot.track_limit` 1, for new games with costs on maps that have the word. Without it a game is as it was: two games made with the version before are pinned with their digests.

## In the window

By mouse alone, at 800 × 600, in the original's places and with its pictures:

- **Single, Double and Bulldoze** choose what a drag does. **Wood, Stone and, from 1865, Steel** choose the bridge. *Tunnels* and *Overpasses* are plain buttons below them that say their setting.
- **New track** is dragged as before. The panel says the price, and what the line takes: *Takes: a steel bridge*, *a tunnel*. What refuses it is said before the button is let go.
- **A second track:** with *Double* on, a click on a line of the player's own chooses it from junction to junction, and a drag along it a part. **Then it asks**: how many pieces, what it costs and what cash is left, the upkeep before and after, what stays single on wood, and how much track the map still lets the player lay.
- **Double track looks double**, close by with four rails and from afar with two lines, in the flat view too: what is built, what stood on the map, and another company's. A double bridge has the original's own double models. Trains keep to the right, declared.

A railway of a game that was begun before there were bridges has the bridge buttons dimmed, and they say why.

## Declared

- The question before a second track is laid, and the click and *Whole line*, in place of laying over it.
- A path is one line and not laid piece by piece. So it is refused as a whole where the map's track runs out, where the original's stops there.
- A tunnel or a bridge can bend with its line. A tunnel has the hill over it all along. The three plain pieces it needs are asked at the ends of a path too.
- An overpass's deck is three pieces long. Trains do not wait for each other at a level crossing.
- The *Route* button finds its way over land and water with the chosen bridge and number of tracks, but plans no tunnel and no overpass.
- A bridge that stands keeps its kind; to change it, it is taken down and built again.
- The limit holds in games with costs. In a sandbox it does not, as the map's other bans.
- Portals and overpasses are the engine's own plain shapes.

**Bridges over dry valleys** (2026-12-28), by the original's code at `0x004a3810`, `0x004a2640`, `0x004a1bd0` and `0x004a1df0`, and **played**, [below](#over-a-valley-in-the-original):

- **Where one begins:** where the track falls over a piece of track by more than the setting takes: *Rare* 1 rad, *Average* 0.7, *Common* 0.4 (156, 84 and 42 %; `0x005f33f4`). It begins with *Average*, as in the original.
- **Where it ends:** the first dry point ahead that lies as high as the start decides whether there is a bridge, and how high; it has to come before the end of the drag. The bridge then ends with an odd piece, five at least, before the first that comes out within 10 of the deck. Heights are those in the middle of a piece. No depth and no length is too great: the only bound found is the end of the drag.
- **Its deck** is level, 10 units over the highest ground on its way, on the kind of bridge that was picked, at that kind's price. Water at the bottom lies under the same bridge; over open water by the years and widths as ever.
- **It makes ways that were refused:** plain track lies on no ground steeper than 103 %.
- **Declared:** level ground on the far side ends a bridge too, where the original asks for higher; both ramps must reach dry ground, or there is no bridge; and the other companies lay none yet: they do at *Average* by `rivals` 13, which no new game has.
- **The button** *Bridges over valleys* stands over *Route*. Four settings, one down with each click. *Route* plans no such bridge, as it plans no tunnel. `lay-track` says `valleys` only where a path uses it, so older orders read and come out as they did.

**How often it comes,** straight lines from each town to its five nearest, a count within this engine:

| Map | Lines | *Rare* | *Average* | *Common* |
|---|---:|---:|---:|---:|
| *Britain* | 101 | 1 | 2 | 14 |
| *Germantown* | 169 | 0 | 9 | 48 |
| *Italy* | 101 | 4 | 19 | 55 |
| *Crossing the Alps* | 57 | 11 | 25 | 31 |
| *Rhodes Unfinished* | 168 | 11 | 24 | 52 |

**They can be far longer than those on the original's maps,** which have up to 39 pieces and stand up to 269 over a valley: 155 pieces in *Germantown*, and 1,241 over the ground on *Rhodes*. A person drags shorter lines, and sees the price first. Tests: four in `crates/engine/tests/structures.rs`, and by mouse in `window_structures.rs`.

### Over a valley in the original

2026-12-28, vanilla 1.05, *Germantown* from a start of January 1850, *Normal*, the clock stopped. Two drags over one dry valley, each at all four settings and taken back after each. What the settings would do was written down before; where the drags would lie was not known to the piece.

| | Line a, 33 pieces | Line b, 32 pieces |
|---|---|---|
| *Average* and *Common* | one wooden bridge, pieces 7 to 22, deck at 515 | one wooden bridge, pieces 6 to 21, deck at 538 |
| *Never* | track up to the valley's edge | the same |
| *Rare* | up to the edge, as said | **up to the edge; a bridge was said** |
| Paid | $179,201 | $217,775 |
| **Here, on the same lines** | the same pieces, 515, $175,529 | the same pieces, 538, $212,798 |

- **The first draft was wrong and was mended by this.** It took the ground at the ends of the pieces and gave 16 pieces and a deck 3 to 13 too high. Read again, the program takes the middles and ends with an odd piece; no number was fitted.
- **The wrong word on *Rare*** came of the same: the slope is that of the rails, which ask for the highest ground across them, and not that of the ground.
- **The price is 2 % lower here,** in the earthworks at the bridge's ends. A bridge piece costs the same.
- *Not the same here:* a drag that cannot cross lays nothing and says why, where the original lays the track up to the edge.

**The original's own companies** have no bridge over dry land among some 1,370 pieces that they laid in our saves (*Germantown*, *Southern Pacific*, *Poland*). With `rivals` 13 they have none here either, in 8 games each of *Germantown*, *Southern Pacific*, *Orient Express* and *Third Republic*; those games come out as without it.

**Not built:** a branch from a bridge, a ramp or a tunnel; the suspension bridge as a choice, as in the original.

## The scripted player

It lays second tracks where its trains wait, by one rule for all maps (`rt3play::player`, `double.rs`), and none on a map that limits track. It lays no tunnel and no overpass, and builds on wood.

**The limit costs it medals:** *Japan Trembles* is lost with seeds 7, 8 and 9 where it was won, and *Italy* and *Central Pacific* win less in four plays of six. In *Japan Trembles* the player went without the 300 pieces that the map gives them, by a fault that is gone since #429 ([rivals-v1.md](rivals-v1.md)); it is lost without it too. **Second tracks are no clear gain:** of the 87 plays of the other 29 scenarios three win a better medal and one a worse,
and 37 have a higher book value and 40 a lower. The figures are in [scenario-plays-v1.md](scenario-plays-v1.md#second-tracks-and-a-maps-limit-to-track).

## Checks and commands

`crates/engine/tests/structures.rs` (price, year, wood, second track, taking down, tunnel, overpass, each with replay and undo), `crates/engine/tests/events.rs` (the limit),
`crates/client-core/tests/bridge_draft.rs` and `crates/raster3d/tests/track.rs` (a train on its own track, and four rails), `crates/rt3play/tests/window_structures.rs` (by mouse at 800 × 600),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (*Central Pacific* saved and resumed with a double line, and two games of the version before with their digests).

**In the real program** on Linux (Xvfb, 800 × 600, 2026-12-24) a second track along a part of a line of *Poland* and a new double line were laid with pointer events alone, by a script that is not kept; both orders were
in the log. Tunnels, overpasses and bridges were tried in process alone, over the same input path. No journey of `tools/x11-journey.py` has a step for these buttons, and nothing ran on Windows.
