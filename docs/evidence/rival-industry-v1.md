# How a rival buys industry in 1.05 (v1)

For rule **E** of [rules-106-v1.md](rules-106-v1.md)
([#455](https://github.com/diegoami/rt3engine/issues/455)): 1.06 changes only *when* a rival
looks for an industry, so 1.05's whole rule has to be here first. **Nothing of it is built.**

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

## Design: rivals that buy industry

A proposal, 2026-12-25. **Nothing is built, and no code changes with this page.**

### What is there already

- Each company has a seat with all that the player's has, and it is swapped in while that company is worked on
  (`change_seats`). **Industry is one of those things**, but a rival's is always `None`.
- With a seat of its own, these work without a change: the value among the assets, the year's end, lines 3 and 17
  of the books, the price and its events.
- The freight knows only *owned or not* (`Works::owned`) and has **one** sum of profits (`Freight::profits`).
- No shipped map gives a rival an industry; the only owned one is the player's own, in *Tutorial 2*. A
  map that did would have it dropped, and counted under `unknown-industry`.

### State

| What | Where | Written as |
| --- | --- | --- |
| **Whose a building is** instead of whether: nobody, the player's company, a rival by its number | `freight::Works` | 0 and 1 as today, 2 and more for a rival: no digest of a game without the rule moves |
| **What it earned, by owner** | `Freight::profits` | the player's sum as today, the others' only where there are any |
| A rival's industry: what it owns and paid, its profits of the year and before | `Seat::industry`, the type that is there | the line that is there, for each company that has one |
| **The last look** of a company, as a day of the game; none before the first | `Guest` | only where there was one |

Nothing is drawn by chance, so no stream of numbers is added.

### Places in the code

| Place | Change |
| --- | --- |
| `freight/books.rs`, `works.rs`, `state.rs`, `change.rs`, `outside.rs` | the owner; profits by owner; a town does not take down what anybody owns. What events do to the output of *the company's* industry follows its owner |
| `rivals.rs` (the rule) | `least_yield(character, dearest bond)` and `best_industry(candidates, cash, least)`, both without a session, so that every boundary of the table above is a short test |
| `session/rivals.rs` | in `guests_turn`, after the trains and before the money: may it look, does it look, what does it buy. Profits each week, as the player's are |
| `session/industry.rs` | the player cannot buy what a rival has: `OwnedByAnother` with its name. `IndustryView` tells the owner |
| `session/rivals/mergers.rs` | **bought:** its industry goes to the player's company, at what it stood at. **Wound up**, by creditors or an event: nobody has it, and it can be bought |
| `session/rivals.rs`, rules | `CompanyIndustryProfit` of a rival is no longer 0. A medal or a news event that compares companies by it can come out otherwise |
| `rt3ctl` | the report counts each company's industry |

### The version

**`rivals: 4`** in `boot`, the member that has the rivals' rules by number, not a new one: 1 no lines, 2 founding,
3 shares, 4 industry. A kept game keeps its number. **E is then `community: 5`**: the month and the wait, nothing more.

**New games of vanilla change with it**, wherever a company may do business. So the frozen 1.05 baseline moves in *British
Isles* (`games[1]`), as it did with `towns`. That is a decision of the orchestrator's, with `--begun-by` as the proof for kept
games. How fast it moves: the first purchase can come in the first November.

### What a player sees

1. **The sheet of an industry** says whose it is, *Owned by the Cardiff & Newton Railway*, in place of the Buy
   button.
2. **The news** tells a purchase: who, what, where and for how much. The original tells it too (message 17, `0x004554e0`).
3. **The list of companies** shows how many industries each has, if there is room.
4. After a merger they are in the player's list; after a company's end they can be bought again.

### Steps, each a pull request

1. **The owner.** Freight, books and view know whose a building is. No game plays otherwise: the baseline and every
   kept game must be equal, to the byte.
2. **The rule, whole**, as `rivals: 4`: the look, the choice, the profits, mergers, the end of a company and the refusal to
   the player. In one piece, since a released number must not change its meaning. With the frozen baseline.
3. **What the player sees.**
4. **E**, as `community: 5`, with its own fixture.
5. **What it does to the medals:** the test player on every scenario again, before and after step 2, as `scenario-plays-*` do.

Step 1 can go in at any time. Step 2 needs the place for a rule change, and should not wait for step 5 to be written but be
judged by it before a release.

### Open, for a decision or a run

- **May step 2 go in before Track C has seen a purchase?** The rule is static. I would build it and hold it until *East
  Coast, USA* has shown `+0xd29` and one purchase: a wrong choice would be in a released number.
- **What happens to an owned industry in a town that shrinks** and **whether a rival ever upgrades or sells one** was not
  read. The functions read here do neither. Proposed: neither, declared, until it is read.
- **An event that destroys or takes a company's buildings** (`Belongings::Buildings`) reaches stations and services today. Whether the
  original counts industry among them is not read. Proposed: no, declared.
- **The mean of the earnings** takes this year as it stands. In November that is most of a year, so the slip hardly shows in
  1.05; in 1.06, with a look in every month, it does: in January it weighs a year of nothing five times. It is the original's,
  and is to be kept.

## Corrections to what was written

- [rivals-building-v1.md](rivals-building-v1.md) had 6 to 9 % for a chairman's least gain: it is **6 to 11.4 %**. It had
  the 1.1 for a building "by its own track": it is for one **with a station of the company in its cell**.
- There and in [rules-106-v1.md](rules-106-v1.md) the 168 days ran from the last *purchase*: they run
  from the last **look**.
