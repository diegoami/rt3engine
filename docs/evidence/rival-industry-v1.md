# How a rival buys industry in 1.05 (v1)

For rule **E** of [rules-106-v1.md](rules-106-v1.md)
([#455](https://github.com/diegoami/rt3engine/issues/455)): 1.06 changes only *when* a rival
looks for an industry, so 1.05's whole rule has to be here first. The engine uses the vanilla rule in new games with `rivals` 6.

**Claim level: static.** Read from 1.05 (`accb099b…`), base `0x00400000`. No original was run
for it. `0x004014b0`, which chooses and buys, is the same in 1.06.

## When it looks (`0x004019e0`)

In its turn of a month, after its line and its trains, a company that no person runs looks if
all of these hold:

1. it has a station that is joined to its railway; one that has none ends its turn before;
2. the game's own switch (`+0x2a7`) and the map's word `+0x4ac3`, which forbids buying industry, are 0;
3. **1.05:** the month is November or December. 1.06: any;
4. **1.05:** it never looked (`+0xd29` is 0), or more than 168 days (`0x3b100` minutes) ago. 1.06:
   the last look is over.

**Then `+0xd29` becomes the present clock, whether it bought anything or not.** So in 1.05 a
company looks once a year: in November, and in December only if it was founded since, or
could not look in November. A company that is $1 short in November waits for a year. A new one
takes its first turn as it is founded (`0x004076fe`).

## What it buys (`0x004014b0`)

Nothing, unless it has **two joined stations** (or more), the map does not forbid **building** industry
(`+0x4abf`), and its cash is **$300,000** or more.

**What it must bring**, a part of the price in a year:

```text
least = 9 %                                                 of a company without a chairman
      = 9 % × ((200 − readiness) / 100 + 2) / 3            by its chairman, readiness in percent
least = the larger of that and (its dearest bond's rate + 1 %)
```

Readiness is the seventh number of the character (`0x005f2d43`, 39 bytes apart), 20 to 200:
6 % for the readiest, 9 % at 100, and **11.4 %** for the least ready.

**Each building of the map** is looked at that

- nobody owns (`+0x276`), of a type that can be bought (`+0x3f` of the type), not of class 4,
  station support (`0x0040d360`);
- costs no more than the company's cash. The price is what the player would pay
  (`0x0040d540`, [industry-ownership-v1.md](industry-ownership-v1.md));
- was put up three calendar years ago or more;
- earned $5,000 a year or more: the mean of this year and those before, five at most and no more than its
  age in years, weighing 5, 4, 3, 2, 1. **This year counts as it stands**, not made up to a full one
  as in the price.

```text
score = earned / price × 1.1    where the company has a station in the building's cell of 4 × 4
                       × 0.85   anywhere else on the map
```

**It buys the one with the highest score, if that is over `least`**; of equals the first in the
map's list. One in a look. Nothing is drawn by chance, and no right to the
territory is asked for. The price goes from cash to industry in the books (lines 13 and 17), and the
building keeps it (`+0x27a`).

## The tests for it, at the boundaries

A company with two joined stations and one industry in reach, unless it says otherwise.

| Case | Buys |
| --- | --- |
| Cash $299,999; $300,000 | no; yes |
| Cash a dollar under the price; the price itself | no; yes |
| One joined station; two | no; yes |
| Turn of October; November; December after a look in November that bought nothing; November a year on | no; yes; no; yes |
| Built 2 calendar years ago; 3 | no; yes |
| Earned $4,999; $5,000, at a price that is low enough | no; yes |
| Score 0.0900 without a chairman or bond; just above it | no; yes |
| The same with a bond at 9 % (`least` 10 %), score 0.095 | no |
| Two that earn alike for the price, one with a station of the company in its cell | that one |
| Two of equal score | the first in the list |
| Two worth buying and money for both | the better one only |
| The map forbids buying; or only building | no; no, though it has then looked |

### Engine acceptance for rivals 6

Start *East Coast, USA* with the vanilla 1.05 installation, seed 7 and default seats. Set only the two existing
companies' opening cash to $3,000,000 each, as in the paired original runs. Record the last-look mark at each turn
of the first year. A mark outside November, a missing November mark for either company with joined stations, or
a second mark in December refutes the implementation. A purchase must debit cash and put the same amount into
the acquiring company's industry assets. A plant the rival owns must accrue to its accounts and pass to a buyer
in a merger, or become available again when its owner winds up. Check those transitions independently of which
plants the seeded engine opening makes worthwhile. An old `rivals` 5 start must keep its replay baseline.

The engine uses the presence of the scenario's industry rules for its industry switch. The game-wide original
switch has no independent engine setting. The existing price calculation supplies the quote and event effects.

Both funded engine companies kept an empty mark through October, first looked in November, and kept that
November mark in December. Each bought one industry. Atlantic & Southern carried $277,500 in industry
assets and booked $4,719 of industry profit by December. Roanoke Railroad carried $210,000 and booked $3,669.
The funded run also checks that neither plant is available to the player and that replay reaches the same digest.
A third company founded during the year. The timing check follows the two funded companies from the opening.
In a separate run with a funded player, a successful merger transferred the rival's plant and its carrying value
to the player.

## The run that could refute it

**East Coast, USA**, which Track C plays for E. For each company that no person runs, by month:

| Word | 1.05 | 1.06 |
| --- | --- | --- |
| `+0xd29`, the last look | 0 until its first November or December, then that turn's clock; the same through December and until the next November | the clock of each month's turn, from the first on |
| Industry it owns (`+0x276` of a building) | none new from January to October | any month |

- **Any other month in `+0xd29` in 1.05 refutes the rule of the month**; a second mark in December after
  one in November refutes the 168 days. It takes no purchase to see either.
- **The choice** can be foretold from the save before the turn: each building has its owner, year
  (`+0x3d5`) and ten years of books (`+0x310`, `+0x338`, `+0x360`). If another than the
  highest score is bought, or one is bought below `least`, the choice is read wrongly. Trains and track bought in the
  same turn come first and lower the cash.
- A company with $300,000 and two stations whose `+0xd29` is set and that bought nothing shows
  nothing by itself: there may have been nothing worth it.

## What building it needs here

- **An owner for an industry that is not the player's.** The books of one, its profit to the company
  each month, and its worth among the company's assets are there for the player alone.
- **When a company ends** its industry has no owner any more; when it is bought it goes to the buyer
  ([rivals-v1.md](rivals-v1.md), [mergers-v1.md](mergers-v1.md)).
- The player may no longer buy one that a rival has.
- New games only, for both versions: a number of its own in `boot` for 1.05's rule, and E as the
  next `community`.

## Corrections to what was written

- [rivals-building-v1.md](rivals-building-v1.md) had 6 to 9 % for a chairman's least gain: it is **6 to 11.4 %**. It had
  the 1.1 for a building "by its own track": it is for one **with a station of the company in its cell**.
- There and in [rules-106-v1.md](rules-106-v1.md) the 168 days ran from the last *purchase*: they run
  from the last **look**.
