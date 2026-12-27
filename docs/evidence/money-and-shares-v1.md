# Bonds, shares and the player's own money (v1)

2026-12-23 · [#403](https://github.com/diegoami/rt3engine/issues/403) · step 10b-6 of the
[capability matrix](../scenario-capability-matrix.md). The formulas are `rt3_kit::companies` (`deals.rs`), a map's
own start and bars `rt3_kit::money`; the game's part is `engine::money` and `engine::session` (`money.rs`), the window's
`rt3play::host` and `rt3play::chrome` (`bank.rs`). The records and the ledger's lines are in
[company-finance-v1.md](company-finance-v1.md).

Claim levels, given for each rule:

- **corroborated**: read in the original 1.05 program by static analysis *and* found in saves or maps of the original;
- **inferred**: read in the program alone. That it does in play what it says there was not seen;
- **unknown**: not found.

No original game was run and no number was fitted. Addresses are the image's (base `0x00400000`). Saves are private.

## In short

The player founds a company with their own money, and strangers put in ten times as much. From then on there are two
purses: the company's, which builds, and the player's, which holds shares, a salary and dividends. The company can
borrow $500,000 at a time, sell new shares or buy them back, and pay a dividend. The player can buy and sell
shares, partly with borrowed money. The price of a share follows what the company earns, pays and owns.

## Founding

`0x0047bea0`, `0x0047c220`, `0x0047d080`, `0x00428420`. **Corroborated:** exact for the British Isles saves
($100,000: 20,000 shares at $55, 2,000 of them the player's for $110,000) and for *Go West!*'s known start.

- The map's header has the player's money (the first of 16 places of 9 bytes from file offset `0x322`).
- The player's part goes by $10,000, the strangers' is ten times it and at most $4,000,000.
- The first price is a ten-thousandth of the sum, halved while it is $100 or more. The shares go by thousands. The
  company's cash is shares × price in whole dollars.
- A company that the map has for the player starts with its own cash, shares and price. Its year of founding is the
  scenario's first (`0x004268e0`).

**This changes the start of new games.** Every scenario but *Go West!* had $2,720,000, which is *Go West!*'s own. A
map with $100,000 for its player now starts with $1,100,000. Most games are **harder** for it.

## The company's year

| Rule | Level and error | Where |
| --- | --- | --- |
| **Overhead**: $6,000 in the first year. Then from up to three finished years: 100 % of revenue and 160 % of profit, their mean, times the square root of the mean in $100,000 as a percentage. What is above 10, 15 and 20 % counts half each time, 40 % at most; at least $1,000 | corroborated: **exact to the dollar in 15 of 15** company-years of *Tutorial 2* | `0x00425bc0` |
| A twelfth of it each month, times the events' sum for it | corroborated: $500 a month in the British Isles save | `0x004276d0` |
| **Salary** of the player: $10,000, then by the performance of the year | corroborated: 15 of 15 exact, the performance too | `0x00428ad0` |
| A **bonus** now and then for a good performance | inferred: none was paid in those 15 years | `0x00428ad0` |
| **Interest on cash** each month: the prime rate less 4 points, less for the part above $2, 5, 20 and 500 million, and at least 1 % | corroborated: 3 % at a prime rate of 7 % | `0x004276d0` |
| **Interest on an overdraft**: prime + (10 − credit) + 2 points, a twelfth each month, on its own interest too. [ten years of it below](#a-company-far-below-zero-ten-years) | corroborated 2026-12-27: exact to the dollar over two years | `0x004276d0` |
| **Interest on bonds** and the **dividend**: a quarter each as March, June, September and December begin | corroborated by one payment of the dividend in *Tutorial 2* before 23 April | `0x004276d0` |
| **Credit**, 0 to 10, from three years' profit against interest, debt against worth, and the economy | corroborated **in part**: 15 of 15, [with two things chosen](#what-was-chosen-for-credit-and-price) | `0x00425320` |
| **Price of a share** at a year's end | corroborated **in part**: 14 of 15 within $2, with the same choice. The other company had bought back a fifth of its shares that year, and the pressure of that is not kept. The price as it stands is exact for both companies, with nothing chosen | `0x004248d0`, `0x00424fd0` |
| **A split** as a year begins with a price above $100: price / 50 shares for one | corroborated: *Tutorial 2*'s figures per share are of the shares of their time, and the rows above come out once splits of three and of two for one are counted | `0x00425bc0` |
| **Prime rate**: 9 % less a point for each state of the economy (0 to 4), and the events' points | inferred | `0x004339b0`, `0x00433740` |

### What was chosen for credit and price

The map does not keep the state of the economy of past years, nor the rates of bonds that are gone. So for each year one
state, 0 to 4, was looked for that suits both companies, and for the seven years of the second company, whose old bonds are
gone, any rate from 7 to 12 % was let pass.

- The ratings alone leave one state for five of the eight years: 3, 4, 4 for 1872 to 1874 and 1, 1 for 1877 and 1878.
- They leave two for 1875 (3 or 4) and for 1876 (2 or 3), and any for 1871. There 3, 2 and 2 were taken, by the prices.

So the ratings of the first company and the prices of five years are a test; the rest shows only that nothing contradicts the
formulas.

A slip is kept: when the credit for one bond more is asked, that bond is taken *off* the debt when interest is
weighed, and added when debt is.

### A company far below zero, ten years

*Eastern China* bars both the creditors' winding up and bankruptcy, and says as it begins that the company *"can borrow as much money as you need"*. The original played ten years from a save of its first minute in which the company's cash was set to −$3M in a copy; it had no track and no trains. **Nothing ended it**: it stands, with the same chairman, and the game says nothing of the debt. The one message was the player's own broker's, for the shares fell to $1.

| January | The original | Here, two games from the same save |
|---|---:|---:|
| 1954 | −$3,645,223 | **−$3,645,223** in both |
| 1955 | −$4,460,876 | −$4,482,831, **−$4,460,876** |
| 1959 | −$10,054,210 | −$10,037,615, −$10,087,310 |
| 1963 | −$22,875,543 | −$22,950,295, −$22,689,110 |

What differs is how prime moves by chance. *Not shown:* more than ten years, a company with a railway, and the other maps that bar both.

## The deals

| Deal | Rule | Level | Where |
| --- | --- | --- | --- |
| **Bond** | $500,000 for 30 years, 20 at most; credit of 5 with it counted; prime + (10 − that credit) points; the bank keeps 2 % | inferred; the 2 % in a guide's frame | `0x004c3890`, `0x004275c0`, `0x00427540` |
| Repay early | the sum and 2 %, from cash. Else it is repaid **as its year begins**, without a fee | inferred | `0x00423d70`, `0x00425bc0` |
| **New shares** | a twentieth of the shares, by thousands, at the price that lot presses it down to; 5 % is kept; not under $5, and not when both of the last two issues are less than a year old | inferred; the 5 % in a guide's frame | `0x004c3f30`, `0x00427450` |
| **Buy back** | the same lot from the public, at the price it pushes up; cash of 1.2 times it; 2 % on top | inferred | `0x004c46d0`, `0x004273c0` |
| **Dividend** | $0.50 a share at the founding; a limit by the last profits and the cash. The board cuts or stops one that cannot be paid | inferred | `0x00426260`, `0x004276d0`, `0x004c5140` |
| **Bankruptcy** | after two full years of loss, and five years after another: half of each bond goes, the cash goes, the shares become half as many again | inferred | `0x00425a90`, `0x004c56a0` |
| **Shares for oneself** | lots of 1,000, larger for who has many; 2 % for the broker; to spend: one's cash and half of what the shares are worth | inferred; the half and the first debt agree with the British Isles save | `0x00477110`, `0x00476460`, `0x00476e50` |
| **Margin call** | when that sum is below zero: until the end of the next month. Then the broker sells by thousands until it is not | inferred | `0x004771e0` |

A deal moves the price: up by what is bought and down by what is sold, and a tenth of that wears off each month.

**Bars.** A scenario can bar dealing in shares, buying with borrowed money, new shares, bonds, bankruptcy and a
change of the dividend (`+0x4a7f` to `+0x4a93` of the scenario). They are in the map and are kept. *South East Australia*,
*Italy*, *Tex-Mex* and *Louisiana* bar bonds, for example.

## In this engine

- **New games with costs of a map judged by its own rules** have it: `boot.money` 1 and `boot.rules` 8. *Go West!*, every
  sandbox and every older game have none and keep their digests.
- **Orders:** `issue-bond`, `repay-bond`, `issue-shares`, `buy-back-shares`, `set-dividend`, `declare-bankruptcy`, `buy-shares` and
  `sell-shares`. They are saved, replayed and in the digest. A refusal names its reason and changes nothing.
- **Rules can ask** for the player's cash, shares and net worth, total assets, the year's revenue and profit, and debt.
- **Events can change** the player's cash, the price of shares, credit, the prime rate and overhead.
- **The ledger** has the lines of the original by year beside the cargoes: maintenance, trains, office, salaries,
  interest, fees, and what is left.

```sh
rt3ctl sim session order --checkpoint <file> --log <file> --order '{"issue-bond": {}}'
```

**In the window**, by mouse at 800 × 600: the original's own buttons for the company's detail and for the stock market (2035
and 2014 of `GameWindow.imb`, [identified](../ui/original-widgets.md)) open a sheet each. Every deal is asked first,
with what it costs, what is left and what it means later; a loan and its repayment also with the credit they lead to
(`Session::credit_after`, #416).

## Overhead, fuel and salaries

They were not charged. In *Tutorial 2*'s larger company of 1878, on revenue of $1,630,000:

| | What it came to | Now |
| --- | --- | --- |
| Overhead and salary | $206,000, 13 % of revenue | **charged**: read, and exact against the ledgers. It makes these games harder |
| Fuel | $125,000 with eight trains; $15,000 to $20,000 a train and year, 8 to 45 % of revenue over the years | **charged since #413**, by weight and way ([train-movement-v1.md](train-movement-v1.md)), and held against these ledgers within a tenth |

## Declared

- The founder puts in all their money and takes all that strangers offer. The original asks for both.
- A company the map has for the player is taken over with its cash, shares and bonds, and since #420 with its railway and its
  books, turned over three times as the original does ([standing-railways-v1.md](standing-railways-v1.md#its-books-against-the-originals-2026-12-27)).
- **A sandbox has no money.** The original's gives its company $90,000,000 and lifts every bar. Here nothing costs
  anything in one, so there is nothing to finance, and medals for the player's worth are not judged in one.
- What a train costs for each trip is this engine's own and stands as *Running trains*, on the ledger's line for fuel. Since #413 that line is the original's fuel.
- The levels of difficulty: maintenance has the factor 1.0 of the second level (`0x005f3cd8`: 0.9, 1.0, 1.05, 1.1).
- The sheets use the default dialog's frame and buttons with words. The art of the original's two windows is not identified.
- Sums are kept in double precision where the original rounds some to single.

## Not built

- Other companies' shares and merging came with #433, and selling short with `money` 3 ([mergers-v1.md](mergers-v1.md)).
- **The end of a bad company.** The original warns after two bad years, and creditors wind the company up after three; shareholders
  can dismiss a player who has not the most votes (`0x00428ad0`, inferred). Since #433 it holds here too ([mergers-v1.md](mergers-v1.md)), in games with `boot.money: 2`; another's company ends since #429.
- *Highest of all players* is answered since #429 where no player could still found a company. Since #431 those who can do ([rivals-building-v1.md](rivals-building-v1.md)), and it is answered everywhere: *Third Republic*'s gold is judged.

## Checks

`crates/rt3-kit/src/companies/deals/tests.rs` (each formula with made-up numbers, and the 15 company-years where the installation is
there), `crates/engine/tests/money.rs` (each deal and refusal, a margin call, the months of interest and dividends, a bond
that falls due, bars, rules and events, replay with bonds and shares open), `crates/rt3play/tests/window_money.rs` (all by clicks at 800 × 600,
and *Texas Tea* with its art), `crates/rt3ctl/tests/playthrough_eastern_canada.rs` (a pair with bonds and shares open; two games of
the version before with their digests). What a script reached is in [scenario-plays-v1.md](scenario-plays-v1.md).

```sh
cargo test -p rt3-kit companies
cargo test -p engine --test money
cargo run --release -p rt3-kit --example money_starts -- "$RT3_HOME"/maps/*.gmp
```
