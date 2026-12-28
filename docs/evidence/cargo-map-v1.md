# The map of a cargo

For [#684](https://github.com/diegoami/rt3engine/issues/684). Vanilla 1.05: looked at in the running game on *Crossing the Alps* (January 1877), and read in the program and in its help texts (`RT3.lng` 3820 to 3832).

## In the original

*Overview mode*, the last of the nine buttons, lists the cargoes that this map has. With one chosen:

| What | How | Read at |
|---|---|---|
| **The ground's colour** | what a load is worth there: red least, yellow, green most | `0x00450160`, `0x0051dfc0` |
| **Black boxes** | loads that lie there, a whole box for a whole load | text 3825 |
| **A red triangle** | a building that makes the cargo | text 3826 |
| **A green triangle** | a building that wants it | text 3826 |
| **Under the pointer** | the price in the cell, and how much lies **in that cell** | `0x004def76` |
| Passengers, mail, troops | no price: "based on distance hauled and speed of hauling" | `0x004dee84` |

**The scale** runs from the lowest to the highest price over dry land, with two bounds:

- What is far cheaper than any place that makes the cargo is left off it. The low end lies then under the cheapest of those places by $15,000 to $40,000, more for a dear cargo.
- It is at least $125,000 wide, so that prices that lie close together are all of a middle colour.

**Checked against the picture:** from the original's own save of that month the engine gives Milan $277K for meat, 0.53 of the way up the scale, which is yellow. The original showed yellow and $276K beside the town.

*Corrected:* an earlier page here said that a mark stands where a load is dearest. It is the red triangle of the meat packing plant.

## In this window

The same button opens it, before anything is built, with the clock stopped, and while a game is watched.

- The list, the colours and their scale, the boxes and the triangles are as above, in the 3D and the 2D view. The painted ground and the trees make room for the colours, as there.
- **The pointer says more than the original's:** the price, what lies in the cell, and what a small station there would have. Off the map the same line names the town nearest to the dearest place.
- It is worked out as it opens and as a month begins; the numbers under the pointer are of the moment.
- Looking changes nothing in the session.
- *Declared:* a cell has six boxes at the most; the triangles do not flash; *Troops* is listed where the original did not list it; houses that use up a cargo have no triangle.
- The other overviews of that button have [a page of their own](overviews-v1.md).

**Time**, release build, *Crossing the Alps* at 1920 × 1080: 2 ms to work it out, 250 ms for the first picture, 43 ms for each after it.
