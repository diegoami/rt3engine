# A player who has lost their company

2026-12-31, for [#764](https://github.com/diegoami/rt3engine/issues/764). What the original does, **measured in the running game** and in saves of it. rt3engine does so since `money` 6 ([below](#in-rt3engine)); before, the scenario was lost there ([mergers-v1.md](mergers-v1.md)).

## What the original does

| | How it is known |
| --- | --- |
| **The game goes on, and the scenario is not lost by it.** The outcome in the save stays open | *Germantown*: dismissed after the warning of 1861; seven saves from September 1863 to July 1865, all with an open outcome |
| **The purse stays, and earns interest.** The shares stay too, those of the old company among them | the same saves: $56,020 to $57,401, 2,000 shares |
| **The old company goes on without a chairman.** Its trains run and its cash changes | the same saves: $238,297 to $324,665 |
| **The map judges on by its own rules.** *Germantown* is lost as 1881 begins, for anybody who has no medal by then | a copy of such a save was run on from May 1864 without a company: open in December 1880, lost on 1 January 1881 at 0:00. The clock ran on after it too |
| What the shareholders thought of the player goes with them, as a reputation | the player's `+0x28d`: −34 there |
| **Another company can be founded, where the map allows a second one.** Then *Start New Company* is at the end of the list of companies. *Germantown* bars it, and it is not in the list | seen, with a copy of such a save, once as it is and once with the bar taken out (`+0x4ad7`) |
| **One can stand for the chair of another company,** also where founding is barred, with a tenth of the shares as ever | done in *Germantown* with 17,000 of the 33,000 shares of *Toledo & Lansing* put into the hands of such a player: all other investors were against, and the vote carried. Purse and shares stayed. The reputation became the performance in the new chair, −34, with a salary of $10,000 and 1864 as the first year; so it does after a founding |

**The bar on a second company** is on 21 of the 41 maps. 18 let a player found again: *Coast to Coast*, *Crossing the Alps*, *East of Mississippi*, *Eastern Canada*, *France*, *Germany*, *Go West!*, *Mexico*, *Mississippi Valley*, *New Beginnings*, *Orient Express*, *Pacific Coastal*, *Pacific NW*, *Russia*, *South East Australia*, *South East USA*, *Spanish Mainline*, *Texas Tea*. *Southern Pacific* and *War Effort* do not have this bar, and bar every founding (`+0x4ad3`).

## A founding late in a game

With $500,000 put into the purse of the copy, in May 1864:

| | |
| --- | --- |
| The window offers of one's own | $540,000: the purse and what can be borrowed on the shares |
| and of the investors | $3,500,000: for a dollar 6.6 of theirs, not 10. That is (100 − 34) / 100 × 10, to $100,000 (`0x00476950`). It is never under 0.5 |
| The company | number 6, 80,000 shares at $50.5 first, $4,000,000 in cash, 11,000 shares of the founder |
| The purse | −$50,000. The 2,000 shares of the old company are kept |
| What *Germantown* gives at the founding, $500,000 | not a second time |

They are what the formulas of the first founding give ([found-a-company-v1.md](found-a-company-v1.md)).

## In rt3engine

Since `money` 6 (2026-12-31), for new games of maps and of saves. A game kept with an earlier version ends as before.

- **Nothing is lost with the company but the company.** The scenario is judged on, the clock runs, purse and shares stay and the purse earns interest. The old company goes on as one without a chairman, or is wound up.
- **`found-company` can be given again,** once one has no company: with the purse and what can be borrowed on the shares, from $80,000 on, where the map allows a second company. The investors go by the reputation: `Session::reputation`, `rt3_kit::companies::Range::outside_for`. The events of a founding are gone through; those that are done do not come again.
- **The vote for another's chair** ([mergers-v1.md](mergers-v1.md)) is open too, with the reputation in place of what one's own shareholders think.
- **The player's company in the scenario's conditions:** while there is none, the old one counts as one that no person runs.
- **What is open to them** is in one place: `Session::without_a_company` has since when and how, whether they may found and whether the map bars it, for each company what can be said of a vote for its chair and why it cannot be called now, and whether shares can be dealt in. `rt3ctl` reports the same as `without_a_company`, with the sums that `found-company` takes, for whoever plays by the reports alone.
- **Declared:** a company that was wound up is replaced by the new one in the player's place; its track can be bought as that of any other.
- **The windows:** the news say what is left to do, and the line above the map says that one runs no company. **There is no window for a founding yet.** Until there is one, a player at the window can only sit out the scenario, load a save, or call for a vote.

**The scripted player and the bot** play as before: a play ends with its company, and where plays are counted it is a loss. The scenario's outcome is *pending* then; the play says *lost its company in December 1880* (`Play::ended`, and `finish.scenario` of an experiment, with `finish.result` *loss* and `company_lost_on`). The five plays that a test holds came out the same.

Tests: `a_player_without_a_company_founds_another`, `a_poor_player_founds_none_and_a_kept_game_ends` (`crates/engine/tests/mergers.rs`), `a_player_without_a_company_takes_the_chair_of_another`, `a_dismissed_player_founds_beside_others_where_the_map_lets_them` (`chair.rs`), and the original's numbers in `a_second_company_is_founded_by_the_founders_name`.

**Six maps do not forgive it:** *California Island*, *Dutchlantis*, *Italy* (from 1948), *Orient Express* (from 1881), *Poland* and *Third Republic* (from 1876) lose the scenario by an event of their own where the player runs no company ([goals-in-full-v1.md](goals-in-full-v1.md)). The window says so in the briefing. **Four of them look at it as a year begins: the turn of the year that takes the company loses the scenario too, here at least.** *Orient Express* and *Third Republic* look each month, and the window says that a month is left. The moment of the dismissal against that event was not held against the original.
