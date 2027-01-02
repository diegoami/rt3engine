# Shares of other companies, mergers, and the end of the player's own (v1)

2026-12-24 · [#433](https://github.com/diegoami/rt3engine/issues/433). The step after [rivals-building-v1.md](rivals-building-v1.md). Implemented as `rt3_kit::companies` (`merger.rs`: votes, returns, bonds, the shareholders'
patience), `engine::dealing` (how others deal in shares), `engine::track` (`merged.rs`: two networks in one) and `engine::session` (`rivals/shares.rs`, `rivals/mergers.rs`, `ending.rs`); the window's part is
`rt3play::host` (`bank.rs`, `rivals.rs`), the script's `rt3play::player` (`buyout.rs`).

Claim levels: **corroborated** where two independent records agree, **inferred** where the code reads so and nothing contradicts it, **unknown** where neither helps. Addresses are of the executable, base `0x00400000`; numbers of
strings are `RT3.lng`'s. **No original game was run**, so no vote of the original was seen. What the engine does instead is under [*Declared*](#declared).

## What the original does

**Which version:** all of it is read from the owner's 1.05 program. No range that the community patch 1.06 changes
([community-106-exe-diff-v1.json](community-106-exe-diff-v1.json)) lies in a function named on this page, so the code read here is the same in both.
What those functions call was not compared, and neither program was run.

A month has 28 days here and a year 336. All **inferred** unless it says otherwise.

### Shares

