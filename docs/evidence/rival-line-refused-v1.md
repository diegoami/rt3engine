# What refuses a line (v1)

For [#538](https://github.com/diegoami/rt3engine/issues/538): the original's rivals look for a second line and lay none ([rivals-observed-v1.md](rivals-observed-v1.md), twelve looks of twelve), and on *British Isles* nobody lays a first. Which test refuses? Addresses are of the 1.05 executable, base `0x00400000`; what is read from it alone is **inferred**.

## The next line: the tests in their order

`0x004019e0` calls `0x00406050` for a company with a station. It says 0 for *none*:

| | Test | Where | What it leaves in the company's record |
|---|---|---|---|
| 1 | **Money.** Cash × (200 + readiness to spend) / 300; with fewer than 4 stations, over $50,000 of that and a bank that lends (`0x00427590`), also $400,000, $800,000, $1,200,000, $1,600,000 or $2,000,000 for a rating of 5, 6, 7, 8 or 9 with $1,000,000 more owed, the rating one better with 2 stations or fewer. **Under $400,000: none** | `0x0040606d` to `0x004061c8` | nothing: back at once |
| 2 | **Size:** more stations than the map's step allows: none | `0x004061d4` | nothing |
| 3 | **A town worth it.** Each town that is not the company's gets a score. What its line may cost is the score × 17 × (money + $2,000,000) / $2,500,000 × 9 / (stations + 9) × (900 + readiness to extend) / 1,000, × 1.25 or 1.12 by the map's step, × 1.1 to 2.5 for money over $1,100,000, × 1.7 with 2 stations or 1.3 with 3. **$500,000 or less: not tried** | `0x004065a6` to `0x00406714` | |
| 4 | **A way to it** that can be built (`0x004046a0`), for no more than the money and the overdraft together, and no more than test 3 allows | `0x00406742` to `0x00406786` | the town's number in a list of ten |

After test 2 the search always ends in the record: `+0xd42`, ten numbers of 2 bytes, is cleared and gets **the towns that were tried and failed at test 4**, and if nothing was found the byte `+0xd18` becomes 1. That byte is cleared as each month's turn begins (`0x00401a00`); it also becomes 1 after a line that was laid with more than $1,000,000 to spend.

**So a save of the same month names the test:**

| `+0xd18` | `+0xd42` | Refused by |
|---|---|---|
| 0 | as it was | 1 or 2: money, or size (none here has more than 5 stations) |
| 1 | empty | 3: no town worth a line of $500,000 |
| 1 | towns | 4: these could not be reached, or cost too much. Others may have failed at 3 |

## Declared before either field was looked at in any save

2026-12-26. All saves are of the month of the look, after the turn.

- **The ten looks with under $400,000** (`g1` company 3 in January 1851; `k1`, nine): `+0xd18` is 0 if the bank adds nothing. A 1 means that the bank's part took the company over $400,000, and the look was refused by a town, not by money.
- **The two with more** (company 2, January 1851, `g1` with $484,492 and `g2` with $476,201 in the save before): no guess is made. The three results of the table are all possible.
- **Each company whose mark did not move** in a month has `+0xd18` 0. **A 1 there refutes the reading of the byte**, and with it all of the above.
- Read beside it for each look: the chairman's readiness to spend and to extend (the character's number at `+0x291` of the player's record, the table at `0x005f2d2b`), the cash, and the money of test 1 without the bank's part.

## What came of it

The same day, by `tools/line-refused.py` ([line-refused-105-v1.json](line-refused-105-v1.json)), from saves of `g1`, `g2` and `k1` that were there already.

**The byte is as it was read:** set in none of the 120 months of a company without a look. **All ten looks with under $400,000 were refused for money.** The two others passed the money test:

| Game | Company, turn | Money | The bank | Its line may cost | Tried in vain |
|---|---|---:|---|---:|---|
| `g1` | 2, January 1851 | $496,276 | would lend (4.95, rounded 5) | $646,276 | Detroit |
| `g2` | 2, January 1851 | $470,334 | would not (4.25) | $370,334 | Detroit, Lansing |

- **What a line may cost** is the money and $150,000 **only where the bank would lend**, by a rating of 5 or more with nothing further owed (`0x00427590`). Else it is the money **less $100,000** (`0x004064b2`).
- **The bank's part is nothing in all twelve.** With $1,000,000 more owed, companies of this size have a rating under 0.
- **Too dear, or no way?** The record has the same for both. In `g2` the price is nearly sure: the four first lines of `g1`, of 44 cells and more, are quoted at $407,000 to $659,000 for their track alone ([rivals-building-v1.md](rivals-building-v1.md)); Lansing lies 44 cells from Saginaw, Detroit 66. In `g1` a line to Detroit comes by the same prices to some $580,000 to
  $800,000 with its station, against $646,276: likely too dear, **not settled**.
- **Test 3, reckoned from the saves** before and after the turn, gives those towns and no other: Detroit in both games; Lansing in `g2`, and in `g1` by the sums of December but not by those of January. This was worked out with the lists in view.

**The rating is checked by the bonds.** An exchange repays the old bonds first (`0x00401f2c`) and then asks for each new one (`0x00401f4c`). So asked, the formula of `credit_rating` (`0x00425320`) gives the rate of **nine new bonds of nine**. My first try asked before the repayment and gave 2 of the 8 exchanges; the order was then read in the program.
