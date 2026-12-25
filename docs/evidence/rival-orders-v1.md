# What a rival tells its trains, in both programs (v1)

For [#532](https://github.com/diegoami/rt3engine/issues/532), rule **D** of [rules-106-v1.md](rules-106-v1.md): 1.06 has a rival's train wait for one car at its first stop. With it, as far as the same saves show it, rule **A**:
1.06 holds no price down to where the cargo went.

## 1.05, in saves that were there

Read on 2026-12-25 from the first year of *Germantown* `g1` ([rivals-observed-v1.md](rivals-observed-v1.md)), and the start of *East Coast, USA*: the least number of cars, byte `+0x22` of an order, is **0 in every order of every rival's train**: 2 to 8 trains, months 4 to 12, and
the 4 trains that *East Coast* starts with. The page's reading holds.

## 1.06, played

2026-12-25, `h1`: [rival-orders-106-v1.json](rival-orders-106-v1.json). Rivals founded by the 4th, 6th (two) and 8th save. **The order holds in every one of the seven saves with trains**, 2 to 8 of them: the least number of cars is 1 at the first stop and 0 at the second. In 1.05's games it is 0 at both.

What follows from it, and rule A, are not read yet: a version-9901 save with a railway has no reader for its cars and cells here.

## Declared before the game in 1.06 was played

- **The run.** `h1`: the same copy of the vanilla *Germantown* (byte `0x28` cleared, no other), begun the same way in the full 1.06 (`1993c46d…`), the same first answer, nothing after that. Ten months, by when every chairman's wait of at most 270 days is over; a save as each month begins.
- **D, the order.** By `tools/rival-orders.py`: in every save with a train, the least number of cars is **1 in the first order of every train and 0 in the others**. Any other number refutes it. A game in which nobody founds is `not-seen`.
- **D, what follows from it.** In no save is a train on its way to its second stop without a car that has a load. One that is refutes that the byte makes it wait, or that the train began at its first order; which of the two cannot be told.
- **A.** For each cargo that a car has aboard in some save, the price in the cell of the station where it was loaded and of the one it goes to, in all later saves. **1.05** (`g1`, not looked at for this): no price at the first is above that at the second, counted as $4,000 at least, in two saves
  that follow each other. **1.06**: one such pair shows that it is not held. None is `not-seen`: a train carries to where the price is higher, and the two may not cross within months.
- The two games are different draws. What differs between them is laid to the program only where the rule names it.
