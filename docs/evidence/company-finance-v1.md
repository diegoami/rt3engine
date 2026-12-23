# Company and chairman money (v1)

Claim level: **field names and formulas read from the executable, checked
against maps and saves**. Established 2026-12-23,
[#364](https://github.com/diegoami/rt3engine/issues/364). Implemented by
`rt3_kit::companies::Finance` and `rt3_kit::players::Chairman`, over the
records of [gmp-actors-v1.md](gmp-actors-v1.md). Addresses are the image's,
base `0x00400000`. Nothing was run in the original.

Unless a line says **measured** or **inferred**, it is read from `RT3.exe`.
Offsets are from the start of the record.

## The company record (30,340 bytes)

| Offset | Type | Field | Basis |
|---:|---|---|---|
| `+0x00` | i32 | id, equal to the slot | `0x00428420` |
| `+0x3b` | i32 | chairman's player slot, 0 for none | `0x00427c70` |
| `+0x3f` | i32 | active; 0 once liquidated or merged | `0x00424fd0`; measured |
| `+0x43` | i32 | year the present chairman took over | `0x00428420`, `0x00427c70` |
| `+0x47` | i32 | shares outstanding | `0x00427450` |
| `+0x4b` | f32 | dividend per share and year | `0x004276d0` |
| `+0x4f` | f32 | trade pressure in shares, times 0.9 a month | `0x00424fd0`, `0x004276d0` |
| `+0x53` | f32 | dividends paid per share this year | `0x004276d0` |
| `+0x57` | f32 | first share price | `0x00428420` |
| `+0x5b` | i32 | number of bonds, at most 20 | `0x004275c0` |
| `+0x5f` | 20 × 12 | bond: principal i32, due year i32, rate f32 | `0x004275c0` |
| `+0x14f` | i32 | chairman's yearly salary, default 10,000 | `0x004276d0` |
| `+0x153` | i32 | overhead for the year, default 6,000 | `0x004276d0`, `0x00425bc0` |
| `+0x157` | 8 | founding date, packed | `0x00428420` |
| `+0x163` | i32 | year of bankruptcy, 0 for none | `0x00425a90` |
| `+0x17b`, `+0x24f` | 53 f32 each | loads hauled per cargo, before and in this year | `0x0042e580` |
| `+0x323` … `+0x343` | 9 f32 | this year's loads, load-miles and load-miles × speed: all, express, freight | `0x00423ef0` |
| `+0x35b` | 614 i32 | effect table in percent; entries 43 to 46 (`+0x407`) are the company variables | `0x00436590`, `0x0042e580` |
| `+0xd07` | i32 | founding time in minutes | `0x00428420` |
| `+0xd7b` | f32 | share price as last computed | `0x00424fd0` |
| `+0xd7f` | 43 × 11 f64 | the ledger: line, then years ago | `0x0042a5d0` |
| `+0x1c47` | 43 f64 | the same lines summed since the founding | `0x0042a5d0` |
| `+0x1d9f` | 25 × 909 | territory accounts, by territory slot | below |
| `+0x7664` | 7 i32 | track pieces, as in the accounts | `0x00426c20` |

The existing `founded_year` reads `+0x43`. It is the founding year only while
the first chairman stays: the British Isles saves carry two companies with 1830
there and 1829 in the founding date. `Finance::founded_year` reads the date.

## The ledger

The labels are from the string table at `0x00620b8c`, which the executable
indexes by the same line number. Costs and bonds are stored negative.

| Line | Label | Line | Label |
|---:|---|---:|---|
| 1 | Express revenue | 10 | Overhead |
| 2 | Freight revenue | 11 | Salaries |
| 3 | Industry profits | 12 | Misc. costs |
| 4 | Misc. revenue | **13** | **Cash** |
| 5 | Track maintenance | 14 | Stations |
| 6 | Station maintenance | 15 | Track |
| 7 | Train maintenance | 16 | Trains |
| 8 | Fuel | 17 | Industry buildings |
| 9 | Interest | 18 | Bonds outstanding |

Lines 19 and up are statistics (breakdowns, loads, per-share figures, trains).
Their current value is in other fields, and the ledger holds finished years
only; the stored column of the current year is stale for them.

At the end of a year `0x00425bc0` moves every column back by one and clears
lines 1 to 12. The balances, lines 13 to 18, carry over.

An amount is booked by `0x0042a080`, which also moves cash, or by
`0x0042a040`, which does not. An asset bought is two entries of the second
kind: cash down, asset up.

### Computed lines

`0x00429c70`:

| Line | Meaning | Formula |
|---:|---|---|
| `0x2c` | Total revenue | 1 + 2 + 3 + 4 |
| `0x2e` | Operating expenses | 5 + 6 + 7 + 8 + 10 + 11 + 12 |
| `0x2f` | Interest | 9 |
| `0x2d` | Total expenses | `0x2e` + `0x2f` |
| `0x2b` | Net profit | `0x2c` + `0x2d` |
| `0x30` | Total assets | 13 + 14 + 15 + 16 + 17 |
| `0x31` | **Book value** | **`0x30` + 18** |

So **book value = cash + stations + track + trains + industry − bonds**, all at
the value the ledger carries. The event variable *Company Book Value* (17) is
line `0x31`. *Company Cash* (14) is line 13 alone. *Company Total Assets* (16)
leaves cash out (`0x0042ea2f`), unlike the ledger's line of that name, and
*Company Debt* (15) adds an overdraft to the bonds.

### What is charged

`0x004276d0`, once a month:

| Line | Amount |
|---|---|
| Track, station maintenance | 5 % a year of lines 15 and 14, times an effect and a difficulty factor |
| Overhead | `+0x153` / 12, times an effect |
| Salaries | `+0x14f` / 12 |
| Interest on cash | cash × rate / 12. Rate: prime less 4 points, at most 4 % above $2M, 3 % above $5M, 2 % above $20M and 1 % above $500M, and at least 1 %; interest counts at most $500M. Overdrawn: prime + (10 − credit rating) / 100 + 2 points |
| Interest on bonds | every third month, a quarter of bonds × their weighted rate |
| Dividend | every third month, shares × `+0x4b` / 4, from cash with no income line |

Fees, all booked under *Misc. costs*:

| Act | Fee | Address |
|---|---|---|
| Issue a bond | **2 %** of the principal | `0x004275c0` |
| Repay a bond early | 2 % | `0x00423d70` |
| Issue stock | **5 %** of the proceeds | `0x00427450` |
| Buy back stock | 2 % | `0x004273c0` |

The 5 % and 2 % agree with the frames in the *GermanTown* and *Texas Tea*
guides ($1,756K net of 42,000 shares at $44; $490K net of a $500K bond). A
bond runs 30 years in the AI's calls, and is repaid without a fee at the end of
its due year. Its rate is prime + (10 − credit rating) / 100 (`0x00427540`).

At the end of a year, when the share price is above $100, `0x00425bc0` splits
the stock by price / 50.

## The share price

`0x004248d0` gives the value the accounts justify, `0x00424fd0` the quote:

1. Four parts: earnings per share × 10 and revenue per share, each averaged
   over five years with recent ones heavier; dividends × 30, scaled up for
   years of rises; and book value per share.
2. Weights 40, 10, 20, 30. In the calendar year of the founding only book value
   counts, and the others come in over four years. The largest part weighs a
   quarter more, the smallest a fifth less.
3. Times 0.8 to 1.2 for the state of the economy, and less for ten years after
   a bankruptcy.
4. For its first years a company with a lower first price moves away from it
   by the month.
5. Times a factor for recent trades, damped outside 0.6 to 1.7.
6. Times the effects of entry `0x37`, and rounded to a dollar.

`Finance::computed_share_price` is that formula, less the chairman's own effect
entry. **Measured:** it gives the stored price for both companies of
*Tutorial 2*, a game eight years on ($57 and $64), and for the active company
of the three British Isles saves ($55). For *Tutorial 2* company 1 the value of
step 3 is 51.936 against 51.943 cached in the record within the same minute.
Maps whose money was edited after the last computation store an older price, so
the shipped scenarios are no general check.

## Territory accounts

909 bytes each, for slots 0 to 24. The counter pairs are this year and the
years before; the event variables call their sum "LTD".

| Offset | Field |
|---:|---|
| `+0x00` | access, one byte ([territories-v1.md](territories-v1.md)) |
| `+0x01`, `+0x05` | loads delivered to the territory |
| `+0x09`, `+0x0d` | loads hauled from the territory |
| `+0x11`, `+0x15` | revenue of the first |
| `+0x19`, `+0x1d` | revenue of the second |
| `+0x21` | 7 i32 track pieces: single, double, transition, electric, overpass, bridge, tunnel |
| `+0x3d`, `+0x111` | 53 f32 each: delivered to, per cargo |
| `+0x1e5`, `+0x2b9` | 53 f32 each: hauled from, per cargo |

**A load counts when a train arrives**, not when it is loaded. `0x004adf30`
sets the arrival station and settles every cargo car; `0x0041cbc0` books the
car's load and empties it; `0x004abf00` adds it once to the territory of the
departure station and once to that of the arrival station. The departure
station is the train's last stop (`0x004ab830`), so "from" is the start of the
leg and not the place the cargo was produced: a load carried on from an
intermediate stop counts again, from there.

A cargo slot is the one-based position in the installed catalogue sorted by
name: Coffee is 10, Oil 25, Mail 22, Passengers 27, Troops 37. **Measured** on
*Tutorial 2*, the only map with hauled loads: slots 22, 27 and 37 add up to the
express loads, all slots to the loads hauled, and the accounts of all
territories to the same sum in both directions.

The per-cargo event variables start at 131, in groups of 61 with the cargo slot
as the remainder. Each scope has a this-year and a lifetime group, labelled by
language strings 2774 to 2785:

| First variable | Scope |
|---:|---|
| 131, 192 | whole game |
| 253, 314 | company |
| 375, 436 | delivered to a territory |
| 497, 558 | hauled from a territory |
| 619, 680 | company, delivered to a territory |
| 741, 802 | company, hauled from a territory |

Coffee hauled out of Mexico by a company, since the founding, is therefore
variable 812 with Mexico as the territory.

## The player record (3,243 bytes)

| Offset | Type | Field | Basis |
|---:|---|---|---|
| `+0x00` | i32 | id | `0x00476140` |
| `+0x04` | i32 | in use; 0 for a scenario's spare slots | `0x00476140`; measured |
| `+0x154` | f64 | cash, negative when borrowed on margin | `0x00476050` |
| `+0x15d` | 32 i32 | shares held, by company id; negative when short | `0x00476320` |
| `+0x1dd` | i32 | company chaired | `0x00427c70` |
| `+0x1e1` | i32 | human | `0x00476140`; measured |
| `+0x1e9` | 10 × 2 f64 | yearly history of cash and stock value, newest first | `0x00476810` |
| `+0x2ab` | 614 i32 | effect table; entries 47 to 50 (`+0x367`) are the player variables | `0x00436590`, `0x0042e580` |

**Net worth** (`0x004767a0`, selector 3; event variable 26) is the stock value
plus cash. The stock value (`0x00476320`) is the sum over the 32 slots of
shares × the current share price, a short position counting negative. There is
no term for the company's own cash or book value.

**Purchasing power** (`0x004763b0` plus cash) counts half of a long position
and one and a half times a short one. Below zero, the margin call
`0x004771e0` follows.

A chairman's cash earns prime less 4 points when positive and costs prime when
negative, monthly (`0x00476560`), after the salary and the dividends.

## Checks against the saves

- **Books balance.** In the populated save (`RT3_TRACK_SAVE`, 1829-02-13) Great
  Republic's income lines sum to −1,557.7, and its book value fell from
  1,100,000 to 1,098,442.25. Station maintenance is 958.33 on 230,000 of
  stations, overhead 500, the salary 833.33.
- **Founding.** In both control saves the founder holds 2,000 shares at $55
  with −10,000 cash: net worth 100,000. The company holds 1,100,000 in cash,
  20,000 shares × $55.
- **A month on.** The founder's cash went from −10,000 to −9,220: a salary of
  833 and 53 of interest on the rest. The rival's went from 150,000 to
  150,375, which is 3 % for a month at a prime rate of 7 %.
- **Debt.** For all 37 shipped companies the bond line is the negated sum of
  the principals.

## Open

- The credit rating (`0x00425320`) and the overhead formula (`0x00425bc0`:
  a square root of recent revenue and profit) are located, not decoded. No
  dividend limit (`0x00426260`) is implemented.
- What the difficulty factor in the monthly charges is for each level
  (`0x00424100`), and the labels of the effect entries.
- Where income tax of any kind would be: none is booked by the monthly and
  yearly passes.
- Fields not named above, among them `+0x34b`, `+0xd31` and `+0xd57`.
- The save held with a running company is six weeks old and has hauled nothing,
  so revenue and cargo fields are checked on *Tutorial 2* only.

## Reproduce

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
export RT3_CONTROL_SAVE="$PWD/review-tmp/saves/rt3engine-bi-18290101-202.gms"
export RT3_TRACK_SAVE="$PWD/review-tmp/saves/b1.gms"
cargo test -p rt3-kit companies
cargo test -p rt3-kit players
cargo run --release -p rt3-kit --example finance_records -- "$RT3_HOME/Data/Tutorial/Tutorial_2.gmp" "$RT3_TRACK_SAVE"
sh tools/ghidra/headless.sh Decomp.java 0x0042a5d0 0x0042a2e0 0x00429c70 0x0042a080 0x0042e580 0x004276d0 0x00425bc0
sh tools/ghidra/headless.sh Decomp.java 0x004248d0 0x00424fd0 0x004275c0 0x00427450 0x00476320 0x004767a0 0x004763b0
```
