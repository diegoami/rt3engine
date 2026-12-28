# How the original lays track and what it charges (v1)

Claim level: **rules and constants read from the executable; the prices are
confirmed to the dollar by what shipped maps record**. Established 2026-12-23,
[#142](https://github.com/diegoami/rt3engine/issues/142) (gap G8) and
[#139](https://github.com/diegoami/rt3engine/issues/139). The fields named here are in
[track-structures-v1.md](track-structures-v1.md). It changes no engine
behaviour. Addresses are the image's, base `0x00400000`. Nothing was run in the
original.

Each statement below is one of: **read** (from `RT3.exe`), **measured** (over
the ten shipped maps and two saves that hold track), **stated** (the string
table, the manual or the owner's play frames) or **inferred**. The rules are
read unless marked otherwise. A piece is 33.3 units (0.362 cells).

## What a piece costs

`0x0048abf0`, the only price of track. A preview is the sum over the new pieces
after grading (`0x0049af50`), and the same sum is paid (`0x0049ae00`).

1. The track itself:
   - on the ground and on ramps:
     **1000 + 100 × B × fill^1.2 + 700 × B × grade^1.13**, truncated after each
     term. `fill` is the rail's height over the ground at the piece's middle less
     3, at least 0. `grade` is the displayed grade in percent (below);
   - on a bridge, in a tunnel, on an overpass: 1000.
2. The structure:

   | Structure | Added | Piece | A unit of length |
   |---|---:|---:|---:|
   | wooden bridge | 4,000 | **$5,000** | $150 |
   | overpass | 4,000 | **$5,000** | $150 |
   | steel ("iron") bridge | 9,000 | **$10,000** | $300 |
   | stone bridge | 14,000 | **$15,000** | $450 |
   | suspension bridge | 19,000 | **$20,000** | $601 |
   | tunnel | 24,000 | **$25,000** | $751 |

   Bridges and overpasses take the *bridge* effect, tunnels the *tunnel*
   effect. The kinds' multipliers 10, 15, 20, 5 are at `0x00621a34`.
3. **Double track and transitions: both amounts × 1.666.**
4. The cell under the middle: **$250 for each tree-count step** (0 to 7), or
   $2,000 where the building grid at `0x0062b300` is set. What sets that grid
   apart from a building's blocking cells is not settled.
5. **Electric: + $600 single, + $999.6 double**, on any structure.
6. All of it × the *overall* effect × the economy × the company's factor,
   truncated after each.

| Factor | Values | Address |
|---|---|---|
| effects 61 to 65 | overall, graded (`B` above), electric, bridge, tunnel: the products of the map's, company's, chairman's and territory's percentages, at least 0.01. **The electric one is computed and thrown away**, so it changes nothing here | `0x00436590` |
| economy | 0.8, 0.9, 1.0, 1.1, 1.2 by the state 0 to 4; depression to boom (order inferred) | `0x005f3390` |
| a human's company | **0.9, 1.0, 1.05, 1.1** by the difficulty 0 to 3 | `0x00424140`, `0x005f3cf8` |
| a computer's company | 1.0, 1.0, 0.95, 0.9 at first, by the same difficulty; the company's own field `+0xd31` moves it toward the other row | `0x005f3d08` |

The year changes no price. That a human pays less at the easy level, and a
computer opponent more, is stated in the manual (*Skill level*).

**Upgrades.** Doubling or electrifying a piece already paid for costs **1.5 ×
the difference** between the new price and the old one. The manual states
that laying single and doubling later is dearer than double at once.

### Against what the maps record

Each piece keeps what was paid for it (`+0x230`). Measured:

- **Every paid bridge, tunnel and overpass piece outside *War Effort* costs
  its table price plus 0, 250, 500 … 1,500**, the trees, except two pieces
  that are $1,600 over it. Of these 1,273 pieces 980 cost it exactly. Examples: 5,000,
  10,000, 20,000, 25,000; double steel 16,660; double electric steel 17,659;
  electric tunnel 25,600 and double 42,649.
- *War Effort* was laid plain and electrified later: a stone piece records
  15,900 = 15,000 + 1.5 × 600, a double steel one 18,158 = 16,660 + 1.5 × 999.
- Single ground pieces outside *War Effort* record a median of 1.00 to 1.10
  times the formula. Pieces scatter by a factor of two or more either way: the price was taken
  when the piece was laid, and trees, and later grading beside it, are not in
  the comparison.

So the factors were 1 when these maps were laid, and items 1 to 5 stand.

### Against the prices shown in play

| Shown | By the rule | Verdict |
|---|---|---|
| *Texas Tea*, El Paso to Ciudad Juarea, $224K (E60, 15:08) | a straight line between the two city markers is 58 pieces: 37 on the ground and 21 of bridge, $184K with wood and $289K with steel, trees left out | consistent with wood; the end points, the kind and the map's effects are not in the frame |
| *Go West!*, about $238K from Boston to Lowell ([costs-v1.md](costs-v1.md)) | 96 pieces straight, no bridge: $150K at the easy level, $93K to $241K as the ends move by up to 4 cells, trees left out | right size, low |
| *Go West!*, segments of $24K and $13K | the cheapest piece at the easy level is $900, so at most 26 and 14 pieces, 890 and 480 units | consistent; no length can be read from the frames |

The first two are a sketch of the layer (straight line, three smoothing
passes, the bridge rule below), not a run of the original.

### Against the engine's $70 a unit

**Correction (2026-12-23, #394):** a new rail lies 4.5 over the ground, so a level piece
costs $1,162, not $1,000: $35 a unit, $31 at the easy level. The trees are now read
too, and the model of the engine's new games comes within 0 to 3 % of what four files record
([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)). The rest of this part stands as written.

Flat ground without trees is **$30 a unit** ($27 for a human at the easy
level). What was really paid for single plain ground pieces averages $54 and
$56 a unit in the two saves and $72 to $108 in five maps. So $70 is a fair mean
over hilly land and more than twice the price of a plain. Because the grade's
term is nearly linear in the climb, a slope costs about what it climbs: $350 a
unit of height, however it is spread.

## Grade

- **The displayed grade is not rise over run.** `0x0048a790` takes the rise
  along the piece × 0.0050928, times 100. Over 33.3 units that is **16.96 × the true
  slope**: a displayed 6 % is a true 35 %. This function was described in
  [track-piece-accessors-v1.md](track-piece-accessors-v1.md) as a difference
  across an end edge; its arguments are corners T1 and T3, so it is the rise
  along the piece.
- **Colour** (`0x0048a7f0`, `0x0051dfc0`): a continuous ramp over 0 % to 6 %
  displayed. No red below 0.8 %, both colours full at 3 % (yellow), no green
  from 5.2 %, unchanged above 6 %. There are no three bands, whatever the help
  text suggests.
- **A grade limit exists**, though no message names it. When the ground
  between the middles of an ordinary piece's two ends is steeper than
  **0.8 rad (103 %, displayed 17.5 %)** the layer stops there and keeps what it
  has (`0x004951f0`, called at `0x0049f0e9`). The first piece, bridges and
  tunnels are exempt. Measured: 2 of 16,914 ordinary and ramp pieces have a rail steeper
  than that, both on *Greenland Growing*.
  **In the engine since `bridges` 3** (2026-12-27): a line with such a piece is refused as a
  whole, `TooSteep`, where the original stops before it. The piece after a bridge, a ramp or
  a tunnel is exempt too, as there. The search for a way takes a slope aslant or leads round
  it. Before, nothing was refused for its slope: of the lines that the scripted player laid,
  4 of 31 and 2 of 31 on *Crossing the Alps* were too steep in two plays that won gold, up
  to 325 %; 5 of 63 on *Mexico*, 1 of 36 on *Italy*, none on four other maps.
  Eleven plays on four maps with the bound and without it: none too steep any more, and ten
  of the eleven with the same medal or loss; *Mexico* 7, gold before, is lost.
  **A tunnel of itself** (*Average*, over 36 % into a hill of 175 or more) is bored where the
  player's setting asks for it, as the window's does from the start. The scripted player
  orders none, which the original's *Never* allows as well.
- A service tower on existing track needs a displayed grade of at most 5.5 %
  (`0x004197e0`). *Corrected 2026-12-26: this said any station*
  ([service-buildings-v1.md](service-buildings-v1.md)).
- **The ground of a station** (`0x00415020`; read again 2026-12-27). A slope refuses none: the
  ground under it is made flat, whatever it is. Only corners that another building holds
  already are asked, and one that lies more than 40 from their mean refuses it (text 191).
  Text 2906, *too steep*, is for the water tower alone. **This engine does not ask it.** What
  that spares a player: of 293 places where the scripted player tried a station, in seven
  plays on five maps, the original would have refused at most one (*Third Republic*, 50 off),
  and made 63 flat that are uneven by more than 40. Counted from our heights, which no
  building has levelled, so it is more likely too many than too few.
- **Grading** (`0x00496070`): rails start 4.5 over the highest ground under
  the piece, are averaged three times with weights ¼, ½, ¼, then relieved of
  peaks and bends, and are kept at least 1.5 over the ground. Structures and
  ramps are held fixed.

## The route and its curves

- **The original does not search for a cheap or level route.** `0x0049cc40`
  takes the straight line from the start to the cursor and only bends it round
  blocked cells. Slope and water do not enter.
- A piece turns by what the remaining distance needs, but by **0.1 rad if that
  is more than enough** (`0x0049d380`), a radius of 333 units. Measured: the
  sharpest tenth of the joints starts at 0.10 in six of the twelve files, and
  lower in the rest.
- Joining existing track at both ends uses two arcs and a straight of radius
  **3.62 cells (333 units)**. If that route is longer than twice the direct
  distance, 1.81 cells (167 units) is tried, and then the join is refused
  (`0x00498320`).
- Track leaves or meets an existing end within **0.6 rad (34°)** or not at all.

**This engine's lines bend more sharply than those in the original's maps** (measured 2026-12-27). Its bends have radii of 276 down to 60 units ([ui-track-drag-v1.md](ui-track-drag-v1.md)), which were declared, not read. How far one piece of 33.3 units turns from the last:

| | Joints | Nine in ten up to | 99 in 100 up to | Over 0.11 rad | Over 0.21 rad |
|---|---:|---:|---:|---:|---:|
| *Southern Pacific*, the map's own track | 2,041 | 0.100 | 0.100 | 0.1 % | 0 |
| *Poland* | 1,648 | 0.083 | 0.107 | 0.7 % | 0 |
| *Japan Trembles* | 1,516 | 0.002 | 0.156 | 2.4 % | 0.4 % |
| *War Effort* | 6,084 | 0.100 | 0.200 | 4.3 % | 0.8 % |
| *Greenland Growing* | 5,471 | 0.100 | 0.200 | 7.5 % | 1.0 % |
| **ours**, *Britain*, a scripted play | 4,476 | 0.215 | 0.384 | 28.0 % | 10.8 % |
| **ours**, *Italy*, a scripted play | 3,161 | 0.236 | 0.414 | 33.2 % | 13.8 % |

**That is what people drew, not what the original allows.** Read again the same evening (`0x0049d380` to `0x0049eac0`):

- A piece turns by what a circle needs that leaves the end in its direction and meets the target: twice the angle `a` between them, spread over the arc. **0.1 rad is the least, and there is no such most.** For a target `d` cells off that is about 0.724 · sin a / d a piece: at 40°, 0.47 for one cell, 0.23 for two, 0.16 for three.
- A piece whose direction is more than **0.6 rad** off the one it is held against ends the track (`0x0049eab2`).
- From an end that has a neighbour, a target nearer than **2.715 cells** and more than **45°** and less than **135°** off its direction lays nothing (`0x0049d587` to `0x0049d6ee`).

Of our joints about one in a thousand is over 0.6. *Corrected 2026-12-28:* this said that a sharp bend can be laid by short drags. In the running game short drags lay nothing.

**The shortest drag that lays anything, and why, is not known** (Track E, vanilla 1.05, *Britain*, 2026-12-28, a fresh load for each drag). From the middle of the end piece:

| Where | Turn | Nothing at, in cells | Laid at |
|---|---:|---|---|
| Flat open land, end (226.91, 132.56) | 0 | 0.70 | 0.80 to 1.30, two pieces at least |
| | 0.35 rad | | 0.90, 1.00, 1.10 |
| End (208.38, 51.87), no building within 1.5 cells | 0 | 0.93 to 1.20 | 1.30 to 1.60, three pieces at least |
| | −0.3 rad | 0.93 to 1.31 | 1.40 to 1.60 |

So the limit goes by the place. No drag laid a single piece. Where nothing was laid the end piece stayed the same to the byte.

**Seen from far above, longer drags lay nothing either.** Before it lays, the program looks for a piece of track near the target, and returns if that is the end the drag starts from (`0x0049d720`, `0x00494cb0`). How near goes by the distance from the point of view to the target (`0x004918e0`). Tried from the second end of the table, straight ahead:

| Point of view above the target, in units | Nothing at, in cells | Laid at |
|---|---|---|
| 150 | 1.20 | 1.30, 1.60, 2.10 |
| 3,000 | 1.20 | 1.30, 1.60 |
| 9,000 | 1.20, 1.30, 1.60, 2.00, 2.60 | |

At 9,000 units that is more than the reading gives, which has the limit at 1.6 to 2.0 cells there.

**Read of the laying itself, without finding the reason** (2026-12-28, `0x0049e4d0` to `0x0049f880`):

- The first piece is always tried, and another as long as the target is more than one piece (0.362 cells) from the last one's middle. By this alone a drag of 0.70 cells would lay one piece, one of 0.80 two, one of 1.20 three.
- After each piece it is asked whether it may stay (`0x004a3810`: its height over the ground, a bridge, a tunnel), whether it is too steep, and whether its edges are on a building's ground. One that may not is taken away and the drag ends.
- So nothing is left where the first piece may not stay, or where a lone piece is taken back later. On the flat land the second would fit the limit between 0.70 and 0.80. It does not fit the other end, where 1.20 lays nothing though three pieces have room.
- **Open:** what refuses it at that end, and why Dorchester's no. 22 bent its end piece and gave up. To see which way out the program takes, it would have to be watched as it runs.

*Withdrawn the same day:* that this is why the short drags above laid nothing. They were all made from 150 units, where the reading gives 0.23 cells, and laid again with the camera near and far they came out the same, piece for piece. That it parted the first 36 drags was chance.

**Buildings stop track, and here most do not** (read 2026-12-27, `0x0049ed16` to `0x0049ee22`). Before a piece is laid the original looks up both ends of its far edge, and in places the middles of its sides, in the map's table of ground that buildings' bodies take (`0x00448af0`, a quarter of a cell a mark). Where one is taken the track ends. A drag first tries to bend round such ground (`0x0049cc40`).

In this engine only the buildings that the map file holds are in the way. The houses, works and churches that a new game draws were left out, which was declared ([town-change-v1.md](town-change-v1.md)); what that is worth was not known. In *Britain* the track knows of 104 buildings of 942. Counted in three plays of the scripted player, lines of more than four cells with a building's middle within 0.3 cells of the rails:

| | Lines | Through a building | Buildings |
|---|---:|---:|---:|
| *Britain* 1 | 35 | 19 | 29 |
| *Third Republic* 7 | 32 | 17 | 26 |
| *Italy* 7 | 18 | 11 | 23 |

**Both drags that the original did not lay fit this** ([what came of it](locomotives-on-sale-v1.md#against-lines-laid-in-the-running-original)): looked up by Track E in its save of January 1840, which is another start than ours (its seed 1 is not our seed 1). Near Ayr a house stands 1.0 cell straight before the end where even a drag straight ahead laid nothing. Near Portsmouth one stands 0.3 cells beside the recorded way, just where every drag laid nothing. *Not tried:* the same drags with the houses taken away.
**In the engine since `obstacles` 1** (2026-12-28), a boot field that new games but *Go West!* have:

- The ground of each building a game drew is kept in quarters of a cell, from the body of its `.bty` grid. Track is asked at the far edge of each piece and halfway along it, at both sides, 16.7 units off its middle; not in a tunnel. A line that meets one is refused as a whole, `CrossesFootprint`, where the original stops before it. Stations, towers and works are refused on such ground too.
- The search for a way leads round. Where it finds none in whole cells it looks again in half ones, in games with this rule alone; an older game refuses what it refused (`crates/engine/tests/route_between_houses.rs`).
- A building that nobody owns can be taken down ([taking-down-v1.md](taking-down-v1.md)).
- **Held against the original's files first.** Of the 6,269 pieces of track on *War Effort* one has a corner on a building's body; 122 would if the same track lay 1.25 cells off, and 15 if the buildings were turned the other way.
- **How a building stands.** Each of the opening has the type and the turn that the original's own drawing gives it, which this engine reproduces ([new-game-openings-v1.md](new-game-openings-v1.md)): a quarter from none to three, one more for each try, any angle from the 26th try on. Its ground is counted by the same sum as when it was placed (`0x004197e0`). Of one that a town adds later only the place, the kind and the size are known. *Declared:* its type is one of those that the town's style has and its turn a quarter from none to three, both by its number; no draw of chance is taken for them. The window shows both as they stand. The buildings of the map itself are in the way with the whole rectangle of their body, as before.
- **A game taken over from an original save** has it since `save_state` 7: the save's own buildings by their bodies, turned as they stand there, and those that come later as in a new game. Of the track in five saves, 14,077 looks at pieces that the original laid itself, 1 lies on a building, on *War Effort*; 254 would if it lay 1.25 cells aside. (3 and 251 before the ground was counted by the original's own sum.)

**It answers why rivals built too much.** Rivals ask the same world. The original's one game against means of this engine, nothing fitted:

| | The original | Without the rule | With it |
|---|---:|---:|---:|
| *Southern Pacific*, 4 years, 8 games: stations | 22 | 23.9 | 21.1 |
| miles | 1,230 | 1,423 | 1,201 |
| *Germantown* from the same start, 5 years, 30 games: stations | 8 | 8.7 | 8.5 |
| miles | 315 | 376 | 358 |
| *Germantown*, 10 years, 8 games: stations | 9 | 9.5 | 8.9 |
| miles | 386 | 464 | 399 |

Played on 2026-12-28 with the buildings as they were drawn, both columns by the same `main` otherwise. While every building still lay unturned, *Germantown* came out nearer: 342 miles after 5 years and 384 after 10. So the rule explains most of the surplus on *Southern Pacific* and after ten years at *Germantown*, and after five years there less than a third of it. What makes the rest is not known.

**What it does to the scripted player that did not know of it** (ten plays, before and after): *Britain* bronze three times as before; *Third Republic* gold twice, three years later; *Italy* gold, and silver for gold; *Eastern Canada* silver for gold, and lost for gold; *Mexico* lost for gold.

**Seen in the running original** (1.05, *Spanish Mainline*, January 1876, clock stopped, a lone house on open ground at Badajoz; expected so beforehand). A drag whose straight line leads through the house: the track bends round it and goes on to the end. One about a cell beside it: straight. One that ends at the house: the track ends before it. None went through.

**Two lines of ours laid in the original: the prediction failed** (2026-12-28, Track E, vanilla 1.05, its own game of *Britain* in January 1840). Our search found both ways among that save's own houses. Said beforehand: both are laid to their end, and each costs within 8 % of ours, for the same corners and without stations. Laid twice, the same both times:

| Line | Said | Paid | Off by | Drags that laid nothing |
|---|---:|---:|---:|---|
| Ayr to Glasgow | $168,680 | $222,156 | +31.7 % | 2 of 9 |
| Dorchester to Portsmouth | $267,814 | $280,077 | +4.6 % | 3 of 27, and one more that was needless by then |

- **Both failed**, and the second line's price is no success, for the course is not ours either. After each drag that laid nothing the next began in another direction and swung wide.
- **Four of the five were short**, 0.56 to 0.99 cells, and left the end piece the same to the byte. No house was in their way. Why nothing is laid is not known, see above.
- **The fifth is open** (Dorchester's no. 22, 3.57 cells, 0.78 rad): the end was bent and then given up, with two houses near.
- **The price is not the difference:** our rule over the 74 pieces that were laid from Ayr gives $213,601 for the $222,156 paid, 4 % less.
- **Not shown by this:** that a line of ours can be laid with longer drags.

**A drag in our window does the first two alike** (2026-12-28, `TrackTool::led`): where its line runs into a building it is led past it by one point beside the building, on the side where it stays shorter and as near as it may, up to 12 steps of a quarter of a cell. Declared, not the original's search at `0x0049cc40`, which was not read through: only that it bends, and to which end, was seen. **It differs in the third:** a drag that ends at a house lays nothing here and says what is in the way, where the original lays the track up to it. A drag that would have to pass several houses on different sides lays nothing either. Points laid by single clicks are kept as they are set. Test: `a_drag_bends_round_a_house` in `crates/rt3play/tests/window_drag.rs`.

## Bridges

**Played 2026-12-26** over a river and two lakes, in 1850 and 1896:
[water-track-played-v1.md](water-track-played-v1.md). What is said here holds, but that wood
is the default: in 1896 the pane first opened with steel.

A bridge starts at the end piece (`0x004a3810`) when

- the piece has reached a **water** cell, whatever the *Bridges* setting; or
- the ground falls ahead more steeply than the setting allows.

| Setting | Bridge when the fall exceeds | Tunnel when the climb exceeds |
|---|---|---|
| 0 Never | never | never |
| 1 Rare | 1.0 rad (156 %) | 0.7 rad (84 %) |
| 2 Average | 0.7 rad (84 %) | 0.35 rad (36 %) |
| 3 Common | 0.4 rad (42 %) | 0.2 rad (20 %) |

(`0x005f33f4`, `0x005f3404`; true angles, not displayed grades.) The manual
states the same: bridges are always used over water when legal, and *Average*
bridges a gorge only in severe cases.

**The far bank** (`0x004a2640`). The layer looks ahead piece by piece up to the
cursor for the first dry point at least as high as the start. If none
comes, the first dry point past the water lower than 40 (60 in one case) serves.
The bridge is refused when

- there is no such point: the mouse was released too early;
- it is less than 1.448 cells (4 pieces) away;
- **open water** (shore classes 1, 3, 4, 5) lies between and the year is
  before **1895**; rivers carry only the other water flags;
- the two banks are in different territories and the company lacks the
  rights in one.

Over water a refusal ends the track there.

**The kind** (`0x004a1bd0`). Not chosen by height or by cost: it is the one
picked in the track pane, except that a bridge over open water of more than
**7.24 cells (20 pieces, 666 units)** is a suspension bridge. The pane offers
wood and stone always, steel from **1865**, and never suspension
(`0x0050d2d0`); wood is the default. Double track over wood becomes single.
Measured: every suspension run is longer than 20 pieces and every other run
over open water shorter.

**The deck** is level. Its height is the highest ground on the way + 10, and over
water at least the ground at the start + **40 for steel and wood, 50 for stone,
120 for suspension** (`0x005f3414`). It ends at the first place that is dry here
and ahead and where the ground is within 10 of the deck, on an odd piece.

**Speed** on a bridge: steel 0.75, stone 1.0, suspension 0.9, wood 0.5
(`0x005f3a50`, `0x004b0310`), averaged over the train's cars.

## Ramps

From a bridge or an overpass the rail falls by **5 a piece** (displayed 2.5 %)
until it meets the ground. If that takes 20 pieces or more, 6.25, 7.5 and 8.75
are tried (`0x00492610`). So a deck 40 up on level ground needs about 8
pieces, 270 units, on either side: the long drag the manual asks for.

## Tunnels

`0x004a0d20`, `0x004a1550`, `0x004a1820`. When the climb ahead exceeds the setting's angle:

- the hill must rise at least **175** over the entrance;
- the exit is the first point beyond that is no higher than the entrance and
  nearly level (0.1 rad), or else the end of the drag, moved until the slope
  is below the setting's angle;
- it may not pass under a cell with the river flag;
- it is at least 1.81 cells (5 pieces) long, straight, and of one slope, which must be
  below 0.5 rad (55 %).

Otherwise the track climbs. The lining is brick before **1920** and concrete
from then on, at the same price.

A bridge or a tunnel also needs three plain pieces before it, without a junction,
a structure or an overpass (`0x004a1440`).

## Overpasses

Where new track crosses old (`0x00495720`, `0x00495b80`):

- with *Overpasses* off, no overpass: a level crossing (inferred, here and
  below, from the one call all these cases share, `0x0048e820`);
- when the two run within **0.6 rad (34°)** of each other, a level crossing, with
  message 747;
- else an overpass: its rail is **31 over the mean rail height of the track
  below**, and both ramps must reach the ground within the ramp rule, before a
  junction or the end of the track. If one does not, it becomes a level
  crossing, with message 748.

The old track is not changed.

## Consequences for a build tool

- The engine's rule that a path avoids water and the original's agree on
  the ends only: inside a drag the original bridges.
- The engine's grades are true slopes, so its bands of 2 % and 5 % are far
  stricter than the original's colours. Shown as the original shows them,
  yellow is a true 18 % and red a true 31 % and up.
- A price per unit cannot reproduce the original's; the formula needs only
  what the engine already has, trees excepted.

Whether to adopt any of this is the owner's decision. **Decided 2026-12-23, "Use original
numbers":** the price is adopted in new games beside *Go West!* (#394). Double track, the kinds of bridge, tunnels and overpasses follow
since #427 ([building-structures-v1.md](building-structures-v1.md)).

## Open

- The names of the difficulty levels 0 to 3 and economy states 0 to 4; the
  values are read, the order is inferred.
- What the building grid at `0x0062b300` marks. No recorded piece shows the
  $2,000.
- The case in which the low far bank may be 60 high instead of 40.
- How the peak and bend passes of the grading order their terms; the
  smoothing is described, not reproduced number for number.
- ~~The refund for bulldozed track.~~ There is none ([taking-down-v1.md](taking-down-v1.md), #425). The tutorial states that *Undo* returns the money.
- ~~Doubling a stone or steel bridge.~~ It gets its second track as a whole ([building-structures-v1.md](building-structures-v1.md), #427). Lengthening one was not traced.
- A check in the original of the thresholds, the 0.8 rad stop first.

## Reproduce

The addresses above, with the Ghidra runner of
[environment.md](../environment.md):

```sh
sh tools/ghidra/headless.sh Decomp.java 0x0048abf0 0x00424140 0x00436590 0x0048a790 0x0051dfc0
sh tools/ghidra/headless.sh Decomp.java 0x0049d380 0x0049cc40 0x00498320 0x004951f0 0x00496070
sh tools/ghidra/headless.sh Decomp.java 0x004a3810 0x004a2640 0x004a1bd0 0x004a1df0 0x004a0d20 0x00492610 0x00495720
sh tools/ghidra/headless.sh ReadConst.java 0x00621a34 0x005f3390 0x005f3cf8 0x005f33f4 0x005f3404 0x005f3414 0x005f3a50
```

The decompiler drops the floating-point arguments of several of these; the
formula was taken from the instructions at `0x0048abf0` to `0x0048b0d3`. For the
comparison with the recorded prices:

```sh
cargo run --release -p rt3-kit --example track_structures -- "$RT3_HOME"/maps/*.gmp "$RT3_TRACK_SAVE"
```
