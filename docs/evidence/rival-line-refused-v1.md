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

## The first line on *British Isles*: declared, to be watched

2026-12-26. On this map no chairman lays a first line in twelve games of twelve, each set back five years at the first turn past his wait ([rivals-observed-v1.md](rivals-observed-v1.md)). Track A ruled out towns without worth and places without room. Read since, in `0x00404ce0` and `0x00402cb0`:

- **The type of the station is not it.** It is looked up by name, a style of six and a size of three; a name that is not there gives the pair up (`0x00403c43`). All 18 are in the installation.
- **Rights are asked twice** for a founder: of the town (`0x00404f8d`) and of the place of the station (`0x00403da2`), by the same mark of the territory. Along the track they are not asked (`0x0049ef08`).
- A try can fail at either stub, on either half of the way, or at either station. Which it is cannot be read off a save: nothing is left behind.

So the original is watched as it searches, by a debugger that stops at those places and writes what it finds (`tools/oracle/first-line-trace.gdb`), and changes nothing else.

- **`w1`:** *British Isles* from `n4`'s save of month 2; his wait of 77 days ends before the third turn, at which he was set back. **`w2`,** the control: *Germantown* from `g2`'s save of month 5, where a company was founded by month 6. One month each.
- **The watch is good** if `w2` founds a company and its last lines say so, with a try that has all parts. If it does not found, nothing is concluded from `w1`.
- **`w1` names the reason:** no town with worth; no pair at a right distance; or tries, and for each the part that failed. If all tries fail at one part, that part is the reason. If he founds a company, that is the first of thirteen, and is said.
- Not looked at: any run of either program under a debugger.

### What was seen

The same day, in vanilla 1.05. **The watch is good:** in `w2` the search says yes, and the save of the next month has *Saginaw Western* with $347,858 and 120 pieces of track. It is run twice, once to ask whether there is a line and once by the new company to lay it; of five pairs three can be laid the first time, and three the second.

**`w1`: seven pairs tried, none laid,** and the chairman is set back five years. Eight towns have worth, all in Wales and Ireland, as Track A had it.

| Pair, in the order tried | Fails at |
|---|---|
| *Dublin* to *Belfast* | the way from the first stub to the bend |
| *Dublin* to *Wexford* | the way from the first stub to the bend |
| *Dublin* to *Dundalk* | the station at *Dublin*, after all the track was laid |
| *Cardiff* to *Newton* | the station at *Cardiff*, after all the track was laid |
| *Holyhead* to *Newton* | a stub |
| *Holyhead* to *Pembroke* | a stub |
| *Holyhead* to *Dundalk* | a stub |

- **No single part is the reason**, so by the declaration none is named. Not rights at the station's place: the test before it (`0x00403dbf`) let both stations through. Not a want of pairs.
- **What refuses within the part is not known:** a stub and a way are laid by `0x004a01a0`, a station's place is judged by `0x004197e0`. Track A's page finds dry land and free places for *Dublin* to *Dundalk* and to *Wexford*, so those two are the ones to go into.
- **On *Germantown* pairs fail too**, all at a stub: *Rochester* to *Minneapolis* and *Detroit* to *Toledo*, both times. There enough others are left.
- **How it was run.** `w1` was run three times. The first watch broke off at the first pair's price by a fault in the script; until then it had tried *Dublin* to *Wexford* alone, which failed at the same part. The second had no watch attached. The third is the table. Each loads the save again and draws anew. The watch gives a price for
  each try that is not to be used: its place on the stack was wrong when `w2` ran.

### Declared: a closer watch, `w3`

2026-12-26, before it was run. The same save and turn as `w1`. Each refusal of a station's place has a message of its own in the program, so the watch names the test: something in the way (190), the ground cannot be made flat (191), no way to join the track (2905), its track in the way (190 again), too steep (2906). For the track it writes every piece as it is laid and where the last one lay.

- For a station that is refused after all track was laid, **the test named last before "station stands: 0" is the reason.** If none is named, one was missed, and that is said.
- For a way that fails, the page gives where it began, where it was to end, and where it stopped. **At water, or off the map: the ground is the reason.** On dry land with room: something else, to be read next.

### What the closer watch showed: a line that could be laid, thrown away

The same day, `w3`, another draw of the same turn. *Dublin* to *Wexford* stops on the way after 48 pieces, 17 cells short of the bend. *Dublin* to *Dundalk* fails at *Dublin*: **the ground cannot be made flat** (191). *Cardiff* to *Newton* fails at *Cardiff*: **something in the way** (190). *Cardiff* to *Pembroke* would end in water or on something (`0x00449980`). **And *Belfast* to *Dundalk* can be laid, both stations with it, for $588,542.** Yet the search says no.

**Read after that,** in `0x00404ce0`: pairs are tried until three can be laid, or 20 have been tried. After each try one of its two towns is struck out. Then the best of those that can be laid is taken (`0x0040528b`). **But if no pair is left before that, it goes to the end at once and says none (`0x00405208` to `0x004058f4`), whatever it had found.**
So a founder needs **three pairs that can be laid** where the pairs run out before 20 tries. Eight open towns give seven tries at the most. *Germantown* has 93 towns, and got its three in five tries.

**Declared to test it, before it was run:** `w4` and `w5`, *British Isles* from `n1`'s save of month 6 and `n5`'s of month 5, each at the turn at which its chairman was set back.

- In each, the search that says no has fewer than three tries that say 1, and its last line before the answer is `pair worth 0`. **A no with three, or with a pair left and under 20 tries, refutes the reading.**
- A search that says yes has three, or 20 tries. **One with fewer refutes it.** A chairman who founds a company here is no refutation if he has three.

**It holds in both.** `w4`: six tries, one can be laid (*Wexford* to *Dundalk*, $2.85 million), then no pair is left: none. `w5`: five tries, the same one can be laid, then no pair is left: none. The controls fit: `w2`'s two searches on *Germantown* stop at the third that can be laid, after five tries each.

**So *British Isles* founds nobody for two reasons together:** its eight open towns give five to seven tries, of which one or none could be laid in the four searches watched to their end; and the program wants three, and forgets the one it has. How often three of them could be laid was not counted; twelve games and these four searches have none.

| Station refused after all the track was laid | Test | Seen in |
|---|---|---|
| *Dublin*, for the line to *Dundalk* or *Wexford* | the ground cannot be made flat (191) | `w3`, `w4`, `w5` |
| *Cardiff*, for the line to *Newton* | something in the way (190): a building, water or another object | `w3`, `w4`, `w5` |

*Dublin* to *Belfast*, and at times to *Wexford*, fails on the way to the bend; why the pieces stop there was not read.
