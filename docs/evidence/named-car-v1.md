# A car for one cargo by name, sent where it is worth less, in both programs (v1)

For [#455](https://github.com/diegoami/rt3engine/issues/455): the third of the runs that [rules-106-v1.md](rules-106-v1.md) asks for, on its rules
**F** (a car that names a cargo takes it at any price in 1.06) and **B** (1.06 books a loss as it is).

## Declared before the runs

**The save.** Run `a` of [cargo-trip-v1.md](cargo-trip-v1.md) at its save `bought`: 1.05, version 9701, *British Isles*, 1 January 1829, one train at Bath with a load of clothing for Gloucester. `tools/named-car.py author`
changes four bytes of its orders: at both stops the cars are chosen one by one, and the first is for clothing by name. The load aboard and all else is as it was. The bytes are private.

**The runs.** `105-1`, `105-2` in the original 1.05, `106-1`, `106-2` in the full 1.06, by `tools/oracle/play_stage.py`, no order given. Saves each quarter of a day from 6 to 27 February and each day from 13 March to 11 April.

**Known before.** In that trip the train came to Gloucester on 6 February and was paid $12,211.14. Gloucester then had 1.14 loads of clothing in the station's cells, and Bath paid some $4,160 a load less. In 1.05, choosing for itself, the train went back empty.

| Rule | 1.05 | 1.06 | Refuted if |
|---|---|---|---|
| `choice` (F) | the train leaves Gloucester without a car | it takes a car of clothing there | the other happens |
| `loss` (B) | no car, nothing to see | the car's value is below 0 | the value is 0 or more, or the cargo another |
| `price` | | the value is (price at Bath × loads − cost) × 1.13 × 1.15 × 1.15: the price that follows from it is a multiple of $16, to $1 | it is not. The prices are stored in steps of $16 |
| `paid` (B) | | at Bath the freight revenue falls by value × part kept | more than $0.02 off for every number of midnights between the two saves |

- What the saves do not show is `not-seen` and no pass. A car first seen after 27 February was loaded at Bath and is not counted.
- `price` is a weak test: one number in eight lies within $1 of a step by chance.
- If fewer than half a load of clothing is at Gloucester when the train loads, 1.06 may take none, and `choice` would be refuted for want of goods. The saves cannot tell that apart: a version-9901 save with a railway has no reader for its cells here.
- The case cannot tell F from a 1.06 that takes any car at a loss: the page's reading is that a car for *any* cargo does not. In 1.05 the same orders are given, so what differs is the program.
