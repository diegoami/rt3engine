# The page *How long things last*

[#556](https://github.com/diegoami/rt3engine/issues/556). The bot reckons with numbers that the original tells in words alone ([what it shows](../evidence/what-the-original-shows-v1.md), [fair play](../evidence/fair-play-v1.md), the third point). This page tells them to whoever plays or watches. **It is this client's own**: the original has none like it.

**Where:** *News* in the objective's pane, then *How long things last*, in every game that has the map's news. Its code is `crates/rt3play/src/lasting.rs`.

**No number is written down there.** Each comes from the engine as the open game has it: its year, its level, the cargoes that are traded now. What a game does not have is left out.

| The page tells | From | How sure |
| --- | --- | --- |
| How long passengers, mail and troops wait: 72, 62 and 102 weeks, four to a month | `PATIENCE`; [express-v1.md](../evidence/express-v1.md#waiting) | corroborated in saves; the post office read |
| How much of each cargo spoils in a year, where nobody fetches it | `spoils_in_a_year`: 24 times a year the stock loses the rate, 0.3 to 0.6 by the years of the game, times the cargo's factor over 24; [freight-movement-v1.md](../evidence/freight-movement-v1.md) | read |
| What age adds to a locomotive's upkeep, and what the want of oil does | `older` (`0x004aead0`) | read; four years of upkeep in the books of *Poland* fit it |
| How long eight cars and one take to load, and eight to unload, this year | `at_the_station` and `quicker` (`0x004adf30`, `0x004ac6d0`, `0x00434130`) | read; the original varies the unloading by a quarter either way |
| What the level makes of what a load brings | `Level::pays`; [difficulty-v1.md](../evidence/difficulty-v1.md) | read, and corroborated on *Normal* |

**A mistake of the first draft, put right:** it had 3 in 10 of most goods spoil in a year. That is the rate before a cargo's own factor. In *Britain* in 1840 milk loses 15 % in a year, livestock and produce 13 %, meat 9 %, coal, iron and lumber 3 %. The scripted player still reckons with 0.3 for every cargo (`SPOILS` in `crates/rt3ctl/src/player.rs`), and takes from it how much comes in a year.
