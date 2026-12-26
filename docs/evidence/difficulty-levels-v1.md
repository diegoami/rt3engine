# The four levels of difficulty (v1)

For [#577](https://github.com/diegoami/rt3engine/issues/577): what *Easy*, *Normal*, *Hard* and *Expert* change in the original. **Claim level: static**, read in the 1.05 program (`accb099b…`), but where a save or the manual says the same.

@@TOP@@

## Declared before the saves were looked at for it

2026-12-26. The level is a byte at `+0x7d` of the settings, which a save holds behind the tag `0x3714`. A company's record holds at `+0xd31` how far it is on the computers' row: 0 a person's, 1 a computer's.

- **The level is 1, *Normal*,** in every save of a game that this project began itself, since no run ever touched the choice. It is one of 0 to 3 in every save there is.
- **The company of a person has 0 at `+0xd31`**, and any other company **1**, in every save where no person holds shares of it. One of another value refutes the reading of when it moves (`0x0042772e` to `0x00427794`), unless it was taken over by a chairman (`0x00427d47`) or a person held shares before.
- **Upkeep of track and stations** of a rival at *Normal* is 5 % / 12 of what they stand at, by the factor 1.0, to the dollar. If a save of another level turns up, its factors are looked for in the month's books and in its cars' value, and that is said.
- What was known: the level 1 in the saves of the seats, of *British Isles* and of *Germantown*, and the pay's factor 1.13 there ([cargo-trip-v1.md](cargo-trip-v1.md)); the upkeep of `g1`'s four companies at 1.00, by Track A. `+0xd31` was not looked at in any save.
