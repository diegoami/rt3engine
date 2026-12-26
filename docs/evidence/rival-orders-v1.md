# What a rival tells its trains, in both programs (v1)

For [#532](https://github.com/diegoami/rt3engine/issues/532), rule **D** of [rules-106-v1.md](rules-106-v1.md): 1.06 has a rival's train wait for one car at its first stop. With it, as far as the same saves show it, rule **A**:
1.06 holds no price down to where the cargo went.

## 1.05, in saves that were there

Read on 2026-12-25 from the first year of *Germantown* `g1` ([rivals-observed-v1.md](rivals-observed-v1.md)), and the start of *East Coast, USA*: the least number of cars, byte `+0x22` of an order, is **0 in every order of every rival's train**: 2 to 8 trains, months 4 to 12, and
the 4 trains that *East Coast* starts with. The page's reading holds.

## Rule A, tested by the station's own marks

2026-12-26, by `tools/price-hold.py`, as declared [at the end of this page](#declared-after-k1-was-read-by-rival-trainspy-before-the-fields-below-were-looked-at-in-any-save) before the marks were looked at ([price-hold-105-v1.json](price-hold-105-v1.json), [price-hold-106-v1.json](price-hold-106-v1.json)). **The rule holds in both programs.**

| Game | Station and cargo within the 24 months, over all saves | As high as there | Above | After the 24 months | Above |
|---|---:|---:|---:|---:|---:|
| 1.05, `g1`, first year | 111 | 9 | **0** | 0 | |
| 1.05, `g2` | 78 | 4 | **0** | 0 | |
| 1.05, `k1` | 715 | 197 | **0** | 80 | 57 |
| 1.06, `h1` | 72 | 0 | **6** | 0 | |

And the end of it: the cargo of index 17 at station 14 has the mark 24 November 1851, 18:00. Twenty-four months later is 24 November 1853, 18:00; the two prices are the same in every save from March 1852 to 2 November 1853 and $16,400 apart on 2 December.

By the earlier tool, `k1` is **refuted** ([rival-trains-k1-105-v1.json](rival-trains-k1-105-v1.json)) for this one cargo, since that test forgot that the hold ends; `g2` holds ([rival-trains-g2-105-v1.json](rival-trains-g2-105-v1.json)).

## 1.06, played

2026-12-25, `h1`: [rival-orders-106-v1.json](rival-orders-106-v1.json). Rivals founded by the 4th, 6th (two) and 8th save. **The order holds in every one of the seven saves with trains**, 2 to 8 of them: the least number of cars is 1 at the first stop and 0 at the second. In 1.05's games it is 0 at both.

**What follows from it**, by `tools/rival-trains.py`: of 14 trains seen on their way to their second stop in 1.06, **none is without a load** ([rival-trains-106-v1.json](rival-trains-106-v1.json)). In 1.05's `g1` 2 of 16 are, both in the save of August 1850 ([rival-trains-105-v1.json](rival-trains-105-v1.json)): they left empty, as 1.05 lets them.

### Rule A by the first tool: held as declared, but not by a clean test

| | Ways a cargo was seen to go | Later saves tried | Dearer at the first than at the second, two saves running |
|---|---:|---:|---|
| 1.05, `g1` | 24 | 81 | none |
| 1.06, `h1` | 18 | 39 | two: a cargo of index 16 by $6,144 and $8,496, one of index 24 by $1,856 and $2,240 |

That is what the page says of both. **The tool was changed twice after these figures were first seen**, and each time 1.05 had been given as refuted:

1. At first every car with a load was taken to go to the stop its train names. A train that stands at a stop names that stop until it leaves: seen in the known trips of [cargo-trip-v1.md](cargo-trip-v1.md) and [named-car-v1.md](named-car-v1.md). So loads of standing trains were taken the wrong way round (15 of 42 ways).
2. Then standing trains were turned round. Three ways were left, and one had a load going where it was worth $10,960 less, which 1.05 does not do. Trains also stand on the way, for one another on the single track, and cannot be told from those at a stop. So **moving trains alone** count now.

Both changes follow from what a train's record means and not from the rule. But they were made with the result in view, so `g1` and `h1` do not test 1.05's half. **`k1`, `g2` and `g3` do**, by the tool as it is now: declared on 2026-12-25, before any of the three was played. 1.06's half rests on two ways in one game.

## Declared before the game in 1.06 was played

- **The run.** `h1`: the same copy of the vanilla *Germantown* (byte `0x28` cleared, no other), begun the same way in the full 1.06 (`1993c46d…`), the same first answer, nothing after that. Ten months, by when every chairman's wait of at most 270 days is over; a save as each month begins.
- **D, the order.** By `tools/rival-orders.py`: in every save with a train, the least number of cars is **1 in the first order of every train and 0 in the others**. Any other number refutes it. A game in which nobody founds is `not-seen`.
- **D, what follows from it.** In no save is a train on its way to its second stop without a car that has a load. One that is refutes that the byte makes it wait, or that the train began at its first order; which of the two cannot be told.
- **A.** For each cargo that a car has aboard in some save, the price in the cell of the station where it was loaded and of the one it goes to, in all later saves. **1.05** (`g1`, not looked at for this): no price at the first is above that at the second, counted as $4,000 at least, in two saves
  that follow each other. **1.06**: one such pair shows that it is not held. None is `not-seen`: a train carries to where the price is higher, and the two may not cross within months.
- The two games are different draws. What differs between them is laid to the program only where the rule names it.

## Declared after `k1` was read by `rival-trains.py`, before the fields below were looked at in any save

2026-12-26. `rival-trains.py` gives `k1` (January 1852 to January 1854) as **refuted** for rule A in 1.05: a cargo of index 17, seen on its way from station 14 to station 13 until the save of April 1852, is dearer at 14 than at 13 in the saves of December 1853 and January 1854. In all saves between them the two prices are the same to the dollar.

**The declaration was wrong, not only the result:** it asked that the price *never* be above, and the rule it was to test holds it *for 24 months* ([rules-106-v1.md](rules-106-v1.md), A). It is left as it is, and its result too. To be tested instead, from the program (`0x0042c110`, `0x0042cb30`): a station's record holds for each cargo where the last of it went
(`+0x2ba`, 4 bytes by cargo) and the minute it was taken (`+0x38e`); while the clock is less than `0xec400` minutes past that, 672 days, 24 months, the price of its cell is made no more than the price there, that counted as $4,000 at least.

- **Tested**, by `tools/price-hold.py`, in every save of `g1`'s first year, `g2`, `k1` (1.05) and `h1` (1.06): each station and cargo with a minute and a station that stands.
- **1.05:** no price above the one there while the 24 months run. **One that is refutes it.** After they have run out it may be above: how many are, is counted.
- **1.06:** prices above, within the 24 months, in some save; none is `not-seen`.
- **The cargo of index 17 at station 14** was taken 24 months before a moment between the saves of November and December 1853, if the rule ends as it says.
- Prices are made at moments of their own, not at the save: if one is above by a price that has only just moved at the other end, that counts as above all the same.
