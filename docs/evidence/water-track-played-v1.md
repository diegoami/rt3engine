# Laying track over rivers and lakes, played (v1)

For [#613](https://github.com/diegoami/rt3engine/issues/613), 2026-12-26: what [track-laying-rules-v1.md](track-laying-rules-v1.md) reads in the program of a person who lays track over water above sea level, played in the original.
Vanilla 1.05, *Germantown*, *Normal*, 1 January 1850, paused; for 1896 the same save with its year authored, which the game takes. Claim level: *played*, on one map. The runs are private; each case was declared before it was run, the later ones after the first runs (see [below](#declared-and-wrong)).

## In short

**The readings hold, prices to the dollar.** A river is bridged at any time. A lake is not crossed before 1895: the track stops at the shore. From then on a narrow one is crossed on the bridge picked, and a wide one on a suspension bridge. So the player's track in this engine, plain over lakes and rivers, is not as in the original.

## Across

| Case | What was laid | Price of the bridge | The whole drag |
|---|---|---:|---:|
| **River** (Mississippi), 1850, wood | Whole. **9 bridge pieces**, from the first cell of water to the first dry one, 8 of them over the water; the deck is level | 9 × $5,000 + $3,000 of trees | 34 pieces, $149,325 |
| The same, 1896, wood | the same | 9 × $5,000 + $3,750 | 35 pieces, $160,666 |
| **Narrow lake** (Winnebago, 5 to 6 cells), 1850 | **up to the shore**, no bridge, no message | none | 33 pieces, $124,264 |
| The same, 1896, **steel** | Whole, 15 bridge pieces, 14 over the water | 15 × $10,000 + $1,500 | 73 pieces, $391,912 |
| Beside it, 1896, **wood** | Whole, 17 bridge pieces, 16 over the water | 17 × $5,000 + $1,500 | 75 pieces, $273,651 |
| **Wide lake** (Winnebago, 9 cells), 1850 | up to the shore | none | 38 pieces, $109,524 |
| The same, 1896, *wood picked* | Whole, on a **suspension bridge** of 26 pieces, 24 over the water | 26 × $20,000 | 92 pieces, $1,082,589 |
| Lake St. Clair and the river beyond, 1896, *wood picked* | Whole, on **one** suspension bridge of 62 pieces | 62 × $20,000 + $9,000 | 107 pieces, $2,054,352 |

- What is over the round sum is a multiple of $250, as read for trees.
- **The deck:** the suspension bridge over Lake St. Clair stands at 295 where the shore is at 175: 120 over it, as read. The wooden ones stand 151 and 156 high at the river.
- **The ramps of a suspension bridge are dear**: 17 or 18 pieces and $336,000 to $440,000 on a side where the land is flat, up to $44,000 a piece. For the wide lake the ramps cost $442,000 beside the bridge's $520,000.
- Without the money for it nothing is laid: "Your company doesn't have enough money to build that!"

## What the program says

| Where | In red at the pointer | In the line at the bottom |
|---|---|---|
| The pointer over a **lake, 1850** | "Invalid Position / Over Water / (Suspension Bridges Unavailable)" | "You can't cross open water (oceans or lakes), until suspension bridges become available in 1895." |
| Over a **river, 1850**, or over a **lake, 1896** | "Invalid Position / Over Water" | "You can't begin or end track laying in a body of water (though you may be able to bridge over it if you start on land and drag your mouse over the water.)" |
| On the far bank of a lake, 1850 | **no word**: the line ends at the shore, with its price at the pointer | "Cost = $64K" |

The words stand there while the pointer is over the water, whether a button is down or not.

- **A drag that begins in the water** lays nothing: lake 1850 (twice), lake 1896, river 1850.
- **A drag let go over the water** lays the part on land, up to the shore: river 1850 ($52,885), lake 1850 from two starts, lake 1896 ($70,033).

## Stations

*Medium*, 1850. Eleven were asked for at 0 to 6 cells from the first water, and all were built, at times not where the pointer was: with *Flexible*, as the pane begins, the station moves to a place that is allowed. One aimed into the lake was set down 2.4 cells away.

- **No station has a cell with a shore class among the eight about its own**; the nearest is two cells off, in six of the eleven. **The river's outer cells, which have the flag alone, may touch it**: two stations stand beside one. Both as read.
- With *Locked*, or too far out, it is refused: in the middle of the lake, at its shore, and in the middle of the river. The place is red, and the line says **"Invalid building location - too close to another building, ocean, or other object"**.

**How *Flexible* looks for a place** (read, `0x00508040`; not measured in play, but for the 2.4 cells above):

- **A station with track within 8 cells of the pointer** first tries to lie on one's own free track, with its place and direction. If that is allowed nowhere, it tries places beside track. In both it turns by 22.5° at each place. Towers and sheds skip the second.
- **Otherwise, and for every other building,** it turns by 30°, beginning with the angle the player has set.
- **Where:** at the pointer, then on rings half a cell apart out to 3 cells, in twelve directions. The nearest allowed place counts, and there the first turn that fits. Beside track a worse angle to it counts like a longer way.
- **If nothing fits** it stays at the pointer, in red.

A station that would serve no town is placed without a word (`0x00507e80`; read). One that touches no track is yellow instead of green.

## Declared, and wrong

- **That the original's default is wood** (track-laying-rules-v1.md; declared so for 1896 too): when the pane was first opened in 1896 **steel** was picked, which nobody had chosen. After wood had been picked in one run it was wood in the next runs, so the program seems to keep the choice from game to game.
- **That the words of the lake stand on the far bank too**: nothing says why the line ends.
- **That a drag let go over the lake in 1850 lays nothing.** Two runs from one start gave that, and I took it for the rule; from two other starts the part on land is laid. That start lies beside a building. In 1896 track was laid from it. Why not in 1850 is **not known**.

## What it cannot say

- Stone, double track, ramps on steep banks and bridges in *Never* and *Common* were not laid; nor was a train run over any.
- 1895 itself was not tried: 1850 refuses, and the program names the year.
- A station beside a bridge was not tried.

## Do it again

`python3 tools/oracle/play_stage.py vanilla-105 START.gms STAGE NAME`, the start a save of *Germantown* with a company. The stage pauses, clicks the small map at (72, 488) for the Mississippi, (90, 408) for Lake Winnebago or (154, 430) for Lake St. Clair, zooms by `holdkey 0.6 shift Up` and `holdkey 0.4 shift Up`, opens the track pane with `hold 211 420` and drags:

| | |
|---|---|
| River | `drag 235 290 285 290 335 290` |
| Narrow lake | `drag 330 230 426 238 521 247` |
| Wide lake | `drag 318 172 425 182 532 193` |
| Lake St. Clair | `drag 408 290 417 192 426 94` |

(Seven points each in the runs.) The pieces, their structure and price were read with `rt3_kit::rail::track_state`, the cells with `rt3_kit::cellstate`. For the year both packed dates and the four minute counters of the save were changed; the runs of 1896 with a wide lake had $10,000,000 authored.
