# The companies a map starts with do business (v1)

**A later step:** since [#431](https://github.com/diegoami/rt3engine/issues/431) chairmen found companies and all of them lay lines, in games with `boot.rivals: 2`: [rivals-building-v1.md](rivals-building-v1.md). What this record says of
a company's month, its trains, its money and its end holds for those too. Its engine is that of `boot.rivals: 1`, whose games play on as they were; what changed since is marked *(#431)*.

2026-12-24 · [#429](https://github.com/diegoami/rt3engine/issues/429). Implemented as `rt3_kit::rivals` (what the map says of
them), `rt3_kit::companies` (`rival.rs`: what they do with their money), `engine::rivals` (what they decide about trains) and
`engine::session` (`rivals.rs`: how they run beside the player).

Claim levels: **corroborated** where two independent records agree, **inferred** where the code reads so and
nothing contradicts it, **unknown** where neither helps. Addresses are of the executable, base `0x00400000`. **No
original game was run**, so how rivals really fare there was not compared. What the engine does instead is under [*Declared*](#declared).

## Which maps have them, and until when

Read from the records of all 41 shipped maps of version 9701 and from their events (records: corroborated, by what each company
owns on the map ([standing-railways-v1.md](standing-railways-v1.md)); dates: inferred from the events).

| Map | Others at the start | What becomes of them by event |
| --- | --- | --- |
| *East Coast, USA* | Atlantic & Southern and Roanoke Railroad, each with a railway and 2 trains, no chairman | nothing |
| *Japan Trembles* | Niigata Blue, a railway and 2 trains, no chairman | destroyed in parts and ended, May and June 1964 |
| *Chicago to New York* | the USRA, money alone, with a chairman | ended April 1920 |
| *British Isles* | two with money alone | ended on the first day |
| *Southern Pacific*, not offered | five with railways and chairmen, no trains | nothing |
| *State of Germany*, not offered | two with money alone | the player chooses one of three companies; the others end |
| *War Effort*, not offered | USRA Depot Yards, 3 trains and no track | nothing |

*Dutchlantis*, *Germany*, *South East USA* and *War Effort* also list companies that were wound up before the start. **On most other maps a
rival is only a chairman without a company**, who founds one later, as they do here since #431.

## What the original does

All **inferred** unless it says otherwise.

| What | Where |
| --- | --- |
| **The month's turn:** the charges of every company; the players' interest; the month's events; the margin; then the players, who found companies and deal in shares; then every company that no person runs, **also one without a chairman** | `0x0040a590`, `0x00406c10`, `0x004019e0` |
| **A company's turn:** lay or extend a line; trains; in November a second track where more than 300 trains a year pass and there is $100,000; in November and December industry, with $300,000 and two stations; money | `0x00404ce0`, `0x00409950`, `0x004059e0`, `0x004014b0`, `0x00401c50` |
| **How many trains it wants:** loads at its joined stations that another of them pays over $2,000 more for, by the cars a train of that year has and the number of stations; between half of its stations and all, at least two | `0x00408f70`, `0x00407bd0` |
| **Buying:** the first two at once, one for each 16 it is short of, else by a chance of 10 % for each it lacks. It looks at no price first; it borrows after | `0x00409950` |
| **Which locomotive:** acceleration, reliability, fuel, top speed, its price and years on sale, times a chance of 80 to 120 %. A wire is no reason to buy electric | `0x004078a0` |
| **Old trains:** from 33 years, longer in early years and shorter in late ones, replaced, or given up where there are too many | `0x00409950`, `0x004aefb0` |
| **Where a train goes:** it chooses again at every arrival: what waits here for the next place and there for the way on, by the distance; less where others are bound; first to places never visited. A factor for months without a visit is computed with its sign turned, and so never acts | `0x00409770`, `0x00408380` |
| It may use other companies' stations within 85 cells, and run on their track for a share of the pay | `0x00408380` |
| **Borrowing:** $500,000 while cash is below -$250,000, or below -$30,000 in a month it bought a train; no rating is asked, up to 20 bonds. Dear bonds are exchanged when that saves $8,000 a year | `0x00401c50` |
| **Paying back** its dearest bond when cash is $15,000 above it and it costs 6 % or more | `0x00401c50` |
| **Shares:** buys back 1,000 while it has over $800,000 and 1.2 times their price, both times its chairman's patience (0.8 to 1.25); sells two lots to repay dear bonds, once a year | `0x00401c50` |
| **Dividend:** in December, from the second year: a sixth of the last three years' profit a share, averaged with the old one | `0x00401c50` |
| **Bankruptcy** by its own choice, when debt is far above what it ever earned, or cash below -$300,000 after three bad years: half its debt goes, and it runs on | `0x00401c50` |
| **The end:** after three bad years without a chairman and four with one: share below $5, worth less than nothing, a loss over $10,000, cash below nothing. Its trains are sold off, its industry has no owner, its shares are worth nothing. **Its track and stations stay** and can be bought, for two thirds of what they stand at (this said half before #433) | `0x00428ad0`, `0x00426d60`, `0x004ec640` |
| **What a chairman's character decides:** seven numbers for each of 41 characters: how readily they found a company, buy on margin, sell short, deal in others' shares, extend lines and buy industry; the meaning of one is **unknown** | table `0x005f2d2b` |
| **Paid by a table of their own:** 1.12 on *Easy* where a human gets 1.37, 1.19 on *Normal* for 1.13, and other factors ([difficulty-v1.md](difficulty-v1.md); this line had it the wrong way round before #567) | the record's `+0xd31` |
| **Bars of a map:** no replacing, no trains given up, no buying of trains, no winding up, no founding, no second founding | scenario `+0x4a97` to `+0x4ad7` |
| ***The highest* of all** compares every active company, or every player; one that ties has it; the number written beside it is not looked at | `0x004323a0` |

## In the engine

A new game with costs of a map that has other companies has `boot.rivals: 1`. A game without the field, every sandbox, *Go West!* and all maps without other
companies keep their digests. Two games that the version before made, of *East Coast, USA* and of *Louisiana*, are pinned.

- **By the player's rules.** The session puts what a company has in the place of the player's, runs the month's or tick's rule and puts it back. So its trains load, are paid, wear,
  break down, wait for each other and stop for water as the player's do, and its fuel, upkeep, overhead, interest and share price follow the same ledger.
- **Goods are shared.** What waits at a place goes to whoever comes first, with passengers and mail. Each company has its own trains and stations. Towns grow for all.
- **What it decides** is the table above but for the first, third and fourth part of its turn: it buys, renews and gives up trains, sends them, borrows, repays, exchanges bonds, deals in its own shares, pays dividends and goes bankrupt.
- **It ends** by the bad years or by an event. Its trains go, its industry has no owner, its track and stations stand idle, and the player is told. Track can be laid across them.
- **Events** reach it: money, rights, territories destroyed, the end of a company or of a player, and the conditions that ask about a company, each company or each player.
- **Companies have the map's numbers.** The player's is the map's own, or the next free one. Before, it was always 1, and an event for a company by its number could miss the player: in *Japan Trembles*, where theirs is
  number 2, it did. No other offered map addresses the player's company so in a game for one. Older games and sandboxes keep number 1.
- **Everything is saved** as the seed and the orders: a replay has the same rivals to the bit.

**In the window** the first card says that their trains run. They are drawn as the player's are, and marked brown on the map in the corner. The pointer on one says whose it is, where it goes
and what it carries. **The original's button for companies**, the first of the middle row, lists all of them; a click on a row opens a page with who runs it, its trains, stations and miles, loads hauled, cash, debt, worth, profit of
this year and the last, and the price of a share, and a button that goes to its railway. The player's own row opens their company's money. A bankruptcy and an end come as news.

## Medals

| What is asked | Now |
| --- | --- |
| Number of companies; *highest of all companies* | judged where every company is known: where no chairman without one could still found one. That is *Southern Pacific*, whose medals all ask for the highest book value |
| Number of companies: *Britain* and *Germantown*, gold | **not judged** in this step: chairmen there have over $80,000 and would found companies. Judged since *(#431)* |
| Highest net worth of all players: *Third Republic*, gold | the same |
| Loads, connections and track that count all companies | count the rivals' too |

*Southern Pacific* can be judged and is still not offered: no play has won it, with mergers either ([mergers-v1.md](mergers-v1.md#not-built)).

## Declared

- A train chooses its way at the end of each round, not at each arrival, and keeps to two stops.
- Rivals run on their own track and use their own stations alone.
- Rivals are paid as the player is, without the factor of the easy level.
- The running year begins with no income and no cost, as the player's does.
- A chairman without a company keeps what they have (with interest, *(#431)*), and nobody but its chairman holds a company's shares in name.
- A town's age counts from the first station of anyone.
- What is left of a company that ended serves nobody.
- A sandbox has no rivals: the maps' other companies stand idle there, as in all older games.
- The wording of the news, and what the page about a company shows.

## Not built

- **A second track and industry** bought by a rival. New lines and companies founded on the way came with #431.
- *(Built since #433: [mergers-v1.md](mergers-v1.md))* **Buying other companies' shares, and merging.** It takes a player's purse with shares of several companies; orders and a page for each company's shares; the vote of the
  holders (over half) and a wait of 12 months after a refusal; and joining two railways in one, where the engine holds that what stood at the start comes first in the network. Then the track of a
  company that ended can be bought too.
- *(The same)* **The end of the player's own bad company.** The rule is known (three years); it needs a card that warns, and an outcome for it.
- *State of Germany*'s choice of a company to play.
- Other companies' rights shown to the player, and rivals on each other's track.

## How they fare

With a player that does nothing (`rivals_alone`, seed 7). It shows that they live, not that they do as in the original.

| Map | What came of them |
| --- | --- |
| *East Coast, USA*, 1830 to 1920 | both live, with 2 or 3 trains and about $0.75M in cash |
| *Japan Trembles* | Niigata Blue ends in June 1964; 76 miles of its track stand idle |
| *Southern Pacific* | five companies buy 2 to 8 trains each and run them |
| *Chicago to New York* | the USRA keeps its money until its end |

**Times**, release build. A month of an idle player's game, before and now, by 80 months stepped from the command line: *East Coast, USA* about 2.5 and 3.8 ms, *Southern Pacific* with its five companies
about 11 and 19 ms. The slowest single tick there was 18 ms, in the first year. Opening a game takes 0.02 s more, 0.13 s in *Southern Pacific*.

What the scripted player reached beside them is in [scenario-plays-v1.md](scenario-plays-v1.md#other-companies-do-business).

## In the real program

The Linux program was run on *East Coast, USA* at 800 × 600 with pointer events alone, 2026-12-24: the start card, the clock, the list of companies, the page of one, and the button to its railway.
The pictures were looked at by eye. There was no journey with checks, and nothing ran on Windows.

## Checks and commands

`crates/rt3-kit/src/rivals.rs` and `crates/rt3-kit/src/companies/rival.rs` (what the maps say; each rule of money), `crates/engine/src/rivals.rs` and
`crates/engine/tests/rivals.rs` (authored games: hauling, shared goods, buying, borrowing, the end, events, comparisons, replay), `crates/rt3play/tests/window_rivals.rs` (by mouse at 800 × 600, and
*East Coast, USA* with its own art), `crates/rt3ctl/tests/playthrough_eastern_canada.rs` (a pair saved and resumed; two games of the version before with their digests).

```sh
cargo run --release -p rt3-kit --example company_starts -- "$RT3_HOME"/maps/*.gmp
cargo run --release -p rt3ctl --example rivals_alone -- "$RT3_HOME" 10 7 "East Coast, USA"
```
