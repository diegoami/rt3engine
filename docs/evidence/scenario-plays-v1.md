# What a scripted player comes to in each scenario (v1)

2026-12-23 · [#387](https://github.com/diegoami/rt3engine/issues/387) · after steps 10b-1
to 10b-4 of the [capability matrix](../scenario-capability-matrix.md). Implemented as
`rt3play::player`; the command is the example `play_scenarios`.

**Current launcher notes: [*Trains 3*](#trains-3-weekly-bills).** [*Rivals 5*](#rivals-5) is the version before it. [*Shares and mergers*](#the-present-version-shares-and-mergers) (#433) changed 22 scenarios; the other 10 come out as in [*Rivals build*](#rivals-build) (#431) or, where that did not change them, as in [*Second tracks, and a map's limit to track*](#second-tracks-and-a-maps-limit-to-track) (#427), and *Japan Trembles* as in [*Other companies do business*](#other-companies-do-business) (#429). Everything else is history, kept as it was written: *Rivals build* is the version before it, *Other companies do business* the one before that, *Idle track is given up* is the version before it (#425), *The railway a map starts with* the one before that (#420), *Pull, slopes, breakdowns and fuel* the one before that (#413), *Speeds, miles of track and joined territories* the one before that (#411), *Bonds, shares and the player's own money* the one before that (#403), *Passengers, mail and
troops* the one before that (#399), *News, choices and what events do* the one before that
(#397), *Industry and the original's prices* the one before that (#393 and #394 together), *With the original's prices* and *With
industry* have each change alone, and the rest is of the version before both (#387).

Claim level: **plays of this engine by a script.** No person played them, and no original
game was run. They show that a medal *can* be reached in this version, not that it is as
hard as in the original. All money is that of a game with costs, on the engine's one level
([costs-v1.md](costs-v1.md)).

## Trains 3: weekly bills

2026-12-26 · [#567](https://github.com/diegoami/rt3engine/issues/567), `boot.trains` 3: trains are billed by the week and leave their first loading at once
([cargo-trip-engine-v1.md](cargo-trip-engine-v1.md)). The same 47 plays as [*Rivals 5*](#rivals-5), by the unchanged script, on vanilla 1.05. The launcher uses
[these results](scenario-plays-trains-3-v1.csv). With seed 7 six of 32 end in another medal:

| Scenario | *Rivals 5* | Now |
| --- | --- | --- |
| *Italy* | gold in June 1968 | silver in December 1970 |
| *Crossing the Alps* | silver in December 1910 | gold in December 1907 |
| *Chicago to New York* | silver in December 1930 | gold in January 1928 |
| *Central Pacific* | gold in September 1873 | silver in December 1875 |
| *Orient Express* | lost in January 1914 | silver in December 1913 |
| *New Beginnings* | lost in January 2022 | silver in December 2021 |

With seeds 7 to 12:

| Scenario | *Rivals 5* | Now |
| --- | --- | --- |
| *Eastern China* | 2 golds, 1 silver, 3 bronzes | 5 golds, 1 bronze |
| *Dutchlantis* | 1 silver, 2 bronzes, 3 losses | 2 bronzes, 4 losses |
| *Chicago to New York* | 5 golds, 1 silver | 4 golds, 2 silvers |

So they go both ways. **Why each went as it did was not looked into**, and one seed says little of a scenario: any change of the rules sends the script another way.
*Eastern Canada* is won in its second year instead of its fourth, with 5 works in place of 14.

*New Beginnings* alone takes about half an hour, in the search for ways of the script's lines. It does with the program from before this change too (both were
stopped after 100 seconds, where every other scenario ends within 90).

## Rivals 5

The engine played all 32 offered scenarios with freight at seed 7 on the vanilla 1.05 installation, with towns 2,
the map's default seats, and [annual town loads](rivals-building-v1.md#germantown-with-annual-town-loads-538).
The three sampled scenarios also ran at seeds 8 through 12. The launcher used the [47 results](scenario-plays-rivals-5-v1.csv) until [*Trains 3*](#trains-3-weekly-bills).

| Scenario | Earlier launcher note | Current seed-7 result |
| --- | --- | --- |
| Italy | Silver | Gold in June 1968 |
| Crossing the Alps | Gold | Silver in December 1910 |
| Japan Trembles | No medal | Silver in December 1985 |
| Germany | Gold | Silver in December 1902 |
| East of Mississippi | No medal | Silver in December 2015 |
| Texas Tea | No medal | Gold in February 1915 |
| Mississippi Valley | No medal | Gold in October 1913 |
| California Island | No medal | Bronze in December 2080 |

The sample notes still read gold in 2/6 for *Eastern China*, silver in 1/6 for *Dutchlantis*, and gold in 5/6 for
*Chicago to New York*. Their seed-7 medals were gold, bronze, and silver, respectively.

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- \
  "Eastern China" Dutchlantis "Chicago to New York" --seed 8,9,10,11,12 --csv
```

## Towns whose sizes change

2026-12-25 · [#494](https://github.com/diegoami/rt3engine/issues/494), `boot.towns` 2 ([town-change-v1.md](town-change-v1.md#the-sizes-in-the-engine)). **Not all scenarios were played, and those that end otherwise were not looked into but for one.** The tables below are of versions before towns changed at all.

One play with seed 7 by each version of the towns' step, in the same program and with the same script, its mend included:

| Scenario | `towns` 1 | `towns` 2 |
| --- | --- | --- |
| *Alternate USA* | pending, $865.65M | pending, $1546.12M |
| *Argentina Opens Up* | gold 1894, $80.06M | gold 1894, $69.12M |
| *Britain* | gold 1841, $6.68M | gold 1841, $6.75M |
| *British Isles* | gold 1842, $63.61M | gold 1841, $54.89M |
| *California Island* | lost 2065, $1.90M | bronze 2080, $3.88M |
| *Central Pacific* | gold 1875, $77.27M | gold 1873, $77.21M |
| *Chicago to New York* | gold 1929, $171.32M | silver 1930, $200.76M |
| *Coast to Coast* | gold 1903, $63.01M | gold 1904, $54.48M |
| *Crossing the Alps* | silver 1910, $177.34M | silver 1910, $143.40M |
| *Dutchlantis* | gold 2042, $48.42M | bronze 2050, $1.77M |
| *East Coast, USA* | gold 1839, $61.82M | gold 1839, $64.20M |
| *East of Mississippi* | bronze 2015, $12.75M | silver 2015, $165.80M |
| *Eastern Canada* | gold 1897, $26.13M | gold 1898, $39.99M |
| *Eastern China* | gold 1972, $58.25M | bronze 1983, -$40.36M |
| *France* | lost 1975, $5.01M | lost 1975, $9.34M |
| *Germantown* | gold 1861, $69.82M | gold 1861, $68.40M |
| *Germany* | silver 1902, $634.00M | silver 1902, $1852.68M |
| *Greenland Growing* | lost 2053, $169.44M | lost 2053, $169.44M |
| *Ireland* | gold 1890, $162.54M | gold 1890, $194.82M |
| *Italy* | silver 1970, $44.87M | gold 1968, $30.32M |
| *Japan Trembles* | silver 1985, $44.09M | silver 1985, $35.96M |
| *Louisiana* | gold 1892, $183.30M | gold 1893, $153.44M |
| *Mexico* | gold 1887, $66.19M | gold 1888, $64.73M |
| *Mississippi Valley* | lost 1926, $8.02M | lost 1926, $22.31M |
| *Orient Express* | lost 1914, $5.78M | lost 1914, $17.19M |
| *Pacific NW* | lost 1956, $4.43M | lost 1951, $27.91M |
| *Poland* | lost 1998, $2.18M | lost 1998, $2.01M |
| *Rhodes Unfinished* | gold 1919, $39.15M | gold 1920, $36.01M |
| *Russia* | gold 1874, $175.30M | gold 1873, $141.62M |
| *South East Australia* | lost 1971, $3.58M | lost 1976, $2.78M |
| *South East USA* | gold 1844, $59.88M | gold 1844, $53.09M |

- **Three end better** (*California Island*, *East of Mississippi*, *Italy*) **and three worse** (*Chicago to New York*, *Dutchlantis*, *Eastern China*). One seed says little: a play can differ as much between two seeds. Why *Eastern China* ends with less than nothing was not looked at.
- **Not played:** *New Beginnings*, *Southern Pacific*, *Spanish Mainline*, *State of Germany*, *Tex-Mex*, *Texas Tea*, *Third Republic*, *War Effort*.

### The three that ended worse, with six seeds

2026-12-25, before #536 was merged. Seeds 7 to 12, both versions in the program of `f6cbf02`:

| Scenario | `towns` 1 | `towns` 2 |
| --- | --- | --- |
| *Chicago to New York* | 5 golds, 1 silver | 4 golds, 2 silvers |
| *Dutchlantis* | 2 golds, 4 lost | 1 silver, 2 bronzes, 3 lost |
| *Eastern China* | 2 golds, 2 bronzes, 2 lost | 1 silver, 4 bronzes, 1 lost |

So the script was no sure winner of the last two before either: it has fewer golds now, none of twelve for four, and fewer losses, four for
six. That is too few plays to say more, and why was not looked at. The rule itself was held against the original. **Another thing to look at,
in both versions:** in *Eastern China* the company ends with cash of -$42M to -$648M in eleven of twelve plays, and goes on.

### The launcher notes and *Eastern China*'s cash

Before [#523](https://github.com/diegoami/rt3engine/issues/523), these three vanilla 1.05
launcher notes used the six-run `towns` 2 sample above. The earlier seed-7 record supplies
the notes for the other scenarios.

*Eastern China* sets both the bankruptcy bar and the bar on dismissal and creditor winding-up.
These are properties of the map in both town-rule versions. The engine reads them through
`rt3_kit::money::read` and applies them in its deal quote and year-end company review. The company
can carry an overdraft while upkeep and interest continue to be charged each month. The script's
`cash` column shows the overdraft and `debt` shows bond principal separately. See
[money and shares](money-and-shares-v1.md) and [loss of a company](mergers-v1.md#control-of-a-company).

A vanilla 1.05 replay at `248199c` used `new_map_session` with costs, applied `with_towns_of`
before the first order, then ran `play_on` with the default strategy. Both companies below met
the three-year creditor test and were still operating when they earned bronze in December 1983.

| Town rules | Seed | Final cash | Final bond principal | Interest charged in the last closed year |
| --- | ---: | ---: | ---: | ---: |
| 1 | 8 | -$217.90M | $4.50M | $38.20M |
| 2 | 7 | -$67.57M | $2.50M | $12.15M |

Seed 7 with `towns` 1 finished with $21.18M in cash. The bars explain why the overdrawn companies
keep operating. The size of the overdraft remains unverified against an original-game
*Eastern China* ledger.

### Rival seating and the seeded regression plays

After [#523](https://github.com/diegoami/rt3engine/issues/523), 18 fresh plays used vanilla
1.05, `towns` 2, the new rival seating and seeds 7 to 12 with the default setup. The launcher
uses the best medal and its frequency from this sample.

| Scenario | Results |
| --- | --- |
| *Eastern China* | 2 golds, 1 silver, 3 bronzes |
| *Dutchlantis* | 1 silver, 2 bronzes, 3 losses |
| *Chicago to New York* | 5 golds, 1 silver |

Both *East Coast, USA* chairmen start with $300,000 from the seat table. At seed 7 the scripted player's gold comes in
February 1838, with $23.60M in cash and $11.88M in industry profit toward its $5M objective.
The earlier April 1839 result used `rivals` 3. Seed 7 also reached gold in *Central Pacific*
in September 1873 and lost *War Effort* in January 1949.

A separate seed-7 *East Coast, USA* replay reached October 1832 at tick 1011. Its two starting
railroads were still running. Daniel Drew and James Fisk had founded two more, both carrying
loads. The replay check follows the starting railroads and checks that resume reports every
company and reproduces the saved digest.

### *Central Pacific*: the script, not the rule

With seeds 7 to 12 its six golds became two golds, two silvers and two losses. In the two lost games that were followed the company had $24.9M and $9.4M to spend. It lacked **track**: the map lets it lay 800 pieces and 100 more each year. The next stretch of the line from Sacramento to Salt Lake City wanted 386, and 280 were left; in the other game
182 and 127. The script had laid the rest for lines that earn. With `towns` 1 it came through by little: 314 left for 280, two years before the end.

- **By hand the lost games are won.** The script's own orders were replayed up to a January, and after it one line alone was laid, as soon as the map allowed: silver from January 1867, 1869 and 1870 with seed 7, and from 1867 and 1870 with seed 8. From 1871 and 1873 on it is too late. No troops were tried, which gold asks for.
- **The rule does what it should.** In the lost game of seed 7 the growth of 53 towns and regions in five years was worked out again apart from the engine: the same to the last digits. Those that shrink most are regions whose works lose money, the *Mining* region and the *Great Salt Lake Desert*, by 2.5 to 3.5 % a year.
- **No other company** is on this map.
- **The mend** (`held_for` in `player.rs`): while a line that the goal asks for is not laid, the script keeps back the track that the map will not give in time, going by what it gave so far, 15 % more than the line should take, and three years before the date. Three was chosen among one to four by seeds 7 to 12. **On seeds 13 to 24, not looked at before, it wins 11 golds and a silver;**
  without it, 9 golds, two silvers and a loss. With `towns` 1 and no mend seed 24 is lost too.
- **It moves no other scenario:** only five maps limit track, and *Greenland Growing*, *Italy*, *Japan Trembles* and *Southern Pacific* came out the same with seeds 7 to 9.

```sh
. .cache/env.sh
cargo run --release -p rt3play --example play_scenarios -- "Central Pacific" --seed 7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24
cargo run --release -p rt3play --example play_scenarios -- "Eastern China" Dutchlantis "Chicago to New York" --seed 7,8,9 --years --diary
```

To play by `towns` 1, set `towns: whole.then_some(1)` in `crates/rt3ctl/src/session_cmd.rs`; no option does it.

## The present version: shares and mergers

2026-12-24 · [#433](https://github.com/diegoami/rt3engine/issues/433). Everybody deals in the shares of all companies, the player can buy a company, and the player's own can end ([mergers-v1.md](mergers-v1.md)).

**The player has one new rule** (`player/buyout.rs`), the same for all maps, written once and not tuned on a scenario. Where the goal asks that no other company is left it buys them all, the cheapest first, and saves and borrows for it. Elsewhere it buys one whose profit of last year is 15 % of what it comes to.
Of what it buys it runs the trains and stations as its own. It does nothing to please its shareholders.

All 32 offered scenarios were played with seeds 7, 8 and 9. **Ten came out as before.** The other 22, with the book value of each:

| Scenario | Seed 7 | Seed 8 | Seed 9 |
| --- | --- | --- | --- |
| *Britain* | silver 1865, now **gold 1841**<br>$165.3M to $5.4M | silver 1865, now **gold 1842**<br>$162.7M to $10.0M | silver 1865, now **gold 1842**<br>$183.4M to $8.5M |
| *British Isles* | gold 1846, now gold 1845<br>$53.1M to $57.7M | gold 1843<br>$49.9M to $58.9M | gold 1844, now gold 1845<br>$48.7M to $58.8M |
| *California Island* | lost 2081, now lost 2066<br>-$12.1M to $0.7M | lost 2081, now lost 2055<br>-$10.1M to $2.5M | lost 2081, now lost 2055<br>-$23.4M to $2.2M |
| *Coast to Coast* | gold 1904<br>$50.3M to $50.3M | gold 1903<br>$54.5M to $57.2M | gold 1903<br>$54.5M to $57.5M |
| *Dutchlantis* | bronze 2050, now **lost 2048**<br>$2.6M to $2.6M | bronze 2050, now **lost 2031**<br>$0.2M to $1.9M | bronze 2050, now **lost 2030**<br>-$3.6M to $0.4M |
| *East Coast, USA* | gold 1839, now gold 1838<br>$56.6M to $55.6M | gold 1839<br>$64.0M to $60.8M | gold 1839, now gold 1838<br>$59.6M to $56.4M |
| *East of Mississippi* | bronze 2015, now **lost 2010**<br>$6.0M to $2.4M | silver 2015<br>$61.6M to $69.0M | silver 2015<br>$140.4M to $136.9M |
| *Eastern China* | lost 1984<br>-$272.2M to -$272.2M | lost 1984<br>-$366.5M to -$366.5M | gold 1978, now gold 1981<br>-$17.6M to -$272.7M |
| *Germantown* | silver 1880, now **gold 1864**<br>$158.5M to $71.9M | silver 1880, now **gold 1865**<br>$138.6M to $66.2M | silver 1880, now **gold 1864**<br>$184.9M to $66.0M |
| *Germany* | gold 1899<br>$315.4M to $315.4M | silver 1902<br>$542.1M to $1302.7M | silver 1902<br>$541.8M to $1333.6M |
| *Ireland* | gold 1890<br>$159.5M to $159.5M | gold 1890<br>$123.9M to $123.9M | gold 1890<br>$125.4M to $125.7M |
| *Louisiana* | gold 1894, now gold 1896<br>$83.4M to $93.6M | gold 1894<br>$90.2M to $84.4M | gold 1900<br>$63.6M to $65.9M |
| *Mississippi Valley* | lost 1926<br>$3.8M to $10.2M | gold 1914, now gold 1915<br>$49.0M to $48.6M | bronze 1925<br>$23.0M to $23.0M |
| *New Beginnings* | lost 2022, now lost 2004<br>$1.8M to $0.8M | lost 2022, now lost 2004<br>$3.1M to -$0.9M | lost 2022, now lost 2012<br>$5.1M to $2.7M |
| *Orient Express* | lost 1914<br>$3.2M to $3.2M | lost 1914<br>$6.4M to $6.4M | lost 1914<br>$18.4M to $18.4M |
| *Pacific NW* | lost 1956, now lost 1952<br>$8.5M to $12.2M | lost 1956<br>$20.1M to $20.1M | lost 1956<br>$9.9M to $9.9M |
| *Poland* | lost 2019, now lost 1998<br>-$8.2M to $2.8M | lost 2019, now lost 1998<br>-$12.1M to $2.0M | lost 2019, now lost 1998<br>-$10.9M to $2.5M |
| *Russia* | gold 1874, now gold 1875<br>$97.7M to $99.3M | gold 1875, now gold 1873<br>$124.9M to $107.3M | gold 1874, now gold 1876<br>$100.2M to $110.9M |
| *South East USA* | gold 1842, now gold 1841<br>$45.5M to $37.0M | gold 1844, now gold 1843<br>$47.9M to $41.1M | gold 1842<br>$42.8M to $42.8M |
| *Tex-Mex* | bronze 2018<br>$35.6M to $36.9M | bronze 2018<br>$35.9M to $35.9M | bronze 2018<br>$20.2M to $20.2M |
| *Texas Tea* | lost 1919<br>$28.6M to $28.6M | lost 1919<br>$49.8M to $40.2M | lost 1919<br>$36.3M to $34.2M |
| *Third Republic* | gold 1882<br>$50.3M to $50.2M | gold 1879<br>$45.8M to $45.8M | gold 1881<br>$50.1M to $50.1M |

To see what comes from where, the same was played with that rule switched off:

- ***Britain* and *Germantown* win their gold with all three seeds**, and by the rule alone: without it both stay at silver. *Britain* is won within two years, when the two companies that were founded are still small. The low book value there is that of a game that ended 24 years earlier.
- **Six plays win a better medal and four a worse.** The four are lost to the shareholders: *Dutchlantis* with all three seeds and *East of Mississippi* with seed 7. That is the engine's change and not the rule's.
- **Shareholders dismiss the player** in *California Island*, *New Beginnings* and *Poland* too, with all three seeds, and in *Pacific NW* with seed 7. Those were lost before, only later. In all 14 plays that end so the revenue and the price of a share had fallen for years, and in the last year the costs were more than the revenue. The warning comes a year ahead. A version in which the player had the company buy back
  shares when warned came out the same in every figure: in the four plays that were looked at a company that far down had next to nothing to spare. The rule was taken out again.
- **The rule moves** *Louisiana*, *Russia*, *South East USA* and *East Coast, USA*, by up to two years and either way, *British Isles* by a year with seed 7, and doubles the book value of *Germany* with seeds 8 and 9 at the same silver. *Eastern China* with seed 9 buys a
  neighbour for $1.7M in 1956 and wins three years later, $273M in debt. Why it fares so much worse was not traced.
- What it pays: *East Coast, USA* with seed 7 buys the Atlantic & Southern for $3.8M in 1831, *Germany* with seed 8 six neighbours for $1M to $1.8M each in 1879 and 1880, and *Louisiana* one of $7.3M.
- **What moves without the rule** but for the dismissals is small: *Mississippi Valley*, *Ireland*, *Coast to Coast*, *Texas Tea* and *Orient Express*, among others. The others' dealing in shares is the likely reason; it was not traced.
- Medals with seed 7: 18 gold, 1 silver and 1 bronze of 32, and 12 lost. Before: 16 gold, 3 silver, 3 bronze and 10 lost.

All years are in [scenario-plays-mergers-v1.csv](scenario-plays-mergers-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7,8,9 --csv
```

## Rivals build

**This was the current section until #433.** 2026-12-24 · [#431](https://github.com/diegoami/rt3engine/issues/431). Chairmen found companies, and all companies lay lines ([rivals-building-v1.md](rivals-building-v1.md)). They take goods, passengers and mail from the towns the player would
serve, and their track is in the way. **The player's rules are as they were**: it knows nothing of the others but whose track it may not join, and it was not changed after a play.

All 32 offered scenarios were played with seeds 7, 8 and 9. **Twelve came out to the dollar as before**: nobody else comes on eleven of them, and the other company of *Japan Trembles* builds nothing. The other 20:

| Scenario | Seed 7 | Seed 8 | Seed 9 |
| --- | --- | --- | --- |
| *Britain* | silver 1865<br>$170.4M to $165.3M | silver 1865<br>$217.3M to $162.7M | silver 1865<br>$201.0M to $183.4M |
| *British Isles* | gold 1845, now gold 1846<br>$52.3M to $53.1M | gold 1843<br>$63.8M to $49.9M | gold 1844<br>$48.2M to $48.7M |
| *Chicago to New York* | silver 1930, now **gold 1930**<br>$162.2M to $111.7M | gold 1924, now **silver 1930**<br>$100.4M to $90.6M | gold 1926, now **silver 1930**<br>$99.4M to $131.2M |
| *Coast to Coast* | gold 1904<br>$59.7M to $50.3M | gold 1903<br>$56.6M to $54.5M | gold 1904, now gold 1903<br>$61.6M to $54.5M |
| *East Coast, USA* | gold 1839<br>$57.8M to $56.6M | gold 1839<br>$65.2M to $64.0M | gold 1839<br>$59.6M to $59.6M |
| *East of Mississippi* | silver 2015, now **bronze 2015**<br>$101.7M to $6.0M | silver 2015<br>$153.8M to $61.6M | silver 2015<br>$87.9M to $140.4M |
| *Eastern China* | gold 1976, now **lost 1984**<br>$47.7M to -$272.2M | bronze 1983, now **lost 1984**<br>-$179.6M to -$366.5M | gold 1976, now gold 1978<br>-$39.3M to -$17.6M |
| *Germantown* | silver 1880<br>$152.0M to $158.5M | silver 1880<br>$157.6M to $138.6M | silver 1880<br>$202.1M to $184.9M |
| *Germany* | gold 1900, now gold 1899<br>$375.8M to $315.4M | gold 1886, now **silver 1902**<br>$65.9M to $542.1M | gold 1900, now **silver 1902**<br>$476.7M to $541.8M |
| *Ireland* | gold 1890<br>$121.9M to $159.5M | gold 1890<br>$184.8M to $123.9M | gold 1890<br>$139.4M to $125.4M |
| *Louisiana* | gold 1892, now gold 1894<br>$90.3M to $83.4M | gold 1892, now gold 1894<br>$95.3M to $90.2M | gold 1891, now gold 1900<br>$83.0M to $63.6M |
| *Mississippi Valley* | gold 1916, now **lost 1926**<br>$34.9M to $3.8M | gold 1915, now gold 1914<br>$59.0M to $49.0M | gold 1916, now **bronze 1925**<br>$49.8M to $23.0M |
| *New Beginnings* | lost 2022<br>$4.7M to $1.8M | lost 2022<br>$5.7M to $3.1M | lost 2022<br>$2.2M to $5.1M |
| *Orient Express* | lost 1914<br>$1.8M to $3.2M | lost 1914<br>$18.6M to $6.4M | lost 1914<br>$26.7M to $18.4M |
| *Poland* | lost 2019<br>-$10.0M to -$8.2M | lost 2019<br>-$13.2M to -$12.1M | lost 2019<br>-$10.0M to -$10.9M |
| *Russia* | gold 1873, now gold 1874<br>$132.9M to $97.7M | gold 1875<br>$145.8M to $124.9M | gold 1876, now gold 1874<br>$122.4M to $100.2M |
| *South East USA* | gold 1843, now gold 1842<br>$48.8M to $45.5M | gold 1842, now gold 1844<br>$39.5M to $47.9M | gold 1842<br>$40.4M to $42.8M |
| *Tex-Mex* | bronze 2018<br>$24.0M to $35.6M | bronze 2018<br>$51.5M to $35.9M | bronze 2018<br>$20.4M to $20.2M |
| *Texas Tea* | lost 1919<br>$35.5M to $28.6M | gold 1916, now **lost 1919**<br>$61.3M to $49.8M | lost 1919<br>$29.4M to $36.3M |
| *Third Republic* | silver 1896, now **gold 1882**<br>$166.5M to $50.3M | silver 1896, now **gold 1879**<br>$197.4M to $45.8M | silver 1896, now **gold 1881**<br>$203.3M to $50.1M |

- **Four of the 60 plays win a better medal and ten a worse.** Better: *Third Republic* with all three seeds, and *Chicago to New York* with seed 7.
- ***Third Republic* wins the gold that could not be judged before**, with all three seeds: it asks for the highest fortune of all players, which the player's is as soon as the company is worth $25M.
- ***Britain* and *Germantown* stay at silver.** Their gold asks for no other company left, and nobody can buy one.
- **Why the rest is mostly worse:** the goods are shared. *Mississippi Valley* has room for seven others. With seed 7 the player had borrowed $9.5M by 1907 for 24 stations whose trains then brought $3.4M a year where they had brought $4.3M; interest and upkeep took it all until the company sank. In
  *Eastern China* it lives through the slump of 1960 with 80 stations and half the loads it had before, and never recovers: the same slow decline into debt that [seed 8 had before](#second-tracks-and-a-maps-limit-to-track). *Texas Tea* with seed 8 ends 1918 with $11.7M of the $15M in cash it needs, as with the other seeds.
- A railway of others is no loss for every play: *Chicago to New York* wins gold with seed 7 where it won silver, and silver with the other two where it won gold. Why was not traced, nor for *Germany* and *East of Mississippi*.
- Medals with seed 7: 16 gold, 3 silver and 3 bronze of 32, and 10 lost. Before: 16 gold, 6 silver, 2 bronze and 8 lost.

A play took 5 to 117 s, four at a time.
All years are in [scenario-plays-rivals-building-v1.csv](scenario-plays-rivals-building-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7,8,9 --csv
```

## Other companies do business

**This was the current section until #431.** 2026-12-24 · [#429](https://github.com/diegoami/rt3engine/issues/429). The companies a map starts with run their trains and take goods from the places they serve
([rivals-v1.md](rivals-v1.md)). The player's rules are as they were: it knows nothing of the others.

All 32 offered scenarios were played with seed 7. **Thirty came out to the dollar as before.** The two where another company has a railway moved, and were played with seeds 8 and 9 too.
*Chicago to New York* and *British Isles*, where others have money alone, were also played with seeds 8 and 9 and did not move. The other 28 have no other company in business and were not played again with those seeds.

| Scenario | Seed 7 | Seed 8 | Seed 9 |
| --- | --- | --- | --- |
| *East Coast, USA* | gold November 1838, now **March 1839**<br>$59.7M to $57.8M | gold February 1839, now **April 1839**<br>$63.7M to $65.2M | gold December 1838, now **February 1839**<br>$62.4M to $59.6M |
| *Japan Trembles* | lost 1986<br>$22.9M to $28.7M | lost 1986<br>$13.4M to $16.3M | lost 1986<br>$17.9M to $25.4M |

No medal changed. The gold of *East Coast, USA* comes two to four months later. *Japan Trembles* leaves the player more because of a fault that is gone: the map's
first event is for company number 2, the player's there, and the engine took the player's for number 1. So the player went without what the event gives: 300 pieces of track that may be laid instead of 50, half the
upkeep of track, and a better credit rating. The three losses in *Second tracks, and a map's limit to track* below are of the game with that fault. The map is lost without it too.
All years are in [scenario-plays-rivals-v1.csv](scenario-plays-rivals-v1.csv).

## Second tracks, and a map's limit to track

2026-12-24 · [#427](https://github.com/diegoami/rt3engine/issues/427). Current for every scenario but the two above. Two things changed
([building-structures-v1.md](building-structures-v1.md)): three maps limit how much track may be laid, and the game now keeps to it; and the player lays second tracks. All 32 scenarios
that are offered were played with seeds 7, 8 and 9, by this version and by the one before.

**The rules**, the same for all maps:

- **A second track** (`player/double.rs`): each month it notes where trains wait for another. Twice a year it adds up the last twelve months for each line between two junctions, at what a train brings on the mean. The line that
  gains most for its price gets a second track, where that is at least 12 % of the price a year after its upkeep, as a new line should bring, and twice the price in the years that are left.
- **Where the map limits track** it lays no second one, and tries no line that there is too little left for. When too little is left for the next stretch of the line the goal asks for, it keeps what comes until there is enough for all of it.

**What was tried.** On the three limited maps four versions were played. One kept track for the goal's line only once there was money for it too, with no second tracks: *Italy* won gold twice, and the rest came out as below. The same with second tracks, played with seed 7 alone: *Italy* won gold,
*Central Pacific* was lost. One kept track for that line from the first day: *Italy* won one gold, all three plays of *Central Pacific* were lost, and two of *Japan Trembles* won. The rule above is not the best of them; it was not chosen by its results. The rule for second tracks was written once and not changed. The player builds on wood alone, and no tunnel and no overpass.

### The three maps with a limit

First the version before, then this one, and the book value of each. **Seven of nine plays end worse, and none better.** Before, the player laid more track than these maps allow, so the older results were too good.

| Scenario | Seed 7 | Seed 8 | Seed 9 |
| --- | --- | --- | --- |
| *Italy* | silver 1970<br>$28.8M to $19.5M | gold 1967, now **silver 1970**<br>$29.8M to $28.9M | gold 1970, now **silver 1970**<br>$30.0M to $24.7M |
| *Central Pacific* | gold 1865, now **gold 1875**<br>$25.5M to $47.7M | gold 1866, now **silver 1875**<br>$19.5M to $39.4M | gold 1866, now **silver 1875**<br>$29.1M to $57.3M |
| *Japan Trembles* | gold 1984, now **lost 1986**<br>$28.6M to $22.9M | silver 1985, now **lost 1986**<br>$17.8M to $13.4M | silver 1985, now **lost 1986**<br>$19.4M to $17.9M |

### All others

| Scenario | Seed 7 | Seed 8 | Seed 9 |
| --- | --- | --- | --- |
| *Eastern Canada* | gold 1897<br>$24.2M to $22.0M | gold 1896, now **gold 1897**<br>$23.6M to $24.4M | gold 1896<br>$22.3M to $19.7M |
| *Rhodes Unfinished* | gold 1924, now **gold 1922**<br>$34.8M to $35.2M | silver 1928<br>$28.3M to $24.4M | lost 1933<br>$9.7M to $10.6M |
| *Louisiana* | gold 1892<br>$95.0M to $90.3M | gold 1891, now **gold 1892**<br>$94.6M to $95.3M | gold 1892, now **gold 1891**<br>$92.1M to $83.0M |
| *Crossing the Alps* | gold 1908, now **gold 1909**<br>$115.7M to $107.0M | silver 1910<br>$103.1M to $86.1M | silver 1910<br>$45.8M to $51.5M |
| *Eastern China* | gold 1978, now **gold 1976**<br>$7.2M to $47.7M | bronze 1983<br>-$389.0M to -$179.6M | gold 1980, now **gold 1976**<br>-$137.6M to -$39.3M |
| *Ireland* | gold 1890<br>$125.4M to $121.9M | gold 1890<br>$146.7M to $184.8M | gold 1890<br>$139.9M to $139.4M |
| *Argentina Opens Up* | gold 1895, now **gold 1898**<br>$69.0M to $66.8M | gold 1899<br>$61.9M to $62.5M | gold 1898, now **gold 1902**<br>$61.0M to $51.0M |
| *Spanish Mainline* | gold 1893<br>$28.2M to $40.2M | gold 1892, now **gold 1893**<br>$33.4M to $42.2M | lost 1902<br>$8.5M to $4.5M |
| *Dutchlantis* | bronze 2050<br>$3.6M to $2.6M | bronze 2050<br>$0.2M | bronze 2050<br>-$3.6M |
| *Coast to Coast* | gold 1905, now **gold 1904**<br>$70.6M to $59.7M | gold 1903<br>$58.6M to $56.6M | gold 1903, now **gold 1904**<br>$55.9M to $61.6M |
| *Chicago to New York* | silver 1930<br>$141.2M to $162.2M | gold 1921, now **gold 1924**<br>$75.2M to $100.4M | gold 1927, now **gold 1926**<br>$123.6M to $99.4M |
| *East Coast, USA* | gold 1839, now **gold 1838**<br>$62.5M to $59.7M | gold 1840, now **gold 1839**<br>$65.9M to $63.7M | gold 1839, now **gold 1838**<br>$63.7M to $62.4M |
| *Pacific NW* | lost 1956<br>$12.4M to $8.5M | lost 1956<br>$8.0M to $20.1M | lost 1956<br>$29.8M to $9.9M |
| *South East USA* | gold 1843<br>$49.7M to $48.8M | gold 1841, now **gold 1842**<br>$36.8M to $39.5M | gold 1844, now **gold 1842**<br>$54.1M to $40.4M |
| *Russia* | gold 1877, now **gold 1873**<br>$120.5M to $132.9M | gold 1873, now **gold 1875**<br>$129.4M to $145.8M | gold 1876<br>$144.8M to $122.4M |
| *Germany* | silver 1902, now **gold 1900**<br>$740.4M to $375.8M | silver 1902, now **gold 1886**<br>$668.0M to $65.9M | gold 1886, now **gold 1900**<br>$60.8M to $476.7M |
| *East of Mississippi* | silver 2015<br>$121.8M to $101.7M | silver 2015<br>$147.6M to $153.8M | lost 2016, now **silver 2015**<br>$3.9M to $87.9M |
| *Orient Express* | lost 1914<br>$2.1M to $1.8M | lost 1914<br>$19.0M to $18.6M | bronze 1913, now **lost 1914**<br>$35.1M to $26.7M |
| *Tex-Mex* | bronze 2018<br>$21.9M to $24.0M | bronze 2018<br>$46.5M to $51.5M | bronze 2018<br>$25.8M to $20.4M |
| *Germantown* | silver 1880<br>$142.1M to $152.0M | silver 1880<br>$168.3M to $157.6M | silver 1880<br>$218.9M to $202.1M |
| *South East Australia* | lost 1976<br>$1.2M | lost 1976<br>$3.8M | bronze 1975<br>$5.0M to $5.0M |
| *Texas Tea* | lost 1919<br>$41.5M to $35.5M | gold 1918, now **gold 1916**<br>$56.3M to $61.3M | lost 1919<br>$34.2M to $29.4M |
| *Third Republic* | silver 1896<br>$158.7M to $166.5M | silver 1896<br>$176.9M to $197.4M | silver 1896<br>$169.1M to $203.3M |
| *Britain* | silver 1865<br>$166.1M to $170.4M | silver 1865<br>$162.8M to $217.3M | silver 1865<br>$175.1M to $201.0M |
| *British Isles* | gold 1844, now **gold 1845**<br>$52.2M to $52.3M | gold 1843<br>$51.8M to $63.8M | gold 1845, now **gold 1844**<br>$54.8M to $48.2M |
| *Mississippi Valley* | gold 1915, now **gold 1916**<br>$39.3M to $34.9M | gold 1914, now **gold 1915**<br>$57.8M to $59.0M | gold 1915, now **gold 1916**<br>$50.1M to $49.8M |
| *California Island* | lost 2081<br>-$12.1M | lost 2081<br>-$10.1M | lost 2081<br>-$23.4M |
| *New Beginnings* | lost 2022<br>$3.6M to $4.7M | lost 2022<br>$3.3M to $5.7M | lost 2022<br>$11.1M to $2.2M |
| *Poland* | lost 2019<br>-$10.0M | lost 2019<br>-$13.2M | lost 2019<br>-$10.0M |

- **Second tracks are no clear gain.** Of these 87 plays three win a better medal (*Germany* twice, *East of Mississippi*) and one a worse (*Orient Express*). Of those that win gold both times 16 win it sooner and 19 later; 37 end with a higher book value and 40 with a lower.
  Ten are the same in every figure.
- What a waiting train loses is guessed at what a train brings on the mean, and the money is then not there for a line to a new town or for industry: in *Eastern Canada*, seed 7, nine second tracks are laid, and two works are owned at the end where there were seven.
- Medals with seed 7: 16 gold, 6 silver and 2 bronze of 32, and 8 lost. Before: 16 gold, 7 silver, 2 bronze and 7 lost.

All years are in [scenario-plays-structures-v1.csv](scenario-plays-structures-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7,8,9 --csv
```

## Idle track is given up

2026-12-24 · [#425](https://github.com/diegoami/rt3engine/issues/425). **This was the current section for the four maps below until #427.** Track and stations can be taken down
([taking-down-v1.md](taking-down-v1.md)), and the player gives up what it took over and does not use. With seed 7 the other 28 scenarios that are offered came out as before in every figure of every year, and *East Coast, USA* and *Dutchlantis* with seeds 8 and 9 too.

**The rule**, one for all maps (`player/idle.rs`): what no train uses now, nor used at a quarter's end three to six months ago, goes where the upkeep it saves is at least 12 % of its price a year, as a new line should bring, and twice
the price in the years that are left; not what a train needs or what the goal counts; and a quarter's upkeep stays in hand. What the player built itself it keeps.
**It was changed twice after plays of *Poland* alone:** it looked once a quarter at first, and then asked for twice the price in ten years. *Poland* was lost each time. The other maps were played with the rule as it is, once.

| Scenario | Seed | Before (#420) | **Now** | Book value | Miles of track | Trains at the end |
| --- | ---: | --- | --- | ---: | ---: | ---: |
| *Japan Trembles* | 7 | bronze, 1985 | **gold**, 1984 | $9.4M, now $28.6M | 1,291, now 1,419 | 30, now 74 |
| | 8 | silver, 1985 | **silver**, 1985 | $25.0M, now $17.8M | 1,542, now 1,224 | 74, now 62 |
| | 9 | bronze, 1985 | **silver**, 1985 | $17.1M, now $19.4M | 1,229, now 1,223 | 41, now 45 |
| *Poland* | 7 | lost, 2019 | **lost**, 2019 | -$13.5M, now -$10.0M | 1,141, now 772 | 0 |
| | 8 | lost, 2019 | **lost**, 2019 | -$16.0M, now -$13.2M | 1,135, now 835 | 0 |
| | 9 | lost, 2019 | **lost**, 2019 | -$12.5M, now -$10.0M | 1,061, now 892 | 0 |
| *Eastern Canada* | 7 | gold, October 1896 | **gold**, January 1897 | $22.6M, now $24.2M | 2,655, now 2,435 | 62, now 61 |
| | 8 | gold, December 1896 | **gold**, December 1896 | $21.1M, now $23.6M | 2,102, now 2,195 | 60, now 61 |
| | 9 | gold, April 1896 | **gold**, September 1896 | $16.9M, now $22.3M | 2,097, now 2,579 | 62 |
| *Rhodes Unfinished* | 7 | bronze, 1932 | **gold**, 1924 | $17.6M, now $34.8M | 2,667, now 3,673 | 11, now 60 |
| | 8 | lost, 1933 | **silver**, 1928 | $4.6M, now $28.3M | 264, now 3,447 | 1, now 57 |
| | 9 | lost, 1933 | **lost**, 1933 | $13.1M, now $9.7M | 2,178, now 2,017 | 10, now 9 |

- ***Poland* is still lost with every seed.** In the first year the player takes down 552 pieces, 276 of the 833 miles, for $276K, which saves $82K a year. That slows the fall and does not stop it: the railway still costs more than its few
  trains bring, the company is overdrawn by 1995 or 1996, and from then on there is no cash to take anything down with. The medal asks for $20M of the player's own.
- ***Japan Trembles* and *Rhodes Unfinished* do better on the whole, and not by what is saved alone.** The first year's choices differ, and all that follows does. A medal that comes or goes with a seed is
  no promise either way: with seed 9 *Rhodes Unfinished* is lost with less than before.
- *Eastern Canada* loses three and five months with two seeds. Its railway is 18 miles.

All years are in [scenario-plays-takedown-v1.csv](scenario-plays-takedown-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- "Japan Trembles" Poland "Eastern Canada" "Rhodes Unfinished" "East Coast, USA" Dutchlantis \
  --seed 7,8,9 --csv
```

## The railway a map starts with

2026-12-23 · [#420](https://github.com/diegoami/rt3engine/issues/420). **This was the current section until #425**, and still is for *East Coast, USA* and *Dutchlantis*: the games the launcher starts now, with `boot.standing` 1. What stands and how it is taken over is in
[standing-railways-v1.md](standing-railways-v1.md). For all other scenarios the section below is still the present state: five played again with
seed 7 (*Italy*, *Ireland*, *Texas Tea*, *Germantown*, *Britain*) came out the same in every figure of every year.

**The player** takes over the stations and trains and treats them by the rules it had: it keeps the trains that earn, sends elsewhere or gives up those that do not, renews old
locomotives and builds on. It buys electric locomotives only for lines with a wire. These rules were written before the plays, and nothing was changed after them.

| Scenario | Seed | Before | **Now** | Book value | Miles of track | Trains at the end |
| --- | ---: | --- | --- | ---: | ---: | ---: |
| *Japan Trembles* | 7 | bronze, 1985, -$5.0M | **bronze**, 1985 | $9.4M | 1,291 | 30 |
| | 8 | lost, 1986, -$10.0M | **silver**, 1985 | $25.0M | 1,542 | 74 |
| | 9 | lost, 1986, $1.0M | **bronze**, 1985 | $17.1M | 1,229 | 41 |
| *Poland* | 7 | lost, 2019, -$1.5M | **lost**, 2019 | -$13.5M | 1,141 | 0 |
| | 8 | lost, 2019, -$1.6M | **lost**, 2019 | -$16.0M | 1,135 | 0 |
| | 9 | lost, 2019, -$3.5M | **lost**, 2019 | -$12.5M | 1,061 | 0 |
| *Eastern Canada* | 7 | gold, 1898, $34.5M | **gold**, 1896 | $22.6M | 2,655 | 62 |
| | 8 | gold, 1896, $20.6M | **gold**, 1896 | $21.1M | 2,102 | 60 |
| | 9 | gold, 1896, $16.5M | **gold**, 1896 | $16.9M | 2,097 | 62 |
| *Rhodes Unfinished* | 7 | gold, 1927, $34.9M | **bronze**, 1932 | $17.6M | 2,667 | 11 |
| | 8 | lost, 1933, $1.2M | **lost**, 1933 | $4.6M | 264 | 1 |
| | 9 | lost, 1933, $12.9M | **lost**, 1933 | $13.1M | 2,178 | 10 |
| *East Coast, USA* | 7 | gold, 1840, $63.3M | **gold**, 1839 | $62.5M | 1,567 | 60 |
| | 8 | gold, 1839, $65.9M | **gold**, 1840 | $65.9M | 1,599 | 60 |
| | 9 | gold, 1839, $65.6M | **gold**, 1839 | $63.7M | 1,704 | 60 |
| *Dutchlantis* | 7 | silver, 2050, $8.4M | **bronze**, 2050 | $3.6M | 584 | 0 |
| | 8 | bronze, 2050, $1.5M | **bronze**, 2050 | $0.2M | 754 | 0 |
| | 9 | bronze, 2050, -$3.6M | **bronze**, 2050 | -$3.6M | 416 | 0 |

- ***Japan Trembles* wins a medal with all three seeds**, one of them silver, where it won one of three. Two of the three towns to join are joined on the first day. The goal's railway across the mountains can be paid now.
- ***Poland* is still lost, and by more.** Its railway loses money from the start: left alone, it brings $0.33M in the first year and costs $0.94M. The player gives up one train after another that loses money, until none is left in 2000, and then
  pays for track that nothing in this version can give up. The medal asks for $20M of the player's own.
- ***Rhodes Unfinished* is worse with seed 7**: other choices in the first year, and then the slow decline that the section below describes. With seeds 8 and 9 it was lost before too. So what looked like a sure gold was not one.
- *Dutchlantis* and *East Coast, USA* have only other companies' track in the way. The lines go elsewhere and all that follows differs.

*War Effort* is not offered: [what it still lacks](standing-railways-v1.md#what-war-effort-still-lacks). All years are in [scenario-plays-standing-v1.csv](scenario-plays-standing-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- "Japan Trembles" Poland "Eastern Canada" "Rhodes Unfinished" "East Coast, USA" Dutchlantis \
  --seed 7,8,9 --csv
```

## Pull, slopes, breakdowns and fuel

2026-12-23 · [#413](https://github.com/diegoami/rt3engine/issues/413). **This is the current section for every map where nothing stands at the start**: games with
`boot.pull` 1. How trains move and what they cost is in [train-movement-v1.md](train-movement-v1.md). Goods, prices and the maps' rules are as they were in the section below.

**The railways are quicker and dearer.** Mean speeds since the founding are 10 to 42 mph where they were 9 to 17, by the year and the ground, and up to twice as much is hauled in a year. A train
stands two to four weeks at a stop where it stood five days, burns fuel, costs more to keep each year and breaks down.

**The player changed**, for all scenarios alike.

- **It weighs each locomotive with 4, 6 and 8 cars** on the line it is for: how long a round trip takes over the slopes between the two towns, with the time at the stops, its fuel, and its upkeep as
  a mean of ten years. So it takes the gentler of two lines where that pays.
- **It buys a new locomotive in place of one of eight years and more** where what that saves and brings pays a seventh of its price a year.
- **A train that crashed is out of its books.**

These were written before any play. Three more were written after a first round, in which railways that had stopped growing sank into debt for decades (*Eastern China* was $167M below nothing in the end), and are
rules of a sensible person:

- **A train is judged by what it leaves**, not by what it brings; one that leaves less than nothing after it was already sent elsewhere is given up.
- **It believes its plans as far as they came true**: its trains bring less than hoped as more of them fetch the same goods.
- **It declares bankruptcy** where the company is overdrawn, last year was a loss and the game lets it.

Nothing was changed for a single scenario, and nothing after the plays below.

**24 of 31 end with a medal** with seed 7, where 28 did: gold in fifteen, silver in seven, bronze in two. Seven are lost.

- **Better:** *Germany* and *Britain* win silver, which asks for a speed; *Germany* gold with seed 9. ***East of Mississippi* is new**: silver with seeds 7 and 8. *Central Pacific* has its gold five years sooner, *Argentina Opens Up* three.
- **Worse:** *Texas Tea*, *Orient Express*, *California Island* and *New Beginnings* are lost, and *Italy* and *Dutchlantis* win silver in place of gold. In all of them the railway earns well for some ten years and
  then less and less, while its trains cost more: the company's worth falls after that. *Texas Tea* and *Italy* win gold with other seeds.

| Scenario | Before, mph | **Now** | Book value | Miles of track | mph, all years | Seeds 8 and 9 |
| --- | --- | --- | ---: | ---: | ---: | --- |
| *Eastern Canada* | gold, 1896, 9.9 | **gold**, 1898 | $34.5M | 3,081 | 25.8 |  |
| *Italy* | gold, 1962, 11.8 | **silver**, 1970 | $28.8M | 1,552 | 23.0 | 8: gold, 1967, $29.8M; 9: gold, 1970, $30.0M |
| *Rhodes Unfinished* | gold, 1920, 12.1 | **gold**, 1927 | $34.9M | 3,644 | 15.4 |  |
| *Louisiana* | gold, 1893, 13.8 | **gold**, 1892 | $95.0M | 5,111 | 21.7 |  |
| *Crossing the Alps* | gold, 1908, 10.8 | **gold**, 1908 | $115.7M | 1,175 | 15.7 |  |
| *Eastern China* | gold, 1975, 16.5 | **gold**, 1978 | $7.2M | 5,807 | 22.9 |  |
| *Ireland* | gold, 1890, 10.6 | **gold**, 1890 | $125.4M | 2,239 | 14.5 |  |
| *Argentina Opens Up* | gold, 1898, 11.9 | **gold**, 1895 | $69.0M | 5,542 | 20.5 |  |
| *Spanish Mainline* | gold, 1890, 10.0 | **gold**, 1893 | $28.2M | 2,461 | 14.4 |  |
| *Dutchlantis* | gold, 2043, 12.6 | **silver**, 2050 | $8.4M | 1,619 | 40.1 | 8: bronze, 2050, $1.5M; 9: bronze, 2050, -$3.6M |
| *Coast to Coast* | gold, 1905, 11.9 | **gold**, 1905 | $70.6M | 7,095 | 20.4 |  |
| *Chicago to New York* | silver, 1930, 14.2 | **silver**, 1930 | $141.2M | 5,708 | 19.2 |  |
| *East Coast, USA* | gold, 1839, 11.7 | **gold**, 1840 | $63.3M | 1,582 | 9.6 |  |
| *Japan Trembles* | bronze, 1985, 10.2 | **bronze**, 1985 | -$5.0M | 298 | 25.0 | 8: lost, 1986, -$10.0M; 9: lost, 1986, $1.0M |
| *Pacific NW* | lost, 1956, 12.0 | **lost**, 1956 | $12.4M | 1,463 | 18.8 |  |
| *Central Pacific* | gold, 1870, 13.4 | **gold**, 1865 | $25.5M | 2,003 | 12.9 |  |
| *South East USA* | gold, 1844, 14.1 | **gold**, 1843 | $49.7M | 5,117 | 12.2 |  |
| *Russia* | gold, 1874, 13.9 | **gold**, 1877 | $120.5M | 7,313 | 17.7 |  |
| *Germany* | bronze, 1902, 11.3 | **silver**, 1902 | $740.4M | 5,300 | 19.7 | 8: silver, 1902, $668.0M; 9: gold, 1886, $60.8M |
| *Orient Express* | bronze, 1913, 10.7 | **lost**, 1914 | $2.1M | 378 | 20.6 | 8: lost, 1914, $19.0M; 9: bronze, 1913, $35.1M |
| *Tex-Mex* | bronze, 2018, 12.3 | **bronze**, 2018 | $21.9M | 996 | 34.8 | 8: bronze, 2018, $46.5M; 9: bronze, 2018, $25.8M |
| *Germantown* | silver, 1880, 13.9 | **silver**, 1880 | $142.1M | 5,914 | 18.1 |  |
| *South East Australia* | lost, 1976, 8.7 | **lost**, 1976 | $1.2M | 269 | 26.1 | 8: lost, 1976, $3.8M; 9: bronze, 1975, $5.0M |
| *Texas Tea* | gold, 1915, 14.2 | **lost**, 1919 | $41.5M | 5,126 | 19.4 | 8: gold, 1918, $56.3M; 9: lost, 1919, $34.2M |
| *Third Republic* | silver, 1896, 11.2 | **silver**, 1896 | $158.7M | 3,113 | 19.8 |  |
| *Britain* | bronze, 1865, 11.9 | **silver**, 1865 | $166.1M | 2,716 | 14.4 | 8: silver, 1865, $162.8M; 9: silver, 1865, $175.1M |
| *British Isles* | gold, 1845, 11.8 | **gold**, 1844 | $52.2M | 2,525 | 10.7 |  |
| *Mississippi Valley* | gold, 1915, 12.4 | **gold**, 1915 | $39.3M | 5,542 | 20.4 |  |
| *California Island* | bronze, 2080, 12.8 | **lost**, 2081 | -$12.1M | 182 | 41.6 | 8: lost, 2081, -$10.1M; 9: lost, 2081, -$23.4M |
| *New Beginnings* | bronze, 2021, 11.2 | **lost**, 2022 | $3.6M | 925 | 32.4 | 8: lost, 2022, $3.3M; 9: lost, 2022, $11.1M |
| *Poland* | lost, 2019, 9.4 | **lost**, 2019 | -$1.5M | 146 | 31.5 | 8: lost, 2019, -$1.6M; 9: lost, 2019, -$3.5M |
| *East of Mississippi* | not offered | **silver**, 2015 | $121.8M | 7,187 | 33.9 | 8: silver, 2015, $147.6M; 9: lost, 2016, $3.9M |

All years are in [scenario-plays-pull-v1.csv](scenario-plays-pull-v1.csv).

**Out of the script's reach, and why**

| Scenario | Not reached | Why |
| --- | --- | --- |
| *Pacific NW* | every medal | **Goods**, as before |
| *South East Australia* | every medal with seeds 7 and 8 | **Slow start**, as before: no bonds, no new shares. Six trains at the end, and no money for more |
| *Japan Trembles*, *Poland* | silver and gold; every medal | **The railway of the map's company is not there**, as before |
| *Orient Express*, *New Beginnings*, *California Island* | every medal with seed 7 | **What a railway costs that has stopped growing.** They ask for the player's own worth, and towns joined at the last: $0.3M of $15M, $0.3M of $25M, 4 of 16 towns |
| *Texas Tea* | every medal with seeds 7 and 9 | Cash: $5.5M of $15M as 1918 ends |
| *Tex-Mex* | silver and gold | $4.2M of $25M of the player's own, and 33 of 50 mph for passengers and mail |
| *Dutchlantis* | gold | Uranium, none of 10 loads |
| *State of Germany* | every medal, so it is **not offered** | The player chooses one of three companies the map has, as before |

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- Italy Dutchlantis "Texas Tea" "Orient Express" "California Island" "New Beginnings" \
  Britain Germany Tex-Mex Poland "South East Australia" "Japan Trembles" --seed 8,9 --csv
```

## Speeds, miles of track and joined territories

2026-12-23 · [#411](https://github.com/diegoami/rt3engine/issues/411). This was the current section until #413: the games the launcher started then, with
`boot.rules` 9 and no `boot.pull`. What the rules count is in [speeds-and-lines-v1.md](speeds-and-lines-v1.md). Nothing else of the games changed: goods, trains and money are as they were in the
section below.

**The player changed**, for all scenarios alike. Why it lost *South East Australia*, *Japan Trembles* and the three that were not offered was looked into. Two
faults of the script were found and mended:

- **It took a gift for the price of track.** It counted what a line cost by the cash before and after. *California Island* pays $1,000,000 for the first
  line and opens the rest of the island. So track seemed to cost less than nothing, every plan was too cheap, and no line was ever laid again in thirty years. Now it
  reads the books.
- **It did not hear that a country was opened.** It looked round again only after a year without building. Now it does when its rights change.

And rules that a sensible person keeps:

- **A line for the goal** may cost half again what it was thought to, and half of what is there, until nine years before the date. Else it looks for a way
  round. (*Japan Trembles*: it put $2.8M of $3.3M into one line over the mountains in the first month.)
- **It saves for the goal's cargo.** Where the best line for it is dearer than what is there, no industry is bought and no dividend paid until it can be. (*South East Australia*:
  it bought farms for 24 years and never had the money for a line to the wool.)
- **It borrows**, after the first year, only while the last year's profit before interest is twice the interest on all bonds with the new one.
- **Where miles of track are counted** it lays them once they can be paid three times over: to towns without a line, and then into open country.

The first three and the borrowing were written from those causes before any play with them, and kept as first written; the miles after a play that
ended 84 short of 5,000, and that a shorter line is tried where a long one has no room after one that ended 264 short.
**One rule was tried and given up:** no dividend while any line waits for money. It brought *Texas Tea*'s gold five years sooner and *Mississippi Valley*'s five years later, and
lost *Poland* with seed 8.

**28 of 31 end with a medal** with seed 7: gold in eighteen, silver in three, bronze in seven. Three are lost. No medal is lower than before.

- *Japan Trembles* wins bronze with seed 7, and is lost with 8 and 9.
- *South East USA* wins the gold that could not be judged before, with all three seeds.
- *California Island*, *New Beginnings* and *Poland* are new. They win a medal with one, two and one of the three seeds, *Poland* not with seed 7.
- *Germany*, *Orient Express* and *Tex-Mex* now play for the gold that asks for a speed too, and miss it. That is why the last two have smaller railways than before.

| Scenario | Before | **Now** | Book value | Miles of track | mph, all years | Seeds 8 and 9 |
| --- | --- | --- | ---: | ---: | ---: | --- |
| *Eastern Canada* | gold, 1896, $14.2M | **gold**, 1896 | $14.2M | 2,488 | 9.9 |  |
| *Italy* | gold, 1962, $33.8M | **gold**, 1962 | $34.3M | 1,735 | 11.8 | 8: gold, 1962, $30.1M; 9: gold, 1959, $30.1M |
| *Rhodes Unfinished* | gold, 1920, $41.0M | **gold**, 1920 | $42.9M | 2,968 | 12.1 | 8: gold, 1922, $34.7M; 9: gold, 1923, $34.9M |
| *Louisiana* | gold, 1895, $115.5M | **gold**, 1893 | $108.6M | 5,096 | 13.8 | 8: gold, 1893, $107.1M; 9: gold, 1892, $132.9M |
| *Crossing the Alps* | gold, 1908, $126.3M | **gold**, 1908 | $125.3M | 1,434 | 10.8 | 8: silver, 1910, $139.6M; 9: gold, 1907, $130.7M |
| *Eastern China* | gold, 1973, $29.1M | **gold**, 1975 | $26.5M | 5,308 | 16.5 | 8: gold, 1973, $28.2M; 9: gold, 1972, $25.0M |
| *Ireland* | gold, 1890, $164.1M | **gold**, 1890 | $164.1M | 2,188 | 10.6 |  |
| *Argentina Opens Up* | gold, 1897, $65.5M | **gold**, 1898 | $65.4M | 5,538 | 11.9 | 8: gold, 1902, $93.2M; 9: gold, 1901, $99.9M |
| *Spanish Mainline* | gold, 1890, $52.5M | **gold**, 1890 | $52.5M | 2,560 | 10.0 |  |
| *Dutchlantis* | gold, 2043, $66.9M | **gold**, 2043 | $66.9M | 3,446 | 12.6 |  |
| *Coast to Coast* | gold, 1908, $62.9M | **gold**, 1905 | $67.3M | 7,071 | 11.9 | 8: gold, 1903, $73.0M; 9: gold, 1904, $74.1M |
| *Chicago to New York* | silver, 1930, $205.8M | **silver**, 1930 | $205.8M | 5,570 | 14.2 |  |
| *East Coast, USA* | gold, 1839, $69.1M | **gold**, 1839 | $69.1M | 1,600 | 11.7 |  |
| *Japan Trembles* | lost, 1986, -$8.0M | **bronze**, 1985 | $15.1M | 947 | 10.2 | 8: lost, 1986, $6.7M; 9: lost, 1986, $29.3M |
| *Pacific NW* | lost, 1956, $31.3M | **lost**, 1956 | $31.3M | 1,880 | 12.0 |  |
| *Central Pacific* | gold, 1871, $55.5M | **gold**, 1870 | $49.6M | 1,925 | 13.4 | 8: gold, 1868, $17.2M; 9: gold, 1868, $37.3M |
| *Russia* | gold, 1874, $156.3M | **gold**, 1874 | $156.3M | 7,321 | 13.9 |  |
| *Germantown* | silver, 1880, $168.5M | **silver**, 1880 | $168.5M | 5,694 | 13.9 |  |
| *South East Australia* | lost, 1976, $8.4M | **lost**, 1976 | $9.7M | 427 | 8.7 | 8: silver, 1975, $15.1M; 9: silver, 1975, $16.3M |
| *South East USA* | silver, 1850, $145.2M | **gold**, 1844 | $79.1M | 5,000 | 14.1 | 8: gold, 1845, $77.5M; 9: gold, 1843, $63.4M |
| *Texas Tea* | gold, 1915, $73.5M | **gold**, 1915 | $76.6M | 4,648 | 14.2 | 8: gold, 1914, $69.2M; 9: gold, 1916, $72.5M |
| *Third Republic* | silver, 1896, $180.1M | **silver**, 1896 | $180.1M | 3,144 | 11.2 |  |
| *Britain* | bronze, 1865, $189.6M | **bronze**, 1865 | $189.6M | 2,397 | 11.9 |  |
| *British Isles* | gold, 1845, $95.4M | **gold**, 1845 | $95.4M | 2,526 | 11.8 |  |
| *Germany* | bronze, 1902, $1008.6M | **bronze**, 1902 | $921.9M | 5,006 | 11.3 | 8: bronze, 1902, $933.9M; 9: bronze, 1902, $1018.1M |
| *Mississippi Valley* | gold, 1915, $48.3M | **gold**, 1915 | $48.3M | 5,735 | 12.4 |  |
| *Orient Express* | bronze, 1913, $129.2M | **bronze**, 1913 | $47.0M | 2,846 | 10.7 | 8: bronze, 1913, $58.4M; 9: bronze, 1913, $82.8M |
| *Tex-Mex* | bronze, 2018, $61.1M | **bronze**, 2018 | $30.5M | 994 | 12.3 | 8: bronze, 2018, $28.9M; 9: bronze, 2018, $34.1M |
| *California Island* | not offered | **bronze**, 2080 | $16.7M | 1,038 | 12.8 | 8: lost, 2081, $1.9M; 9: lost, 2081, $4.4M |
| *New Beginnings* | not offered | **bronze**, 2021 | $22.6M | 1,994 | 11.2 | 8: bronze, 2021, $25.2M; 9: lost, 2022, $21.1M |
| *Poland* | not offered | **lost**, 2019 | $1.2M | 273 | 9.4 | 8: silver, 2018, $5.3M; 9: lost, 2019, $1.6M |

All years are in [scenario-plays-speeds-v1.csv](scenario-plays-speeds-v1.csv), with columns for the miles of track and the mean speeds since the founding: of all, of
passengers, mail and troops, and of goods.

**Out of the script's reach, and why**

| Scenario | Not reached | Why |
| --- | --- | --- |
| *Pacific NW* | every medal | **Goods**, as before |
| *South East Australia* | every medal with seed 7, gold with 8 and 9 | **Slow start.** The map bars bonds and new shares. It is nearer than before: 87 of the 100 loads of wool that bronze asks for |
| *Japan Trembles* | silver and gold | Clothing: none of 25 loads. And **a part that is missing**: the map's player takes over a company with 648 miles of track, stations and trains. Our game gives its money and not its railway |
| *Poland* | every medal with seeds 7 and 9, gold with 8 | **The same part:** 833 miles, 14 stations and 3 trains are not there |
| *Germany*, *Orient Express*, *Tex-Mex*, *Britain* | silver and gold | **Speed.** *Britain* missed silver by a tenth of a mile an hour, the others by 2 to 30 ([why ours are slower](speeds-and-lines-v1.md#our-trains-are-slower)) |
| *California Island*, *New Beginnings* | silver and gold | The player's own worth, $3.2M and $7.3M of $10M |
| *East of Mississippi* | every medal, so it is **not offered** | Speed: 13 of the 20 mph that bronze asks for, with everything else met |
| *State of Germany* | every medal, so it is **not offered** | The player chooses one of three companies the map has. Ours is a fourth, without rights anywhere |
| *Chicago to New York* | gold | No automobiles, as before |

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- "Japan Trembles" "South East USA" "South East Australia" "Argentina Opens Up" \
  "Central Pacific" "Coast to Coast" "Crossing the Alps" "Eastern China" Italy Louisiana "Rhodes Unfinished" "Texas Tea" Germany "Orient Express" \
  Tex-Mex "California Island" Poland "New Beginnings" --seed 8,9 --csv
```

## Bonds, shares and the player's own money

2026-12-23 · [#403](https://github.com/diegoami/rt3engine/issues/403). This was the current section until #411: the
games the launcher started then, with `boot.money` and `boot.rules` 8. What it is and how sure is in
[money-and-shares-v1.md](money-and-shares-v1.md).

Two things make these games harder, and one easier. **Each map starts with the money of its own founding**, mostly $1,100,000
where every map had $2,720,000. **Overhead and the player's salary are charged.** And the company can borrow, where the map lets it.

The player is the one of the section below, with these rules more, the same in every scenario
(`rt3play::player`, `bank.rs`):

- **Borrow** $500,000 a month at most, where the best line or train it cannot pay for brings twice the bond's interest, with
  more than five years left.
- **Repay** the dearest bond when nothing was found to build and three times its sum is there.
- **Its own money** goes into the company's shares, with cash alone.
- **Where a medal asks for the player's own worth**: a dividend of half of last year's profit, looked at each January, and the
  company buys shares back each quarter when no line wants the money. Not in the last five years while the medal's cash is missing.

It issues no shares. One rule was tried first and given up: buying shares with all it could borrow and paying the highest
dividend. In *Texas Tea* the player was worth $15.7M at the end of 1891 and owed $2.4M at the end of 1894, after the broker sold; in
*Mississippi Valley* it ended below zero too. That is the only change made after seeing plays.

**25 of 28 end with a medal** with seed 7: gold in seventeen, silver in four, bronze in four. Three are lost, the same as before.
*Texas Tea*, *Mississippi Valley* and *British Isles* are won with gold, which could not be judged before. *Third Republic* is new.

| Scenario | Before, with book value | **Now** | Book value | The player's own worth | Owed at the end | Seeds 8 and 9, with own worth |
| --- | --- | --- | ---: | ---: | ---: | --- |
| *Eastern Canada* | gold, 1895, $16.7M | **gold**, 1896 | $14.2M | $4.6M | $1.0M |  |
| *Italy* | gold, 1955, $30.4M | **gold**, 1962 | $33.8M | $2.6M | $0.0M |  |
| *Rhodes Unfinished* | gold, 1919, $63.9M | **gold**, 1920 | $41.0M | $8.7M | $6.5M |  |
| *Louisiana* | gold, 1889, $198.6M | **gold**, 1895 | $115.5M | $7.1M | $0.0M |  |
| *Crossing the Alps* | gold, 1902, $157.4M | **gold**, 1908 | $126.3M | $11.1M | $0.0M |  |
| *Eastern China* | gold, 1973, $79.3M | **gold**, 1973 | $29.1M | $2.4M | $3.5M |  |
| *Ireland* | gold, 1890, $236.2M | **gold**, 1890 | $164.1M | $9.4M | $0.0M |  |
| *Argentina Opens Up* | gold, 1894, $88.7M | **gold**, 1897 | $65.5M | $49.6M | $1.5M |  |
| *Spanish Mainline* | gold, 1888, $62.8M | **gold**, 1890 | $52.5M | $5.3M | $2.0M |  |
| *Dutchlantis* | gold, 2043, $100.2M | **gold**, 2043 | $66.9M | $9.3M | $6.5M |  |
| *Coast to Coast* | gold, 1907, $93.1M | **gold**, 1908 | $62.9M | $7.0M | $0.0M |  |
| *Chicago to New York* | silver, 1930, $385.8M | **silver**, 1930 | $205.8M | $11.8M | $0.0M |  |
| *East Coast, USA* | gold, 1838, $87.7M | **gold**, 1839 | $69.1M | $5.6M | $0.0M |  |
| *Japan Trembles* | lost, 1986, $29.5M | **lost**, 1986 | -$8.0M | $0.0M | $0.5M |  |
| *Pacific NW* | lost, 1956, $36.3M | **lost**, 1956 | $31.3M | $1.5M | $9.5M |  |
| *Central Pacific* | gold, 1870, $78.0M | **gold**, 1871 | $55.5M | $5.8M | $0.0M |  |
| *Russia* | gold, 1876, $225.9M | **gold**, 1874 | $156.3M | $15.1M | $0.0M |  |
| *Germantown* | silver, 1880, $326.8M | **silver**, 1880 | $168.5M | $12.2M | $0.0M |  |
| *South East Australia* | lost, 1976, $27.1M | **lost**, 1976 | $8.4M | $2.5M | $0.0M | 8: silver, 1975, $3.2M; 9: silver, 1975, $3.0M |
| *South East USA* | silver, 1850, $199.3M | **silver**, 1850 | $145.2M | $13.2M | $0.0M |  |
| *Texas Tea* | silver, 1918, $346.1M | **gold**, 1915 | $73.5M | $21.7M | $0.0M | 8: gold, 1914, $34.4M; 9: gold, 1916, $16.1M |
| *Third Republic* | not offered | **silver**, 1896 | $180.1M | $10.0M | $0.0M | 8: silver, 1896, $14.1M; 9: silver, 1896, $15.8M |
| *Britain* | bronze, 1865, $278.1M | **bronze**, 1865 | $189.6M | $10.1M | $0.0M |  |
| *British Isles* | bronze, 1854, $275.3M | **gold**, 1845 | $95.4M | $17.4M | $0.0M |  |
| *Germany* | bronze, 1902, $2,038.3M | **bronze**, 1902 | $1,008.6M | $72.1M | $0.0M |  |
| *Mississippi Valley* | bronze, 1925, $421.8M | **gold**, 1915 | $48.3M | $15.0M | $8.5M | 8: gold, 1916, $15.1M; 9: gold, 1915, $15.0M |
| *Orient Express* | bronze, 1913, $210.5M | **bronze**, 1913 | $129.2M | $12.6M | $0.0M | 8: bronze, 1913, $11.0M; 9: bronze, 1913, $13.7M |
| *Tex-Mex* | bronze, 2018, $99.4M | **bronze**, 2018 | $61.1M | $4.1M | $0.0M | 8: bronze, 2018, $5.0M; 9: bronze, 2018, $5.2M |

All years are in [scenario-plays-money-v1.csv](scenario-plays-money-v1.csv), with columns for what is owed, the price of a share
and what the player is worth.

**What changed, and why**

- **Railways are smaller**: where the play ends in the same year as before, by a seventh to two thirds of the book value. Gold that
  was won before comes up to seven years later, but *Russia*'s two years sooner. Which part is the start and which the overhead was not measured apart.
- **Gold for one's own worth** comes of dividends and of shares bought with them, over fifteen to twenty-seven years.

**Out of the script's reach, and why**

| Scenario | Not reached | Why |
| --- | --- | --- |
| *Japan Trembles* | every medal | **Money.** It put $3.3M into one line of the goal in the first month, had two trains, and never earned its upkeep. It ends $11.3M overdrawn; the original's creditors would have ended it long before |
| *South East Australia* | every medal with seed 7, gold with 8 and 9 | **Slow start.** The map bars bonds and new shares. With seed 7 it never had more than three trains, and paid half of a small profit as dividends |
| *Pacific NW* | every medal | **Goods**, as before: 77 of 200 loads of furniture, 62 of 200 of meat, 91 of 300 of livestock |
| *Chicago to New York* | gold | No automobiles, as before |
| *California Island*, *New Beginnings*, *Poland* | every medal, so they are **not offered**, though all can be judged now | One play each, with seed 7. *California Island*: no train ran in thirty years. *New Beginnings*: $4.2M of its own of $25M, and neither line from Paris. *Poland*: $0.5M of $20M, and the company in debt |
| *East of Mississippi*, *State of Germany* | not judged ([why](scenario-rules-v1.md#what-can-be-judged)) | Average speed and territories joined. In *State of Germany* no town was open to the script |

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- "Mississippi Valley" "Orient Express" "South East Australia" \
  "Tex-Mex" "Texas Tea" "Third Republic" --seed 8,9 --csv
```

## Passengers, mail and troops

2026-12-23 · [#399](https://github.com/diegoami/rt3engine/issues/399). This was the current section until #403: the
games the launcher started then, with `boot.express` and `boot.rules` 7. What travels and what it pays is in
[express-v1.md](express-v1.md).

The player is the one of the section below, with two rules more. **A line is also worth what the passengers and mail
that wait along it would pay**, for the part of their way it covers. **A train bought for a cargo that the scenario asks
for takes only that cargo** where it is loaded, until the goal is met. The *Before* column is that section's *Now*. Nothing was
tuned to win.

**24 of 27 end with a medal** with seed 7: gold in fourteen, silver in four, bronze in six. Three are lost.
*Russia* is new, since its troops can be counted, and is won with gold with all three seeds.

| Scenario | Before | **Now** | Book value | Of what trains earned, passengers, mail and troops | Seeds 8 and 9 |
| --- | --- | --- | ---: | ---: | --- |
| *Eastern Canada* | gold, 1906, $27.5M | **gold**, 1895 | $16.7M | 67 % |  |
| *Italy* | silver, 1970, $25.5M | **gold**, 1955 | $30.4M | 54 % | 8: gold, 1955, $30.1M; 9: gold, 1962, $41.4M |
| *Rhodes Unfinished* | gold, 1920, $38.7M | **gold**, 1919 | $63.9M | 29 % |  |
| *Louisiana* | gold, 1891, $142.1M | **gold**, 1889 | $198.6M | 27 % |  |
| *Crossing the Alps* | gold, 1910, $89.3M | **gold**, 1902 | $157.4M | 50 % |  |
| *Eastern China* | gold, 1975, $60.8M | **gold**, 1973 | $79.3M | 25 % |  |
| *Ireland* | gold, 1890, $45.2M | **gold**, 1890 | $236.2M | 60 % | 8: gold, 1890, $257.8M; 9: gold, 1890, $281.7M |
| *Argentina Opens Up* | gold, 1901, $61.8M | **gold**, 1894 | $88.7M | 43 % |  |
| *Spanish Mainline* | lost, 1902, $9.0M | **gold**, 1888 | $62.8M | 68 % | 8: gold, 1885, $54.0M; 9: gold, 1887, $46.8M |
| *Dutchlantis* | gold, 2044, $56.1M | **gold**, 2043 | $100.2M | 29 % |  |
| *Coast to Coast* | gold, 1908, $56.4M | **gold**, 1907 | $93.1M | 37 % |  |
| *Chicago to New York* | silver, 1930, $264.3M | **silver**, 1930 | $385.8M | 28 % |  |
| *East Coast, USA* | bronze, 1855, $40.6M | **gold**, 1838 | $87.7M | 92 % |  |
| *Japan Trembles* | lost, 1986, $20.4M | **lost**, 1986 | $29.5M | 55 % | 8: bronze, 1985, $15.1M; 9: lost, 1986, $40.3M |
| *Pacific NW* | lost, 1956, $33.1M | **lost**, 1956 | $36.3M | 35 % | 8: lost, 1956, $47.3M; 9: lost, 1956, $72.2M |
| *Central Pacific* | silver, 1875, $47.6M | **gold**, 1870 | $78.0M | 43 % |  |
| *Russia* | not offered | **gold**, 1876 | $225.9M | 45 % | 8: gold, 1875, $248.1M; 9: gold, 1877, $257.9M |
| *Germantown* | silver, 1880, $198.4M | **silver**, 1880 | $326.8M | 37 % | 8: silver, 1880, $365.3M; 9: silver, 1880, $384.4M |
| *South East Australia* | bronze, 1975, $48.9M | **lost**, 1976 | $27.1M | 43 % | 8: silver, 1975, $110.8M; 9: silver, 1975, $88.9M |
| *South East USA* | silver, 1850, $89.7M | **silver**, 1850 | $199.3M | 61 % |  |
| *Texas Tea* | silver, 1918, $130.1M | **silver**, 1918 | $346.1M | 38 % | 8: silver, 1918, $386.5M; 9: silver, 1918, $319.8M |
| *Britain* | bronze, 1865, $50.9M | **bronze**, 1865 | $278.1M | 75 % |  |
| *British Isles* | bronze, 1854, $44.7M | **bronze**, 1854 | $275.3M | 81 % |  |
| *Germany* | bronze, 1902, $257.0M | **bronze**, 1902 | $2,038.3M | 43 % |  |
| *Mississippi Valley* | bronze, 1925, $190.4M | **bronze**, 1925 | $421.8M | 38 % |  |
| *Orient Express* | lost, 1914, $32.9M | **bronze**, 1913 | $210.5M | 57 % | 8: bronze, 1913, $322.8M; 9: bronze, 1913, $265.6M |
| *Tex-Mex* | bronze, 2018, $56.2M | **bronze**, 2018 | $99.4M | 13 % |  |

All years are in [scenario-plays-express-v1.csv](scenario-plays-express-v1.csv), with a column for what passengers, mail and
troops paid.

**What changed, and why**

- **There is more money, and sooner.** What people and letters pay is there from the first line on, so trains and then industry are
  bought earlier. Later industry earns most: in *Germany* it makes up nearly all of the $2,038M.
  Looked into: nothing adds up from year to year. The map's events reward success with 60 % on every
  price and 130 % on what the company's own buildings make, and by 1903 the script owned 199 of
  the 440 industries. Mines and farms earned most, up to $2.3M a year each. About half of it comes of a
  slip of the original (`0x0042cc50`), which reads a price with the events' factor and writes it back
  so, and which the engine keeps: without it the same play ends at $972M. The slip was read in the
  machine code; that a game of the original gets as rich was not seen.
- ***Central Pacific***: its gold asks for 10 loads of troops and could not be judged before.
- ***East Coast, USA***, ***Italy***, ***Spanish Mainline*** and ***Orient Express*** asked for money, and have it.

**Out of the script's reach, and why**

| Scenario | Not reached | Why |
| --- | --- | --- |
| *Pacific NW* | every medal, with all three seeds | **Goods.** Seed 7 brought 45 loads of furniture, 62 of meat and 59 of livestock, where gold asks for 200, 200 and 300 |
| *Japan Trembles* | every medal with seeds 7 and 9, silver and gold with 8 | **Goods.** No meat and no clothing reached Niigata with seeds 7 and 9 |
| *South East Australia* | every medal with seed 7 | **Slow start.** It had 5 to 8 trains through its first ten years, and brought 67 of the 250 loads of wool silver asks for. **It is one medal worse than before**; seeds 8 and 9 won silver, as before |
| *Alternate USA* | everything, so it is **not offered** | Its medals can all be judged now. The script met none of its deliveries to other countries with seeds 7, 8 and 9 and had no result after a century. Why was not looked into |

Twelve scenarios have medals this version cannot judge, so the best there is may be silver or bronze
([scenario-rules-v1.md](scenario-rules-v1.md)).

*Alternate USA* was played with a build some minutes older, whose station lists did not yet join places of one name. That change
altered the three plays of *Orient Express* and no other of the 45 that were compared; the table and the CSV are of the later build. Two runs of
one build are the same.

**Opening a game** of thirty years, *Germantown* with seed 7, by replaying its orders: 25.6 s before (1,577 orders) and
24.3 s now (1,336 orders), the middle of three. The games differ, so this says only that it is no slower to use. A game made before opens to the same
digest in the same time.

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- Germantown "Texas Tea" Italy Ireland "Spanish Mainline" \
  "Japan Trembles" "Pacific NW" "Orient Express" Russia "South East Australia" --seed 8,9 --csv
```

## News, choices and what events do

2026-12-23 · [#397](https://github.com/diegoami/rt3engine/issues/397). This was the current section until #399: the
games the launcher started then, with `boot.events` and `boot.rules` 6. What events do, and what of it is applied,
is in [scenario-effects-v1.md](scenario-effects-v1.md).

The player is the one of the section below, with one rule more. **It answers a question with the first answer that
takes no cash from the company, else with the first**, and weighs nothing else. The *Before* column is
that section's *Now*. Nothing was tuned to win.

**22 of 26 end with a medal** with seed 7: gold in nine, silver in six, bronze in seven. Four are lost.
*Coast to Coast* is new and is won with gold with all three seeds.

| Scenario | Before | **Now** | Book value | Seeds 8 and 9 |
| --- | --- | --- | ---: | --- |
| *Eastern Canada* | gold, 1911, $38.7M | **gold**, 1906 | $27.5M |  |
| *Italy* | gold, 1964, $30.1M | **silver**, 1970 | $25.5M | 8: silver, 1970, $27.6M; 9: bronze, 1970, $14.8M |
| *Rhodes Unfinished* | gold, 1921, $39.0M | **gold**, 1920 | $38.7M |  |
| *Louisiana* | gold, 1894, $93.8M | **gold**, 1891 | $142.1M |  |
| *Crossing the Alps* | gold, 1908, $85.9M | **gold**, 1910 | $89.3M |  |
| *Eastern China* | gold, 1976, $62.0M | **gold**, 1975 | $60.8M |  |
| *Ireland* | gold, 1890, $45.1M | **gold**, 1890 | $45.2M |  |
| *Argentina Opens Up* | gold, 1905, $60.4M | **gold**, 1901 | $61.8M |  |
| *Spanish Mainline* | silver, 1901, $18.5M | **lost**, 1902 | $9.0M | 8: gold, 1896, $27.4M; 9: lost, 1886, $2.7M |
| *Dutchlantis* | gold, 2043, $37.2M | **gold**, 2044 | $56.1M |  |
| *Coast to Coast* | not offered | **gold**, 1908 | $56.4M | 8: gold, 1908, $89.7M; 9: gold, 1909, $55.9M |
| *Chicago to New York* | silver, 1930, $202.5M | **silver**, 1930 | $264.3M |  |
| *East Coast, USA* | bronze, 1855, $27.4M | **bronze**, 1855 | $40.6M | 8: bronze, 1855, $35.8M; 9: bronze, 1855, $38.2M |
| *Japan Trembles* | bronze, 1985, $16.4M | **lost**, 1986 | $20.4M | 8: lost, 1986, $18.9M; 9: lost, 1986, $16.7M |
| *Pacific NW* | lost, 1956, $30.8M | **lost**, 1956 | $33.1M | 8: lost, 1956, $19.3M; 9: lost, 1956, $46.2M |
| *Central Pacific* | silver, 1875, $39.4M | **silver**, 1875 | $47.6M |  |
| *Germantown* | silver, 1880, $207.3M | **silver**, 1880 | $198.4M |  |
| *South East Australia* | lost, 1976, $36.4M | **bronze**, 1975 | $48.9M | 8: silver, 1975, $79.0M; 9: silver, 1975, $90.3M |
| *South East USA* | silver, 1850, $94.6M | **silver**, 1850 | $89.7M |  |
| *Texas Tea* | silver, 1918, $192.0M | **silver**, 1918 | $130.1M |  |
| *Britain* | bronze, 1865, $48.8M | **bronze**, 1865 | $50.9M |  |
| *British Isles* | bronze, 1854, $44.1M | **bronze**, 1854 | $44.7M |  |
| *Germany* | bronze, 1902, $35.6M | **bronze**, 1902 | $257.0M |  |
| *Mississippi Valley* | bronze, 1925, $56.7M | **bronze**, 1925 | $190.4M |  |
| *Orient Express* | lost, 1914, $25.9M | **lost**, 1914 | $32.9M | 8: bronze, 1913, $40.9M; 9: bronze, 1913, $76.7M |
| *Tex-Mex* | bronze, 2018, $45.1M | **bronze**, 2018 | $56.2M |  |

All years are in [scenario-plays-events-v1.csv](scenario-plays-events-v1.csv).

**What changed, and why**

- ***South East Australia*** was lost for want of a locomotive. The first answer to its founding question sells all
  diesel ones: 80 trains where there were 13. With seed 7 it brought 211 of the 250 loads of wool silver asks
  for; with 8 and 9 it won silver, the best there is in this version.
- ***Coast to Coast***: its first answer is the northern route. Gold asks for that line, $50M of book value and $50M
  of profit since the start. The countries its choices open were opened in 1897 and 1900.
- ***Spanish Mainline***: from the sixth year the map takes $150K from a company that has it, each New Year, and
  counts the years it has less. At the sixth it is liquidated, which is the loss in 1886 with seed 9. The
  player does not know of it and had too little that earns. With seed 8 it won gold.
- ***Japan Trembles***: Tokyo to Niigata, across the mountains, was not laid with seed 7. No loads of meat
  reached Niigata, and bronze asks for 20.
- ***Italy***: $25.6M of the $30M gold asks for.
- ***Pacific NW*** and ***Orient Express***: as before, goods and money.

A small change in what a year brings changes which line is laid next, and so all that follows. **One play is
no measure of how hard a scenario is**; the seeds above show how far they spread.

```sh
cargo run --release -p rt3play --example play_scenarios -- --seed 7 --csv
cargo run --release -p rt3play --example play_scenarios -- "South East Australia" "Coast to Coast" \
  "Spanish Mainline" "Japan Trembles" "Pacific NW" "Orient Express" Italy "East Coast, USA" --seed 8,9 --csv
```

## Industry and the original's prices

2026-12-23 · [#393](https://github.com/diegoami/rt3engine/issues/393) and
[#394](https://github.com/diegoami/rt3engine/issues/394) in one game. This was the current section
until #397: the games the launcher started then. New ones have both `boot.industry` and `boot.market`. The player is that of
both: the best line with the locomotive that suits it, then industry with the money no line wants, at the
prices shown. Nothing was tuned to win. *War Effort* is no longer offered.

**22 of 25 end with a medal** with seed 7: gold in nine, silver in six, bronze in seven. Three are lost.
The columns between are what each change did alone; they are explained in the two sections below.

| Scenario | Neither (#387) | Industry alone (#393) | Prices alone (#394) | **Now** | Book value | Seeds 8 and 9 |
| --- | --- | --- | --- | --- | ---: | --- |
| *Eastern Canada* | gold, 1904, $16.4M | gold, 1907, $21.6M | gold, 1901, $16.8M | **gold**, 1911 | $38.7M |  |
| *Italy* | gold, 1966, $30.0M | gold, 1958, $30.0M | silver, 1970, $16.7M | **gold**, 1964 | $30.1M | 8: gold, 1968, $30.1M; 9: silver, 1970, $21.0M |
| *Rhodes Unfinished* | gold, 1919, $35.1M | gold, 1920, $37.4M | gold, 1922, $35.1M | **gold**, 1921 | $39.0M |  |
| *Louisiana* | gold, 1892, $55.3M | gold, 1894, $92.6M | gold, 1890, $64.8M | **gold**, 1894 | $93.8M |  |
| *Crossing the Alps* | gold, 1894, $32.3M | gold, 1905, $97.0M | gold, 1897, $23.4M | **gold**, 1908 | $85.9M |  |
| *Eastern China* | silver, 1983, $143.1M | gold, 1969, $88.2M | bronze, 1983, $96.1M | **gold**, 1976 | $62.0M |  |
| *Ireland* | bronze, 1890, $24.4M | gold, 1890, $54.1M | bronze, 1890, $23.7M | **gold**, 1890 | $45.1M | 8: gold, 1890, $41.3M; 9: gold, 1890, $45.6M |
| *Argentina Opens Up* | bronze, 1909, $34.1M | gold, 1905, $59.9M | bronze, 1909, $25.4M | **gold**, 1905 | $60.4M |  |
| *Spanish Mainline* | bronze, 1901, $23.0M | gold, 1894, $31.2M | bronze, 1901, $17.3M | **silver**, 1901 | $18.5M |  |
| *Dutchlantis* | gold, 2037, $35.9M | gold, 2044, $54.9M | gold, 2046, $31.6M | **gold**, 2043 | $37.2M |  |
| *Chicago to New York* | bronze, 1930, $80.1M | silver, 1930, $148.8M | bronze, 1930, $91.8M | **silver**, 1930 | $202.5M |  |
| *East Coast, USA* | silver, 1855, $10.8M | silver, 1855, $33.4M | bronze, 1855, $8.9M | **bronze**, 1855 | $27.4M |  |
| *Japan Trembles* | bronze, 1985, $11.4M | bronze, 1985, $23.8M | lost, 1986, $2.8M | **bronze**, 1985 | $16.4M | 8: lost, 1986, $17.2M; 9: lost, 1986, $18.7M |
| *Pacific NW* | lost, 1956, $63.0M | bronze, 1956, $116.4M | lost, 1956, $39.1M | **lost**, 1956 | $30.8M | 8: lost, 1956, $9.7M; 9: lost, 1956, $25.3M |
| *Central Pacific* | silver, 1875, $33.2M | silver, 1875, $65.7M | silver, 1875, $25.5M | **silver**, 1875 | $39.4M |  |
| *Germantown* | bronze, 1880, $66.0M | silver, 1880, $237.8M | bronze, 1880, $72.5M | **silver**, 1880 | $207.3M | 8: silver, 1880, $155.4M; 9: silver, 1880, $196.1M |
| *South East Australia* | bronze, 1975, $45.8M | bronze, 1975, $86.1M | bronze, 1975, $24.6M | **lost**, 1976 | $36.4M |  |
| *South East USA* | silver, 1850, $54.6M | silver, 1850, $77.3M | silver, 1850, $55.3M | **silver**, 1850 | $94.6M |  |
| *Texas Tea* | silver, 1918, $74.9M | silver, 1918, $182.4M | silver, 1918, $80.1M | **silver**, 1918 | $192.0M | 8: silver, 1918, $235.4M; 9: silver, 1918, $147.2M |
| *Britain* | bronze, 1865, $25.3M | bronze, 1865, $40.9M | bronze, 1865, $21.6M | **bronze**, 1865 | $48.8M |  |
| *British Isles* | bronze, 1854, $20.8M | bronze, 1854, $50.3M | bronze, 1854, $16.5M | **bronze**, 1854 | $44.1M |  |
| *Germany* | bronze, 1902, $29.1M | bronze, 1902, $31.2M | bronze, 1902, $32.1M | **bronze**, 1902 | $35.6M |  |
| *Mississippi Valley* | bronze, 1925, $78.2M | bronze, 1925, $156.6M | bronze, 1925, $59.2M | **bronze**, 1925 | $56.7M |  |
| *Orient Express* | lost, 1914, $8.0M | bronze, 1913, $50.9M | lost, 1914, $6.6M | **lost**, 1914 | $25.9M | 8: bronze, 1913, $66.6M; 9: bronze, 1913, $54.3M |
| *Tex-Mex* | bronze, 2018, $61.5M | bronze, 2018, $165.7M | bronze, 2018, $22.9M | **bronze**, 2018 | $45.1M |  |

All years are in [scenario-plays-combined-v1.csv](scenario-plays-combined-v1.csv).

### Out of the script's reach, and why

| Scenario | Not reached | Why |
| --- | --- | --- |
| *Pacific NW* | every medal, with all three seeds | **Goods.** Bronze asks 100 loads of furniture and 70 of meat in Seattle; it brought 30 and 53. With industry alone it won bronze with seed 7 only. Track in the mountains and locomotives of $40K to $230K leave less for the furniture works |
| *South East Australia* | every medal | **A choice that is not applied.** The map allows no locomotive until the player chooses steam or diesel. The engine applies no choice yet, so only the nearest is sold, at the start a *GP7* for $200K: 13 trains at the end, and 16 of 250 loads of wool |
| *Orient Express* | bronze with seed 7 | **Money.** The Ottoman rights and the last stretch to Istanbul came too dear by 1913. Seeds 8 and 9 won it |
| *Japan Trembles* | gold and silver; bronze with seeds 8 and 9 | **Money and cargo.** Tokyo to Niigata crosses mountains; of 50 loads of clothing it brought 2, since trains take what gains most |
| *East Coast, USA* | gold and silver | **Trains.** 1,215 of 2,000 loads: 22 trains, where there were 53 at $10K each |
| *Spanish Mainline* | gold | **Money.** $6.6M of $8M industry profit |
| *Chicago to New York* | gold | **Cargo.** No automobiles are made or carried; all else is done |
| *Italy* | gold with seed 9 | **Money.** $21M of $30M |
| *Central Pacific*, *Germantown*, *South East USA*, *Texas Tea* | gold | A mechanic this version does not have |
| *Britain*, *British Isles*, *Germany*, *Mississippi Valley*, *Tex-Mex* | gold and silver | The same |

A person can do what the script does not: save for one plan, choose a line for its cargo, or keep fewer trains.
*South East Australia* alone waits for the engine.

**What was mended on the way.** A game could stop with an error when a train stood at the end of a way
that was measured again after a build, by the last bit of a sum. It was there since #383, in every game
with several trains (`engine/tests/movement.rs`). No game that did not stop is changed by it.

**Times**, 4 virtual cores: *Germantown* with 1,564 orders opens in about 28 s, as before both. *Route* takes
0.1 to 0.5 s over the lines measured, and 1.1 s from Beijing to Shanghai (1.0 s before).

```sh
cargo run --release -p rt3play --example play_scenarios -- --csv
cargo run --release -p rt3play --example play_scenarios -- \
  Germantown "Texas Tea" Italy Ireland "Japan Trembles" "Pacific NW" "Orient Express" --seed 8,9 --csv
```

## In short

- **The scripted player won a medal in 23 of the 26 offered scenarios with goods**, in
  the very games the launcher starts (seed 7): gold in six, silver in five, bronze in
  twelve. In 14 of them this version has no better medal than the one it won.
- **Three were lost**: *War Effort* and *Pacific NW* for want of industry, *Orient Express*
  for want of money. With two other seeds the last was won.
- A railway of 60 trains takes $16K to $82K a train and year from goods alone. In the
  original, one of at least 58 took up to $77K, and nearly as much again from passengers and mail.
- **Four faults were found and mended**, one of which sent trains back to their first stop
  when something was built.
- **It does not take 60 trains.** With 15, 21 of the 26 still end with a medal: what there is to
  haul sets the limit, more than who hauls it.

## How it plays

It knows what the window shows and orders what the window can order: towns, the goal and its
rights, the date, the money, where a station may stand, what a line will cost before it is
laid, what each cargo is worth at a station that is built, and what each train last brought.
It buys the one train the window sells, a *Planet* with four cars.

1. **Look round.** The window shows prices only at a station that is built. So on the first
   day the player builds one at each town, reads its list and takes it back, which costs
   nothing. It does so again after a year without a build.
2. **Start with the line that pays its cost back soonest**: two towns, 1,000 to 15,000 units
   apart, with loads of half or more and a price at the other end at least $1,500 higher.
   What the first round trip would gain is counted at half, for the goods run short.
3. **Lay the next with what comes in**, and put more trains on track that has goods left.
4. **Look after 60 trains at most.** One that brings little is sent elsewhere on its track or
   retired. After that a new line takes the place of the train that earns least.
5. **Work for the goal** when it costs no more than a third of the money, or when its date is
   nine years off: lines in hops between towns that can earn by the way; trains for a cargo
   that is asked for, until enough should come; rights.
6. **Stop spending** when cash is the goal and a line could not pay for itself in time.

It is no good player. It keeps no money for a rival or a loan, does not weigh one plan
against saving for a better, and lays no second track. *A person can do each of these
things*, but not all that fast: a play has 400 to 1,500 orders. Fewer trains do
nearly as well ([below](#with-fewer-trains)).

**One thing takes more work in the window.** *Route* joins a new station with the nearest one.
The player also joins it with another; there track has to be dragged by hand.

## What it reached

At the end of each play: when the medal came or the loss, seed 7 unless said. *Trains* and
*stations* are the company's then.

| Scenario | Medal | Final cash | Book value | Trains | Stations | Other seeds |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| *Eastern Canada* | gold, January 1904 | $2.1M | $16.4M | 63 | 33 | 8: gold, 1902, $15.1M; 9: gold, 1902, $15.5M |
| *Italy* | gold, November 1966 | $19.2M | $30.0M | 61 | 27 | 8: silver, $27.3M; 9: silver, $20.8M; 10: silver, $24.4M |
| *Rhodes Unfinished* | gold, July 1919 | $16.9M | $35.1M | 64 | 38 | 8: gold, 1925, $35.1M; 9: silver, $33.2M |
| *Louisiana* | gold, November 1892 | $30.1M | $55.3M | 74 | 56 | 8: gold, 1892, $55.4M; 9: gold, 1898, $54.1M |
| *Crossing the Alps* | gold, July 1894 | $25.1M | $32.3M | 63 | 18 | 8: gold, 1902, $31.1M; 9: gold, 1895, $27.3M |
| *Dutchlantis* | gold, December 2037 | $17.6M | $35.9M | 65 | 51 | 8: gold, 2037, $33.3M; 9: gold, 2040, $37.4M |
| *Eastern China* | silver, December 1983 | $112.5M | $143.1M | 80 | 84 | 8: silver, $129.4M; 9: silver, $137.7M |
| *Japan Trembles* | bronze, December 1985 | $1.4M | $11.4M | 80 | 30 | 8: bronze, $8.2M; 9: bronze, $8.2M |
| *Pacific NW* | **lost**, January 1956 | $48.7M | $63.0M | 80 | 39 | 8: lost, $59.0M; 9: lost, $53.4M |
| *War Effort* | **lost**, January 1949 | $1.6M | $8.7M | 56 | 19 |  |
| *Central Pacific* | silver, December 1875 (no better here) | $21.1M | $33.2M | 61 | 29 |  |
| *East Coast, USA* | silver, December 1855 (no better here) | $2.0M | $10.8M | 53 | 23 | 8: bronze, $9.1M; 9: bronze, $7.0M |
| *South East Australia* | bronze, December 1975 | $30.0M | $45.8M | 80 | 42 | 8: silver, $60.7M; 9: silver, $66.0M |
| *South East USA* | silver, January 1850 (no better here) | $30.9M | $54.6M | 71 | 37 |  |
| *Texas Tea* | silver, December 1918 (no better here) | $48.8M | $75.0M | 70 | 58 | 8: silver, $98.0M; 9: silver, $74.7M; 10: silver, $48.5M |
| *Germantown* | bronze, December 1880 (no better here) | $35.4M | $66.0M | 60 | 67 | 8: bronze, $55.1M; 9: bronze, $89.7M; 10: bronze, $63.3M |
| *Ireland* | bronze, December 1890 (no better here) | $11.9M | $24.4M | 60 | 50 | 8: bronze, $27.4M; 9: bronze, $30.6M; 10: bronze, $27.2M |
| *Argentina Opens Up* | bronze, December 1909 (no better here) | $6.5M | $34.1M | 60 | 79 |  |
| *Britain* | bronze, December 1865 (no better here) | $11.9M | $25.3M | 60 | 38 |  |
| *British Isles* | bronze, December 1854 (no better here) | $8.1M | $20.8M | 60 | 38 |  |
| *Chicago to New York* | bronze, December 1930 (no better here) | $50.6M | $80.1M | 60 | 61 |  |
| *Germany* | bronze, December 1902 (no better here) | $2.5M | $29.1M | 60 | 93 |  |
| *Mississippi Valley* | bronze, December 1925 (no better here) | $47.4M | $78.2M | 63 | 67 |  |
| *Orient Express* | **lost**, January 1914 | −$0.8M | $8.0M | 60 | 28 | 8: bronze, $18.0M; 9: bronze, $25.8M |
| *Spanish Mainline* | bronze, December 1901 (no better here) | $6.6M | $23.0M | 60 | 51 |  |
| *Tex-Mex* | bronze, December 2018 (no better here) | $40.6M | $61.5M | 60 | 46 |  |

All years of seed 7, and of *Germantown*, *Texas Tea*, *Italy* and *Ireland* with seeds 8 to 10, are in
[scenario-plays-v1.csv](scenario-plays-v1.csv), in thousands of dollars.

### Money by year

In millions of dollars, seed 7. The last year is the one the scenario was decided in.

| | | year 1 | 2 | 3 | 5 | 10 | 15 | 20 | 25 | last |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| *Germantown*, from 1850 | book value | 4.1 | 5.9 | 8.2 | 13.7 | 28.8 | 44.6 | 55.0 | 60.7 | 66.0 |
|  | cash | 0.7 | 0.8 | 0.8 | 1.0 | 7.2 | 17.2 | 25.2 | 30.1 | 35.4 |
|  | revenue | 1.6 | 2.2 | 2.9 | 3.3 | 4.7 | 4.6 | 3.5 | 2.8 | 2.6 |
| *Texas Tea*, from 1888 | book value | 3.0 | 4.0 | 4.5 | 9.7 | 26.1 | 43.7 | 53.4 | 64.2 | 75.0 |
|  | cash | 0.5 | 0.5 | 0.5 | 1.1 | 6.4 | 18.1 | 27.2 | 38.1 | 48.8 |
|  | revenue | 1.5 | 1.2 | 0.8 | 4.4 | 5.6 | 4.6 | 3.4 | 4.0 | 3.3 |
| *Italy*, from 1946 | book value | 3.7 | 5.0 | 6.5 | 10.2 | 17.3 | 24.6 | 29.1 |  | 30.0 |
|  | cash | 2.0 | 1.8 | 1.8 | 1.7 | 7.3 | 13.9 | 18.3 |  | 19.2 |
|  | revenue | 1.1 | 1.5 | 1.9 | 2.9 | 2.0 | 1.7 | 1.5 |  | 1.7 |
| *Ireland*, from 1865 | book value | 4.2 | 5.8 | 8.3 | 11.4 | 16.6 | 20.8 | 23.8 | 24.4 | 24.4 |
|  | cash | 0.5 | 0.6 | 0.9 | 0.8 | 4.1 | 8.3 | 11.4 | 11.9 | 11.9 |
|  | revenue | 1.7 | 2.1 | 3.1 | 2.1 | 1.6 | 1.4 | 1.5 | 0.7 | 1.0 |
| *Eastern Canada*, from 1893 | book value | 3.7 | 4.3 | 4.9 | 6.9 | 15.3 |  |  |  | 16.4 |
|  | cash | 0.5 | 0.5 | 0.2 | 0.8 | 2.2 |  |  |  | 2.1 |
|  | revenue | 1.2 | 0.9 | 0.9 | 1.7 | 2.4 |  |  |  | 0.2 |
| *Louisiana*, from 1870 | book value | 3.5 | 4.8 | 5.9 | 9.5 | 29.1 | 42.6 | 51.1 |  | 55.3 |
|  | cash | 0.5 | 0.9 | 0.6 | 2.0 | 6.0 | 17.5 | 25.9 |  | 30.1 |
|  | revenue | 0.9 | 1.7 | 1.4 | 2.9 | 3.8 | 3.6 | 3.2 |  | 3.4 |
| *Crossing the Alps*, from 1875 | book value | 3.1 | 3.1 | 4.0 | 6.0 | 15.2 | 23.7 |  |  | 32.3 |
|  | cash | 2.3 | 2.4 | 1.4 | 2.2 | 8.0 | 16.5 |  |  | 25.1 |
|  | revenue | 0.4 | 0.1 | 1.1 | 1.3 | 3.5 | 2.5 |  |  | 1.6 |
| *Argentina Opens Up*, from 1880 | book value | 3.9 | 4.4 | 4.8 | 7.2 | 19.8 | 26.9 | 32.3 | 33.9 | 34.1 |
|  | cash | 0.6 | 0.1 | 0.5 | 0.3 | 1.9 | 3.6 | 4.7 | 6.2 | 6.5 |
|  | revenue | 1.4 | 0.9 | 0.7 | 1.8 | 3.3 | 2.5 | 2.6 | 1.6 | 1.4 |
| *Chicago to New York*, from 1905 | book value | 3.8 | 5.3 | 7.1 | 14.5 | 36.1 | 56.1 | 68.4 | 78.3 | 80.1 |
|  | cash | 0.5 | 0.6 | 0.8 | 0.8 | 10.2 | 26.6 | 38.9 | 48.8 | 50.6 |
|  | revenue | 1.3 | 1.8 | 2.5 | 5.2 | 6.8 | 5.2 | 4.2 | 3.8 | 3.6 |
| *Orient Express*, from 1880 | book value | 2.9 | 3.1 | 3.4 | 3.8 | 5.6 | 7.8 | 9.6 | 9.4 | 8.0 |
|  | cash | 2.2 | 1.5 | 1.2 | 0.6 | 0.1 | 0.3 | 0.7 | 0.5 | -0.8 |
|  | revenue | 0.2 | 0.3 | 0.5 | 0.4 | 1.0 | 1.1 | 0.9 | 0.7 | 0.7 |

*Revenue* is of goods alone. Building shows as cash that becomes book value.

### Why medals were missed

| Scenario | Missed | Why |
| --- | --- | --- |
| *Germantown*, *Ireland*, *Texas Tea* and the others that say *no better here* | gold, silver | **A missing mechanic**, not the player: the medals ask for industry profit, the chairman's own money or the last company left |
| *War Effort* | all | **Industry.** It asks for ammunition and weapons. No place on the map has any, in its first week or seven years on: nobody makes them unless the player builds the works, which this version does not have |
| *Pacific NW* | all | **Industry.** 200 loads of furniture to Seattle by the end of 1955 and 300 of livestock. The whole map had a stock of a few loads of furniture, and livestock is worth the same nearly everywhere until a meat works stands beside it |
| *Orient Express* | bronze with seed 7 | **Money.** The Ottoman Empire's rights cost $5M, and those on the way $1M to $3M each. The first year brings $0.2M where *Germantown*'s brings $1.6M. It was won with seeds 8 and 9 |
| *Japan Trembles* | gold and silver | **The player, and the choice of cargo.** Clothing is worth little more at Niigata than where it is made, so trains fill with something else. The original lets a player choose the cars |
| *Eastern China* | gold | The same: automobiles and toys for the ports |
| *East Coast, USA*, *Italy*, *Rhodes Unfinished*, *South East Australia* | the best medal with some seeds | **The player.** Another seed reaches it |

## Is the money like the original's?

Three railways of the original, whose ledgers are at hand:

| | Freight a year | Passengers and mail a year | Costs, of revenue | Trains |
| --- | ---: | ---: | ---: | ---: |
| *Go West!*, 1846, 1847, 1848, a recorded play | $2.4M, $4.5M, $3.3M | $2.1M, $3.1M, $2.0M | 39, 37, 43 % | at least 58 |
| *Tutorial 2*, company 1, the last full year | $0.43M | $0.98M | 49 % | |
| *Tutorial 2*, company 2 | $0.27M | $0.52M | 30 % | |
| **here**, *Germantown*, a mean year, seeds 7 to 10 | $3.7M | none | 42 % | 60 |

- **A train** in the recorded *Germantown* play made $35K to $111K a year over its life. Here
  one takes $64K in a mean year, and costs $6,000 and its share of the track.
- **A load** of goods was paid $11.4K on average in *Tutorial 2* over eight years. Here it is
  $14K to $34K, at the easy level's 1.37 and mostly at new stations (up to 1.32).
- **Express is what is missing**: 42 % of what the trains of the recorded *Go West!* railway
  earned in all, and 77 % for company 1.
- **Costs are too low**: the original also charges fuel, overhead and salaries. They were 19 %
  of revenue in 1848 and 20 % for company 1. The engine charges none.

So goods pay about what they should, on the generous side; that a medal is reached early is
the lack of rivals and costs, not a fault in the pay.

## What was mended

| Fault | Effect | Test |
| --- | --- | --- |
| A build took a train that stood at a stop for one just past it, by the last bits of a sum | It was set back to its first stop without its goods, at some builds, and an undo could be refused for it; a program built for testing stopped there | `engine/tests/several_trains.rs`: `a_build_elsewhere_moves_no_train` |
| *Coast to Coast* was offered with silver and bronze | Its medals hang on the answer to a choice, which is never applied: with every condition met the scenario was lost | `engine/tests/rules.rs`: `a_medal_behind_a_choice_is_not_answerable` |
| The goal did not name the rights a town takes that is to be joined to a territory | *Dutchlantis* asked for Munich and Camelot, and nothing said that both lie in closed countries | `rt3play/tests/other_scenarios.rs` |
| Once decided, a scenario's pane said that track did not join the towns | It keeps what the medal asked, done | `rt3play/tests/window_finding.rs`: `a_scenario_that_is_won_keeps_its_conditions` |

The first changes what a game comes to. New games have `boot.trains: 2`; those started before
keep the loss and their digests ([several-trains-v1.md](several-trains-v1.md)).

**Finding places.** At the opening's distance every town in view is named where its name
touches no other; the goal's come first, in large letters. A condition of the goal that has a
place is underlined: a click moves the view there, and the next click to the next place. For a
cargo these are the three places that hold most of it, with loads and price: "1.7 loads of
coffee near Monterrey, $62K each". Where there is none on the map, it says so.

## Declared numbers, for the owner

None was changed. The effect is that on *Germantown*, *Texas Tea*, *Italy* and *Ireland* with
seeds 7, 8 and 9: the mean book value at the end, and which medals differ.

| Number | Germantown | Texas Tea | Italy | Ireland |
| --- | ---: | ---: | ---: | ---: |
| **as declared** | $70M | $83M | $26M | $27M |
| track at $30 a unit, not $70 | $93M (+32 %) | $93M (+13 %) | $25M (−5 %), silver, silver, silver | $30M (+11 %) |
| track at $54 | $83M (+18 %) | $83M (+1 %) | $26M (−1 %) | $25M (−8 %) |
| goods paid as on *Normal*, 1.13, not 1.37 | $50M (−28 %) | $60M (−27 %) | $16M (−37 %), silver, silver, bronze | $18M (−35 %) |
| gathering speed at 2.7 units a tick, not 2 | $87M (+24 %) | $105M (+27 %) | $27M (+2 %) | $33M (+19 %) |
| *American* 4-4-0 in place of the *Planet*, in every year | $78M (+11 %) | $87M (+6 %) | $23M (−11 %), silver, silver, silver | $26M (−4 %) |
| fuel, overhead and salaries at 20 % of revenue (**worked out**, not played) | about $47M (−33 %) | about $58M (−30 %) | about $18M (−32 %) | about $18M (−35 %) |

Medals are named where they differ from the first row, for seeds 7, 8 and 9.

Plays differ by a third with the seed alone, so a change of less than about 15 % of the mean
says nothing.

- **Track.** The original's price is $30 a unit on flat ground, and what was paid averaged $54
  and $56 in two saves ([track-laying-rules-v1.md](track-laying-rules-v1.md)). Ours is $70
  everywhere. **Decided 2026-12-23, "Use original numbers"**: new games have the original's
  ([below](#with-the-originals-prices-394)).
- **The level.** Goods pay as on *Easy* because the start cash is Easy's. A choice of level is
  not built.
- **How fast a train gathers speed**: 2 units a tick a tick for every locomotive. Four saves
  gave 2.5 to 2.9 for one ([train-cargo-v1.md](train-cargo-v1.md)). On lines under 8,000 units
  no train reaches its best speed, so this number decides how often it runs, and a faster
  locomotive changes little.
- **The locomotive.** The window sells the *Planet* in every year. Its `.car` record has 1829
  and 1840, the *Norris*'s 1837 and 1873, the *American*'s 1855 and 1895: they are read as the
  years it is on sale (**inferred** from the values; the rule was not read). In most
  scenarios the original would not sell a *Planet*. **Decided 2026-12-23, "Use original numbers"**: the
  rule is now read, and new games sell the locomotives of the date.
- **Costs that are not charged**: fuel, overhead, salaries; and interest *earned* on
  cash, about 3 % a year and less on larger sums, which would give the rich railways here some of
  it back.
- **The start cash**, $2,720K in every scenario, is that of *Go West!* on *Easy*.

## With the original's prices (#394)

*History: this change without industry.*

**Owner decision, 2026-12-23: "Use original numbers"**, for the price of track and the locomotives
by year. New games beside *Go West!* have both since #394
([locomotives-on-sale-v1.md](locomotives-on-sale-v1.md)). All of the above is of the version
before, and stands as it was. The same player played the same games again; it now picks, for each
line, the locomotive on sale that should bring most, and goes by what its own lines have cost.

**It won a medal in 22 of the 26, where it was 23**: gold in five, silver in four, bronze in
thirteen.

- **The mean book value of the four scenarios with seeds 7 to 9**: *Germantown* $71M (was $70M), *Texas
  Tea* $85M ($83M), *Ireland* $21M ($27M), *Italy* $14M ($26M).
- **Flat country gains, hills lose.** Level track costs $31 a unit in place of $70, and a steep line more
  than it did.
- **Later years lose most.** A *Planet* cost $10K and $6K a year everywhere. The cheapest on sale
  is $40K in 1850 and 1888 ($5K to $15K a year), $100K in 1946 and $200K or more in the 1960s and
  1990s ($10K to $20K). A train hauls no more for it here: power is not modelled, and speed tells
  only on long lines.
- **Out of the player's reach now:** any medal of *Japan Trembles* (it was bronze), where track
  through hills and $200K locomotives earn too little to begin with; *Italy*'s gold, for its $30M of book
  value; *Eastern China*'s silver and *East Coast, USA*'s silver. *War Effort*, *Pacific NW* and *Orient Express* are lost
  as before.
- No number was changed to mend this. Seeds alone move a book value by a third, so a difference of
  less than about 15 % says nothing.

| Scenario | Seed | Before | Book value | Now | Book value | Cash | Trains | Stations |
| --- | ---: | --- | ---: | --- | ---: | ---: | ---: | ---: |
| *Eastern Canada* | 7 | gold in January 1904 | $16.4M | gold in November 1901 | $16.8M (+2 %) | $1.5M | 62 | 34 |
| *Italy* | 7 | gold in November 1966 | $30.0M | silver in December 1970 | $16.7M (-44 %) | $1.9M | 60 | 22 |
| *Rhodes Unfinished* | 7 | gold in July 1919 | $35.1M | gold in May 1922 | $35.1M (-0 %) | $10.9M | 63 | 37 |
| *Louisiana* | 7 | gold in November 1892 | $55.3M | gold in September 1890 | $64.8M (+17 %) | $43.2M | 79 | 56 |
| *Crossing the Alps* | 7 | gold in July 1894 | $32.3M | gold in June 1897 | $23.4M (-28 %) | $12.7M | 56 | 17 |
| *Eastern China* | 7 | silver in December 1983 | $143.1M | bronze in December 1983 | $96.1M (-33 %) | $61.8M | 82 | 84 |
| *Japan Trembles* | 7 | bronze in December 1985 | $11.4M | lost in January 1986 | $2.8M (-75 %) | $0.2M | 3 | 9 |
| *Pacific NW* | 7 | lost in January 1956 | $63.0M | lost in January 1956 | $39.1M (-38 %) | $13.3M | 80 | 39 |
| *Dutchlantis* | 7 | gold in December 2037 | $35.9M | gold in December 2046 | $31.6M (-12 %) | $5.6M | 64 | 47 |
| *War Effort* | 7 | lost in January 1949 | $8.7M | lost in January 1949 | $3.1M (-64 %) | $0.8M | 5 | 3 |
| *Central Pacific* | 7 | silver in December 1875 | $33.2M | silver in December 1875 | $25.5M (-23 %) | $10.4M | 60 | 23 |
| *East Coast, USA* | 7 | silver in December 1855 | $10.8M | bronze in December 1855 | $8.9M (-18 %) | $0.0M | 34 | 19 |
| *South East Australia* | 7 | bronze in December 1975 | $45.8M | bronze in December 1975 | $24.6M (-46 %) | $1.4M | 80 | 25 |
| *South East USA* | 7 | silver in January 1850 | $54.6M | silver in January 1850 | $55.3M (+1 %) | $36.9M | 68 | 37 |
| *Texas Tea* | 7 | silver in December 1918 | $74.9M | silver in December 1918 | $80.1M (+7 %) | $55.5M | 60 | 58 |
| *Argentina Opens Up* | 7 | bronze in December 1909 | $34.1M | bronze in December 1909 | $25.4M (-26 %) | $1.2M | 60 | 79 |
| *Britain* | 7 | bronze in December 1865 | $25.3M | bronze in December 1865 | $21.6M (-15 %) | $11.0M | 60 | 34 |
| *British Isles* | 7 | bronze in December 1854 | $20.8M | bronze in December 1854 | $16.5M (-20 %) | $4.9M | 60 | 37 |
| *Chicago to New York* | 7 | bronze in December 1930 | $80.1M | bronze in December 1930 | $91.8M (+15 %) | $67.3M | 61 | 61 |
| *Germantown* | 7 | bronze in December 1880 | $66.0M | bronze in December 1880 | $72.5M (+10 %) | $42.7M | 61 | 67 |
| *Germany* | 7 | bronze in December 1902 | $29.1M | bronze in December 1902 | $32.1M (+11 %) | $6.8M | 60 | 94 |
| *Ireland* | 7 | bronze in December 1890 | $24.4M | bronze in December 1890 | $23.7M (-3 %) | $10.3M | 60 | 50 |
| *Mississippi Valley* | 7 | bronze in December 1925 | $78.2M | bronze in December 1925 | $59.2M (-24 %) | $27.3M | 61 | 66 |
| *Orient Express* | 7 | lost in January 1914 | $8.0M | lost in January 1914 | $6.6M (-17 %) | $-1.5M | 37 | 30 |
| *Spanish Mainline* | 7 | bronze in December 1901 | $23.0M | bronze in December 1901 | $17.3M (-25 %) | $1.3M | 59 | 37 |
| *Tex-Mex* | 7 | bronze in December 2018 | $61.5M | bronze in December 2018 | $22.9M (-63 %) | $2.5M | 39 | 25 |
| *Germantown* | 8 | bronze in December 1880 | $55.1M | bronze in December 1880 | $60.3M (+9 %) | $30.4M | 60 | 68 |
| *Germantown* | 9 | bronze in December 1880 | $89.7M | bronze in December 1880 | $81.4M (-9 %) | $51.5M | 61 | 68 |
| *Texas Tea* | 8 | silver in December 1918 | $98.0M | silver in December 1918 | $96.9M (-1 %) | $71.7M | 63 | 59 |
| *Texas Tea* | 9 | silver in December 1918 | $74.7M | silver in December 1918 | $79.4M (+6 %) | $58.2M | 60 | 54 |
| *Italy* | 8 | silver in December 1970 | $27.3M | bronze in December 1970 | $13.6M (-50 %) | $0.4M | 57 | 20 |
| *Italy* | 9 | silver in December 1970 | $20.8M | bronze in December 1970 | $12.0M (-42 %) | $1.1M | 36 | 21 |
| *Ireland* | 8 | bronze in December 1890 | $27.4M | bronze in December 1890 | $16.8M (-39 %) | $3.6M | 60 | 50 |
| *Ireland* | 9 | bronze in December 1890 | $30.6M | bronze in December 1890 | $21.9M (-28 %) | $8.8M | 60 | 49 |

All years are in [scenario-plays-market-v1.csv](scenario-plays-market-v1.csv).

```sh
cargo run --release -p rt3play --example play_scenarios -- --csv
cargo run --release -p rt3play --example play_scenarios -- Germantown "Texas Tea" Italy Ireland --seed 8,9 --csv
```

## With fewer trains

The same plays with fewer trains to look after, seed 7. With 15, 21 of 26 still end with a
medal, and 18 with the same one. A quarter of the trains comes to about two thirds of the book
value: trains on the same goods share them.

| | 15 trains | 30 trains | 60 trains |
| --- | --- | --- | --- |
| *Eastern Canada* | gold 1905, $15.0M | gold 1903, $16.2M | gold 1904, $16.4M |
| *Italy* | gold 1969, $30.1M | gold 1966, $30.2M | gold 1966, $30.0M |
| *Rhodes Unfinished* | silver, $31.6M | gold 1920, $35.1M | gold 1919, $35.1M |
| *Louisiana* | bronze, $36.8M | silver, $50.8M | gold 1892, $55.3M |
| *Crossing the Alps* | gold 1910, $42.9M | gold 1894, $34.5M | gold 1894, $32.3M |
| *Dutchlantis* | gold 2035, $24.9M | gold 2038, $36.6M | gold 2037, $35.9M |
| *Eastern China* | silver, $77.0M | silver, $106.6M | silver, $143.1M |
| *Japan Trembles* | bronze, $14.0M | bronze, $15.6M | bronze, $11.4M |
| *Pacific NW* | lost, $55.7M | lost, $60.8M | lost, $63.0M |
| *War Effort* | lost, $6.5M | lost, $7.7M | lost, $8.7M |
| *Central Pacific* | silver, $29.6M | silver, $36.0M | silver, $33.2M |
| *East Coast, USA* | bronze, $12.7M | bronze, $12.2M | silver, $10.8M |
| *South East Australia* | lost, $23.0M | bronze, $40.6M | bronze, $45.8M |
| *South East USA* | lost, $39.2M | silver, $54.3M | silver, $54.6M |
| *Texas Tea* | silver, $48.1M | silver, $61.6M | silver, $75.0M |
| *Germantown* | bronze, $43.1M | bronze, $61.6M | bronze, $66.0M |
| *Ireland* | bronze, $25.7M | bronze, $25.9M | bronze, $24.4M |
| *Argentina Opens Up* | bronze, $21.0M | bronze, $34.2M | bronze, $34.1M |
| *Britain* | bronze, $20.8M | bronze, $28.5M | bronze, $25.3M |
| *British Isles* | bronze, $17.0M | bronze, $20.0M | bronze, $20.8M |
| *Chicago to New York* | bronze, $40.3M | bronze, $57.2M | bronze, $80.1M |
| *Germany* | bronze, $17.6M | bronze, $25.4M | bronze, $29.1M |
| *Mississippi Valley* | bronze, $39.1M | bronze, $56.5M | bronze, $78.2M |
| *Orient Express* | lost, $9.6M | lost, $10.0M | lost, $8.0M |
| *Spanish Mainline* | bronze, $15.3M | bronze, $24.6M | bronze, $23.0M |
| *Tex-Mex* | bronze, $27.8M | bronze, $37.5M | bronze, $61.5M |

## With industry (#393)

*History: this change at $70 a unit and with the* Planet *in every year.*

2026-12-23 · after step 10b-5 ([industry-ownership-v1.md](industry-ownership-v1.md)). The same games
and seeds, the same trains and declared numbers. New is that the player owns industry:

- **It buys what stands** with the money no line wants, best yield first: what earned at least 12 %
  of its price in its last two years, or 8 % where the medal counts industry profit or the railway
  has nothing left to build. The window shows it all: each industry's years and price.
- **It builds what the goal asks for** where too little is made: a factory in the freight cell of a
  station where what it takes in lies, on track to where the goods count. Its trains then carry
  nothing from there to anywhere else.
- It sells what lost money two years running, unless industry profit is asked for.

A second change is not about industry: at the most trains it looks after, a train for the goal now
takes the place of the one that earns least. That, and not industry, won *Eastern China* its gold;
its map forbids industry.

**25 of 26 end with a medal** with seed 7: gold in ten, silver in six, bronze in nine. *Bought* and
*built* are the industries of the whole play.

| Scenario | Before | Now | Book value | Bought, built | Industry profit | Other seeds |
| --- | --- | --- | ---: | ---: | ---: | --- |
| *Ireland* | bronze | **gold**, December 1890 | $54.1M | 59, 0 | $26.4M | 8 and 9: gold |
| *Argentina Opens Up* | bronze | **gold**, January 1905 | $59.9M | 101, 1 | $25.1M | 8: gold, 1902; 9: gold, 1907 |
| *Spanish Mainline* | bronze | **gold**, December 1894 | $31.2M | 45, 0 | $8.6M | 8: gold, 1894; 9: gold, 1892 |
| *Eastern China* | silver | **gold**, February 1969 | $88.2M | forbidden | | |
| *Germantown* | bronze | **silver**, December 1880 (no better here) | $237.8M | 214, 0 | $155.2M | 8: silver, $152.6M; 9: silver, $212.3M |
| *Chicago to New York* | bronze | **silver**, December 1930 | $148.8M | 165, 0 | $77.2M | |
| *Pacific NW* | lost | **bronze**, January 1956 | $116.4M | 70, 18 | | 8: lost; 9: lost |
| *Orient Express* | lost | **bronze**, December 1913 (no better here) | $50.9M | 51, 0 | | 8 and 9: bronze |
| *War Effort* | lost | lost, January 1949 | $9.0M | forbidden | | |
| *Texas Tea* | silver | silver, December 1918 (no better here) | $182.4M | 113, 1 | | 8 and 9: silver |
| *Italy* | gold, 1966 | gold, September 1958 | $30.0M | 30, 0 | | 8: gold, 1964; 9: gold, 1962 |
| *Eastern Canada* | gold, 1904 | gold, September 1907 | $21.6M | 23, 0 | | |
| *Rhodes Unfinished* | gold, 1919 | gold, April 1920 | $37.4M | 59, 0 | | |
| *Louisiana* | gold, 1892 | gold, January 1894 | $92.6M | 87, 1 | | |
| *Crossing the Alps* | gold, 1894 | gold, October 1905 | $97.0M | 55, 0 | | |
| *Dutchlantis* | gold, 2037 | gold, December 2044 | $54.9M | 57, 0 | | |
| *East Coast, USA* | silver | silver, December 1855 | $33.4M | 40, 0 | $20.8M | |
| *Central Pacific* | silver | silver, December 1875 (no better here) | $65.7M | 64, 0 | | |
| *South East USA* | silver | silver, January 1850 (no better here) | $77.3M | 94, 0 | | |
| *Japan Trembles* | bronze | bronze, December 1985 | $23.8M | 19, 1 | | |
| *South East Australia* | bronze | bronze, December 1975 | $86.1M | 79, 3 | | |
| *Britain* | bronze | bronze, December 1865 (no better here) | $40.9M | 57, 0 | | |
| *British Isles* | bronze | bronze, December 1854 (no better here) | $50.3M | 63, 0 | | |
| *Germany* | bronze | bronze, December 1902 (no better here) | $31.2M | 36, 0 | | |
| *Mississippi Valley* | bronze | bronze, December 1925 (no better here) | $156.6M | 175, 0 | | |
| *Tex-Mex* | bronze | bronze, December 2018 (no better here) | $165.7M | 131, 0 | | |

Where the goal is a line or goods, money put into industry is not there for the goal: *Eastern
Canada*, *Rhodes Unfinished*, *Louisiana*, *Crossing the Alps* and *Dutchlantis* came to their gold
one to eleven years later than before. *Italy*, which asks for a book value, came to it eight years
sooner.

**Money by year**, in millions of dollars, seed 7. Revenue is of trains and industry; the last column
is the year the scenario was decided in.

| | | year 1 | 3 | 5 | 10 | 15 | 20 | 25 | last |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| *Germantown*, from 1850 | book value | 4.1 | 8.3 | 12.9 | 33.5 | 59.1 | 95.1 | 146.3 | 237.8 |
| | revenue | 1.6 | 2.9 | 3.5 | 6.7 | 7.6 | 9.4 | 13.7 | 16.4 |
| | of it industry | 0.0 | 0.1 | 0.2 | 0.5 | 2.6 | 6.0 | 10.5 | 13.5 |
| *Texas Tea*, from 1888 | book value | 3.0 | 4.1 | 6.3 | 24.3 | 53.1 | 90.9 | 131.8 | 182.4 |
| | revenue | 1.5 | 0.5 | 2.0 | 5.3 | 8.6 | 11.6 | 9.5 | 10.4 |
| | of it industry | 0.0 | 0.1 | 0.1 | 0.7 | 2.8 | 6.2 | 6.1 | 6.8 |
| *Italy*, from 1946 | book value | 3.7 | 6.2 | 10.6 | 22.8 | | | | 30.0 |
| | revenue | 1.1 | 1.3 | 2.8 | 3.5 | | | | 3.0 |
| | of it industry | 0.0 | 0.4 | 0.5 | 1.2 | | | | 1.2 |
| *Ireland*, from 1865 | book value | 4.2 | 7.9 | 11.0 | 18.9 | 27.3 | 36.9 | 51.0 | 54.1 |
| | revenue | 1.7 | 2.8 | 2.3 | 2.0 | 3.2 | 2.6 | 4.1 | 4.1 |
| | of it industry | 0.0 | 0.0 | 0.1 | 0.4 | 1.0 | 1.8 | 2.6 | 2.8 |
| *Eastern Canada*, from 1893 | book value | 3.7 | 4.3 | 5.4 | 13.4 | | | | 21.6 |
| | revenue | 1.2 | 0.4 | 0.9 | 3.0 | | | | 2.6 |
| | of it industry | 0.0 | 0.0 | 0.0 | 0.1 | | | | 0.5 |
| *Orient Express*, from 1880 | book value | 2.9 | 3.5 | 4.2 | 7.9 | 14.0 | 22.5 | 32.9 | 50.9 |
| | revenue | 0.2 | 0.4 | 0.4 | 0.9 | 2.1 | 3.3 | 3.2 | 4.7 |
| | of it industry | 0.0 | 0.3 | 0.3 | 0.4 | 0.7 | 1.4 | 2.2 | 2.5 |
| *Pacific NW*, from 1930 | book value | 4.5 | 9.1 | 15.0 | 32.2 | 55.8 | 79.0 | 108.8 | 116.4 |
| | revenue | 2.0 | 3.7 | 4.0 | 5.1 | 5.4 | 5.3 | 7.3 | 8.7 |
| | of it industry | 0.0 | 0.0 | 0.1 | 0.7 | 2.4 | 2.3 | 4.7 | 5.4 |
| *War Effort*, from 1941 | book value | 3.5 | 7.6 | 8.6 | | | | | 9.0 |
| | revenue | 1.0 | 2.0 | 0.7 | | | | | 0.9 |

**The scale is the original's.** The recorded *Germantown* play of the guide ended with $216.1M of
book value and $145.7M of industry profit. The script came to $237.8M and $155.2M, $152.6M and
$93.6M, and $212.3M and $130.8M. Nothing was fitted to that.

### *War Effort*: why it could not be won here

**It can since `first_loads` 1** (2026-12-28, [standing-railways-v1.md](standing-railways-v1.md)). What follows is of the games before.

The note above, *industry*, was wrong. **The map itself forbids building and buying industry**, as
it forbids stations, track and trains, and it turns money off (`RT3.lng` 2544 to 2563; 26 of the
words that hold such conditions are set). It is a game of its own kind, of operations only:

- Its railway, its stations and its trains **stand on the map**; this engine does not load them.
- Each building gives **a number of loads that the map says, once** (object `+0x391`, read by
  `0x004101e0` while the word `+0x4af7` is set): its six munitions factories 30 loads of ammunition,
  its five weapons factories 26 of weapons. Here those factories work by the
  market, get no steel, and make nothing.
- No goods move by themselves (`0x00450030`), so all prices stay equal, and a train takes what its
  stop asks for whatever it is worth. Here a train only takes what gains.

So gold's 15 loads of ammunition and of weapons are there in the original and not here. What is
missing is that mode, not industry. Until then nobody can win it in this version.

### *Pacific NW*: won for bronze, and what the rest takes

Bronze asks for 100 loads of furniture and 70 of meat in Seattle; it got 145 and 264. Silver asks for
150 and 130, five loads of furniture more. The furniture came from fifteen factories the player built
from 1934 on, at 3 loads a year each at most. Two other seeds came to 44 and 6 loads: their lumber
lies farther away, and it is lumber that is short, not money.

Gold also asks for 300 loads of livestock out of the United States; 43 came. Livestock is worth
nearly the same everywhere, and a train takes the cargo that gains most. In the original the player
chooses what a car carries.

## Not looked at

- *Go West!* keeps its one train and its declared fares, and the player does not play it.
- Three seeds are few. A result can change with any change of the engine; only two plays are
  pinned (`rt3play/tests/player.rs`).
- **A long game opened slowly** and is quicker since #391. *Germantown* with 1,400 orders and
  60 trains took 119 s to open on a machine of 4 virtual cores and takes 30 s. Every order in
  the log is still checked against its digest, each of about 8 MB of state; the hashes are
  now taken on the other cores, and the track is walked once for a build, not once for each
  train. What is left is the 31 years of the simulation and the hashing, which runs near
  what plain code can (281 MB/s). A processor's own instructions are about five times as
  quick, but need a library or `unsafe`, which the founding decisions rule out in `engine`
  and `rt3-kit`.

## Reproduce

```sh
export RT3_HOME=...           # the installation
cargo run --release -p rt3play --example play_scenarios -- Germantown "Texas Tea" --seed 7,8 --years --goods
# The CSV: every offered scenario with seed 7, then four with three seeds more.
cargo run --release -p rt3play --example play_scenarios -- --csv
cargo run --release -p rt3play --example play_scenarios -- Germantown "Texas Tea" Italy Ireland --seed 8,9,10 --csv
cargo test -p rt3play --test player --test window_finding
```

The tables of this file above *With industry* need the version of #387; the command gives those of the
section itself.

All 26 take four minutes on 4 virtual cores, four at a time; one alone takes 5 to 60 seconds. `--diary` says what
the player did and when, `--save <a private directory>` keeps the game for the window.