| What | Where |
| --- | --- |
| **Every player can buy and sell shares of every company** by the thousand, with the fees, lots and moves of the price that hold for their own ([money-and-shares-v1.md](money-and-shares-v1.md)). **Corroborated** by the manual (*Stock Market Panel*) and by the maps, whose records of players have a place for each of 32 companies | `0x00477110`, `0x00476460`, `0x00476e50` |
| **To spend:** cash and half of what all shares together are worth. The manual says the same (**corroborated**) | `0x004763b0`, `0x00476ff0` |
| **A margin call** goes by all shares. A person has until the end of the next month; everybody else's are sold at once. **Those of other companies go first**, a player's own company last | `0x004771e0` |
| **Selling short:** somebody with fewer than 1,000 shares can sell fewer than half of what the public has, less what is sold short already (others a quarter), from $5 a share on, but not of the company they run; [more below](#selling-short). It takes 1.5 times the price in *to spend*. A *short squeeze* buys them back when more is short than half of what the public has. **Corroborated** by the manual (*Short Selling*) | `0x00476c40`, `0x00429910`, 289, 290, 659 |
| **Dividends** are paid to all who hold shares | `0x004276d0` |

### How those deal whom no person plays (`0x00406d00`)

- **Who and when:** once a month each player who runs a company, and one who wanted to found a company and found no room or no line for one. One who still means to found keeps the money for it (`0x004073a0`).
- **How:** a thousand shares at a time, always the best deal there is among all companies, the player's too, up to 200 times, until none is good enough.
- **What a share is worth to them** is not its price: what earnings, revenue and book value make of it, without the dividends, and moved half as much by the economy. **Corroborated:** *Tutorial 2* keeps that number for both of its companies (`+0xd19`), and the formula gives both to five digits.
- **A purchase** scores what a share is worth over its price after the purchase, times 1.1 for their own company. **A sale** scores the price over the worth. It takes 1.15. With over $100,000 in cash a purchase scores more by as much.
- **Character:** two of the seven numbers of each of the 41 characters: how much they like to deal in the shares of others, and to buy on credit (`0x005f2d37`, `0x005f2d2f`). A third is for selling short (`0x005f2d33`). So six of the seven are known now, with [the four of building](rivals-building-v1.md#what-weighs-in).
- They keep a thousand shares of their own company.
- **Bars of a map:** no trade in shares; none on credit (`+0x4a7f`, `+0x4a83`).

### Selling short

Read again on 2026-12-26 for `money` 3. All **inferred**; what the manual says of it agrees.

| What | Where |
| --- | --- |
| **One bar for both:** a map that bars buying on margin bars this too (2565) | `+0x4a83`, `0x00476c40` |
| **To sell** so many, *to spend* has to be at least the price before the sale times their number | `0x00476c40` |
| **Lots:** a sale's goes by the shares held, short or not; a purchase's by the signed number, so what is short is bought back 1,000 at a time. That needs no money, only shares with the public | `0x00476e50`, `0x00476ff0` |
| **Worth:** what is short counts once against one's worth, and 1.5 times against *to spend* | `0x00476320`, `0x004763b0` |
| **The margin call** goes through the companies in their order, one's own last: what is held is sold, what is short bought back, until *to spend* is not below zero | `0x004771e0` |
| **The squeeze** comes at once, for everybody, by thousands, while more is short than half of what the public has | `0x004771e0` |
| **Both are looked at after every deal of anybody** | `0x00433850` |
| **Who is short** pays each dividend, and the price a share in a merger; has no vote. If the company is wound up, nothing is owed any more | `0x004276d0`, `0x00427e20`, `0x004ebd10`, `0x00426d60` |
| **Those whom no person plays** do it only while they run a company. The score of the sale counts by half, by their liking to deal in others' shares, and by half again by the seventh number of their character, 10 to 200 % | `0x00406d00`, `0x005f2d33` |

### A merger (`0x004ec640`, `0x004ebd10`, `0x00427e20`)

| What | Where |
| --- | --- |
| **Who:** a person who runs a company offers it, on its page (*Attempt merger*, 1480). **Nobody else ever does:** the function that merges is called from that window and from the messages of a game between persons alone | `0x004c56a0`, callers of `0x00427e20` |
| **The offer:** from the price of a share now to twice as much, for all shares there are. The company's cash has to do for all of it; what the other has in cash does not count | `0x004eb250`, `0x004eb280`, `0x004ec640` |
| **The public votes** by *m* = (offer / usual − 1) / premium × 0.7 + 0.1 + (return − 0.1) / 3, give or take 0.1 by chance. That part of its shares is for it, in whole thousands. *Usual* is the mean of the price and of what the books make of it; *premium* is 1, or what events of the map make of it; *return* is what the shares of the company that offers earned by the year, over five years | `0x004ebd10`, `0x004246b0` |
| *Return* is the ledger's line 33. **Corroborated:** exact for all 15 finished company-years of *Tutorial 2* | `0x004246b0` |
| So the price of today brings a tenth of the public, and twice the price eight tenths, from a buyer whose shares earned 10 % a year | |
| **Every player who holds shares** votes with all of them: for it where *m* − 0.1, give or take 0.2, is over a number drawn from 0 to 1. **Who runs the company** counts 0.45 less | `0x004ebd10` |
| A person's own shares are for it in a game for one | `0x004ebd10` |
| **It takes more than half of all shares.** 625 says the same of another vote, below | `0x004ebd10` |
| **Voted down:** no other offer for 12 months (728) | `+0x15f` |
| **Carried:** each player gets the price for their shares, the company pays for all, and gets the other's cash and what it has in track, stations, trains and industry at their value in its books | `0x00427e20` |
| **Its bonds** come too. A company has 20 at most: what is more goes into the last one, which then has the mean rate and the mean year of all in it | `0x00427e20` |
| **Its rights** to territories come too. Its income and its loads do not | `0x00427e20` |
| The other company is no more. Its chairman has none then | `0x00426d60` |
| **A bar of a map:** no merging. *Chicago to New York*, *Japan Trembles*, *Mexico*, *Third Republic*, *War Effort* and *Greenland Growing* have it | `+0x4adb`, 2558 |

**What is left of a company that was wound up** is in the same list: its track and stations for **two thirds** of what they stand at in its books, without a vote, and they stand at as much in the buyer's then (`0x00424200`, `0x00427e20`). [standing-railways-v1.md](standing-railways-v1.md) said half, which was wrong.

### Control of a company

- **Another vote makes a player chairman** of a company they do not run (*Attempt Takeover*, 1468). It is here since 2026-12-28: [below](#a-vote-for-a-chair). A person can also resign, which is not here.
- **Shareholders dismiss a chairman** (`0x00428ad0`), as a year ends. It takes all of this: the public has more than half of the shares; the chairman's performance was under −15 this year and −10 the last, while a share earned less than a dollar; and 1.75 times the performance in percent of the public's
  shares, with those of all players no person plays where that is over 50 %, are more than half. **The first time they warn**, and the next year they do it (299 to 301). The company runs on without a chairman.
  **Checked by a game of the original** (*Crossing the Alps*, 2026-12-27): 18,000 of 20,000 shares with the public, performance -14 in 1879 and -34 in 1880, with under $1 earned a share in both years. It warned at the end of 1880 and dismissed the player in December 1881. 1.75 × 34 % of 18,000 are 10,710 votes, just over half; the bound there is -32. The same game loaded again and played on did not dismiss them.
- **Creditors wind a company up** as a year ends: for the player's company after three years in a row with a share under $5 (the years before: $7 and $9), less than nothing in cash and in book value, and a loss of over $10,000. **After two they warn** (302, 303). Its trains are sold, its industry has no owner, its track stands.
- One word of a map bars both (`+0x4ac7`, 2553): four of the offered ones and *Go West!* have it.
- A player without a company goes on. They can found another with their own money.

**Unknown:** how the original's own votes come out in play, and how often others really buy what.

## In the engine

A new game with costs has `boot.money: 2`, by which the player's own company can end, and one of a map with others `boot.rivals: 3`, by which everybody deals in all shares and the player can buy companies. Games with `1` and `2` play on as they were:
three of them were pinned with their digests before anything was changed. Every sandbox and *Go West!* keep theirs.

- **Orders:** `buy-shares-of` and `sell-shares-of` (a company by its number, and how many), `offer-merger` (a company, and dollars a share) and `buy-railway`. What a vote comes to follows from the seed and the state, so a replay has the same.
- **Whose is what:** what a chairman has of the company they run is in its purse, as before. All other shares are kept by player and company, and stay with a player who loses their company.
- **After a merger** the railway of the other is the player's, and every order works on it: join it, branch off it, lay a second track, build a station on it, send its trains elsewhere, take it down.
  - *Paths* are numbered anew: what stood on the map of the player's, what stood of the other's, what the player laid, what the other laid. Taking down does the same, and an order names what is there as it is given, so earlier orders replay.
  - *Stations* keep the numbers they had, which are far from the player's. The next one the player builds has the player's next number.
  - *Trains* get the player's next numbers. All trains of both stay where they are, with their cargo and their stops.
  - *Undo* does not reach behind it.
- **Of two stations with one name** the second gets a number.
- **The books** have track, stations and trains at what the other had them at, piece by piece, so what is taken down later is written off right.
- **A limit to track** is not touched by what is bought.
- **The map's events** see it as something that was built, as in the original (`0x00427e20` ends with that trigger).
- **Rules** count the player's shares of others in their worth, and the companies that are left.
- **The end** (until `money` 6, 2026-12-31; since then the player [goes on without a company](without-a-company-v1.md) as in the original): the scenario is lost, if it was not decided before; the clock can run on, no order for the company is taken, and the player can still deal in shares of others. A company whose shareholders dismissed the player runs on with the trains as they were.

**Repaired on the way:** a rival's stations that stood on the map were counted as built ones where its books were read, which moved $50,000 for each from its track to its stations. Its worth was right. Games with `boot.rivals` 1 and 2 keep it, for their digests.

### In the window

All by mouse, at 800 × 600.

- **A company's page** has two buttons more: *Shares* and *Buy it*. *Shares* says who holds how many, and buys and sells; the stock market leads to those of all companies.
- **An offer** is made on a page of its own: the price now, the offer and what it comes to, the cash there is, what the company brings in cash and debt, how many votes it takes, the player's own, and between what bounds the public is likely to vote. Two buttons raise and lower it, one lets them vote, after a
  question that says what is paid and what a refusal means. Within a year of a refusal the page says when to come back, and has no such button.
- **A paper** says how everybody voted and what follows.
- **What is left of a company** that ended has its price on its page, and a button.
- **The warnings** and the end are told as cards that hold the clock, with what can be done.

## Declared

- **Short selling** (since `boot.money` 3; a game begun before has none): the brokers look after a deal of the player and once after those of all others in a month, not after each of theirs. Who holds less than 1,000 shares but some sells them first.
- **Nobody whom no person plays has sold short in any game measured here:** 32 games over ten years each of *Germantown*, *East Coast, USA*, *Mississippi Valley*, *Britain*, *Third Republic*, *Orient Express* and *Chicago to New York* (`rt3ctl/examples/shorts_spread.rs`). A usual character wants a price of 1.6 times what a share is worth, the keenest 1.15 to 1.3; the highest seen was 1.33 times, but for shares of a dollar or two. The 766 maps and saves of the original at hand have nobody short either.
- **Trains, companies and their worth are as before** in those games, within the scatter: *Germantown* 23.4 trains after 120 months with both, *East Coast, USA* 9.2 with both. The brokers look sooner than before, which moves some chairmen's money a little.
- **From a save** what a person has of other companies' shares comes over, and what anybody is short. No save at hand has either, so it is tested with made-up numbers alone.
- **No vote for another chairman**, no resigning, and no second company for a player who lost theirs: a scenario is lost with the company.
- A player who is dismissed leaves the company as it is: nobody buys or renews trains for it.
- Of a company that a map has for the player, the years before the game are not held against them.
- The player's shares of others at a map's start are not taken over. No map here has any.
- The likely votes of the public before the offer: the original says only that a premium and good years help.
- Others' deals are not told one by one; the pages show who holds what.
- What is bought of a company that ended serves nobody until the player sends trains there. The sheds and towers work at once.

## Not built

- **Rivals merging.** The original has none, and so has the engine.
- **Second tracks and industry of rivals**, as before.
- *Southern Pacific* can be judged; no play has won it. It is offered since 2026-12-28 ([seven-maps-v1.md](seven-maps-v1.md)). Its bronze asks for track from Los Angeles to Wichita by whomever, its silver and gold for New Orleans too, with some 500 pieces to lay at first and more for each town that is joined. Buying the companies in between is possible now;
  the scripted player buys to earn, not to join lines, and lost in 1881.
- *State of Germany*'s choice of a company to play.

## What came of it

- **In play:** the script wins *Britain* and *Germantown* in gold with seeds 7, 8 and 9, by buying every other company. *Britain* takes two votes and ends in May 1841 with seed 7. What moved elsewhere, for the better and the worse, is in
  [scenario-plays-v1.md](scenario-plays-v1.md#the-present-version-shares-and-mergers).
- **The shareholders are strict:** in 14 of the 96 plays they dismiss the script's player, whose railway had earned less for years. No play was ended by creditors. Cash does not help: a line in *Ireland* with one old train and $4.7M in the bank was dismissed in 1883, and with a new locomotive every six years it was not.
- **Others beside a player who does nothing** (`rivals_alone`, *Britain*, 25 years, seed 7): both founders lay lines as before, some 1,200 to 1,300 miles each. The companies come to 220,000 and 199,000 shares, and the two buy them: after 22 years Sir John Forrest has all 220,000 of the first company and 48,000 of the second, and the public none. So a company that
  is left alone for long can be bought only with its chairman's own votes, which count 0.45 less for an offer. The idle player is dismissed.
- **Time:** in that game a month takes 7 to 31 ms and the longest tick 102 ms.

## In the real program

The Linux program was run on *Britain* at 800 × 600 with pointer events alone, 2026-12-24, by a script that is not kept: the list of companies, a company's page, its shares, 1,000 of them bought, an offer of $87 a share, the question, the vote carried, the paper about it, and the railway as the player's own. The orders were in the log.
The pictures were looked at by eye. The warning, the dismissal and the lost scenario were looked at in pictures of the same window code, not in the real program. Nothing was run on Windows.

## Checks and commands

`crates/rt3-kit/src/companies/merger.rs` (votes, returns, bonds, patience, and *Tutorial 2*'s numbers), `crates/engine/src/dealing.rs` (the worth of a share and the best deal), `crates/engine/tests/mergers.rs` (an authored country: shares, votes, what follows a merger, orders on what was bought, both ends, replay),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (three games of the version before with their digests; what stands of an ended company bought in *Dutchlantis*), `crates/rt3play/tests/window_rivals.rs` (by mouse at 800 × 600: a company bought, an idle player warned and dismissed),
`crates/rt3play/tests/player.rs` (*Britain* in gold, replayed).

```sh
cargo run --release -p rt3play --example play_scenarios -- Britain Germantown --seed 7,8,9
cargo run --release -p rt3ctl --example rivals_alone -- "$RT3_HOME" 25 7 Britain
```

Pictures, the Windows build and the replayed journeys are private: `rt3drive:rt3engine/evidence/ui-mergers-2026-12-24-01/`.

## A vote for a chair

A player with a tenth of a company's shares can ask its shareholders to make them its chairman, once in twelve months after a vote that was lost (`0x0050ccc0`, `RT3.lng` 623 to 627). Nothing is bought and nothing is paid. A map can bar it (`+0x4acf`, five do).

**The vote** (`0x0050c940`):

- The public: 0.2, less a sixtieth of what its chairman's performance is, and an eightieth of the player's more, and by chance up to a tenth more or less. That part of its shares, from none to all, is for the player, in whole thousands.
- A player no person plays, and who does not run the company, is for it with all their shares where a number from 0 to 100 is less than that part in per cent, moved by chance up to 20. Its chairman is always against it.
- It takes more than half of all shares. A tie is lost.

**Beside the running original**, 27 votes in *Britain*, each from a fresh start of one of eight saves. In thousands of shares, what the public gave the player:

| Company, performance of its chairman and of the player | Public | In the original | By the rule |
|---|---|---|---|
| Birmingham, 1845: 21, 40 | 32 | 9, 10, 13 | 8 to 14 |
| | 28 | 8, 11, 11, 12 | 7 to 12 |
| | 21 | 7, 8, 8, 9, all four won | 5 to 9 |
| Leeds, 1845: 35, 40 | 16 | 0, 2, 2, 3 | 0 to 3 |
| | 14 | 0, 1, 2 | 0 to 3 |
| | 10 | 1, 1, 2 | 0 to 2 |
| Leeds, 1851: 4, -33 | 19 and 12 | 0, six times | 0 |

None stands against it. The engine takes over the same eight saves, and its votes on them lie in the same bounds. Which way a single vote goes is its own chance and not the original's.

**After a win** (`0x00428a30`, `0x00427c70`):

- The player runs the company as it stands: track, stations, trains, cash, debts, industry. Their own cash and all their shares stay theirs. The trains keep the stops they had, where a computer's chairman chose the next one anew each time, so they can earn less until somebody looks at them.
- What the scenario asks of the player's company it asks of the new one: a connection that the old one had is open again. The question before the vote says so.
- The company they left goes on without a chairman. It pays its bonds back from its cash, as in the original's game that was looked on for a year. Its trains run on.
- What shareholders think of the player goes along, less 7 for every year that they had the old chair under ten. The salary begins at $10,000 again, and only the years in the new chair count for a dismissal.
- The chairman who lost it keeps cash and shares and can found another company, where the map lets them.

**Declared:** whoever was dismissed or wound up cannot ask, for the scenario is lost then; since `money` 6 they can. A company that the player founded has no name here, and is called *Your First Line* once they left it. The names given to trains go with nobody.

**The order** is `take-over`, with a company's number. It has a stream of random numbers of its own, so a game without it is what it was.
