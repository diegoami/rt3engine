# Evaluating a map's own rules (v1)

2026-12-23 · [#372](https://github.com/diegoami/rt3engine/issues/372) · step 10b-1
of the [capability matrix](../scenario-capability-matrix.md). Implemented as
`engine::rules`. Claim level: the evaluation follows the original's evaluator as
read in [scenario-events-v1.md](scenario-events-v1.md); **no original game was
run**. *Go West!* follows since #388 (owner decision,
2026-12-23); its older games keep the declared objective of milestone 10
([m10-objective-v1.md](m10-objective-v1.md)).

## What it does

`Rules::evaluate` takes a moment (the end or the beginning of a week, month or
year, a build, the start), the session's `Facts` and the `State` of the rules. It
goes through the map's events in the original's order and

- tests each for every territory, company and player its measures and filters
  call for, companies last first, as `0x004323a0` does;
- folds the conditions from left to right;
- gives the first medal or the loss, sets variables, and marks one-time events;
- hands every other effect to the caller as a `Change`.

Dates, ids and variables are its own. Everything else is asked of the facts.

**A fact that is not known is not false.** A rule that hangs on it does not hold and
is listed in `State::unanswered`. An *and* with a false part, or an *or* with a true
one, is still answered. `Rules::needs` says beforehand which measures a medal hangs
on, through the variables too, so a scenario can be told apart that this version
cannot judge.

## Declared

- Up to version 5 a choice is reported and none of its answers is applied. Since version 6 it is asked
  and answered ([scenario-effects-v1.md](scenario-effects-v1.md), #397).
- `highest` and `lowest` were not handled at first. **Since #429** they are (`extreme` in `engine::rules`): a company is compared with
  every company, a player with every player. They stay unanswered about a territory, and in a game whose facts do not know everybody. No medal of the three scenarios below uses them. A variable that is
  set for a time is taken back since version 6.
- A comparison with a present value is unanswered. No shipped map has one.

## In a session (#374)

A new game of a version-9701 map that gives medals takes the map's events as its
rules; the checkpoint records `rules: 1`. Games made before have none and resume to
their old digests. *Go West!* had milestone 10's objective until the owner's
decision of 2026-12-23 (#388); a new game of it is judged by the map too.

- **Moments.** A month has four weeks. At a month's end the order is week, month and
  year end by the date that ends, then year, month and week beginning by the next. A
  build is judged at once ([since version 10](#when-a-build-is-judged) as time goes on), and the scenario's start when the session starts.
- **Facts it has:** the date, cities joined by track, the company's cash, and that one
  human runs the one company. *Joined* means two different stations, one serving each
  city, on track that hangs together; no train is needed.
- **Everything else is unanswered**, the number of companies included: no rival is
  simulated. `can_judge` tells the medals apart, and `rt3ctl` prints them as
  `not_judged`.

**What could be judged with these facts** (the company's accounts came next,
[company-accounts-v1.md](company-accounts-v1.md)): all of *Eastern Canada*; silver and bronze of *Crossing
the Alps*; bronze of *Britain*, *Central Pacific*, *Chicago to New York*, *Coast to
Coast*, *Eastern China*, *Italy*, *Louisiana*, *Mississippi Valley*, *Orient Express*,
*Rhodes Unfinished* and *Spanish Mainline*. The launcher offers these but *Rhodes
Unfinished*, whose loss cannot be judged either (*Central Pacific* shares that and is
offered). *Pacific Coastal* does not start: its map is of an older version.

**Since version 3** ([train-cargo-v1.md](train-cargo-v1.md), #381) the facts have the loads
hauled, by cargo or in all, by the company and in the game, this year and since the
start, and the number of cities connected. Loads count in whole ones, as the original
rounds them down (`0x0042e580`): 49.9 is 49. Passengers, mail and troops are not carried,
so a rule that counts one of them is not answered, and one that counts all loads gets the
freight alone. What each scenario now has is in
[*What can be judged*](#what-can-be-judged).

**Since version 4** ([territory-rules-v1.md](territory-rules-v1.md), #385) they have loads
and revenue by territory, the company's rights and track between a territory and a town or
another territory; and an event that gives or takes the rights in a territory does so.

**Since version 5** ([industry-ownership-v1.md](industry-ownership-v1.md), #393) they have the
profit of the company's industry, this year and since the start. *Go West!* keeps version 4.

**Since version 6** ([scenario-effects-v1.md](scenario-effects-v1.md), #397) the events of a moment are gone
through one after another and stop at a choice until it is answered; what one does holds for the next, rights
included; events *after a choice* follow; and what lasts for a time is taken back.

**Since version 7** ([express-v1.md](express-v1.md), #399) passengers, mail and troops are hauled and counted, each by
its name and all among the loads. *Go West!* keeps version 4.

**In the window** the bar names the two towns to join next, the nearest pair that is
not joined; the pane lists each line with a lamp; the briefing says what each medal
takes and which cannot be won.

**What still differs from the original in these scenarios:** other
companies found others and lay lines since #431 by the engine's own search for a way ([rivals-building-v1.md](rivals-building-v1.md)), and nobody can buy one; some effects of events have nothing to act on
([which](scenario-effects-v1.md#not-applied-and-why)).

## What can be judged

**With version 5** (#393) these have more than the table below, which is of version 4: every medal
of *Argentina Opens Up*, *Chicago to New York*, *East Coast, USA*, *Ireland* and *Spanish
Mainline*, and silver of *Germantown*. *Mexico*'s gold and bronze too, which are all it has; it is
not offered yet.

Of the 40 maps that start, with the facts of version 4. **Bold** is new with it.

| Scenario | Medals |
| --- | --- |
| *Eastern Canada*, *Italy*, *Rhodes Unfinished*, *Louisiana*, **Crossing the Alps** (gold), **Eastern China** (gold, silver), **Japan Trembles**, **Pacific NW**, **Dutchlantis**, **War Effort** | all |
| *Central Pacific*, *East Coast, USA*, *South East Australia*, *South East USA*, **Texas Tea** (silver) | silver and bronze |
| *Argentina Opens Up*, *Britain*, *British Isles*, *Chicago to New York*, *Germantown*, *Germany*, *Ireland*, *Mississippi Valley*, *Orient Express*, *Spanish Mainline*, **Tex-Mex** | bronze |

The launcher offers these and *Go West!*. *Third Republic* (bronze) and *Poland* (silver)
can be judged too and are not offered: their medals hang on what has not been looked at in
play. *Central Pacific*'s gold and *Russia*'s and *Alternate USA*'s medals count troops, which are carried since #399: all of them
can be judged now.

**Correction (2026-12-23, #387).** *Coast to Coast* was listed with silver and bronze and
offered, and *Mexico* was said to have a silver. Their medals ask for a variable that only the
answer to a choice sets, and no choice is applied yet, so they cannot be won.
`Rules::answerable` now follows the variables back to such a choice and says so, and the
launcher no longer offers *Coast to Coast*. **Since #397** its choices are asked, all three of its medals can
be judged, and it is offered again. *Mexico* has no silver either way.

**Judged is not within reach.** What a script reached in each offered scenario, with the money
by year, is in [scenario-plays-v1.md](scenario-plays-v1.md).

**Since version 8** ([money-and-shares-v1.md](money-and-shares-v1.md), #403) a game with costs knows the player's cash,
shares and net worth, total assets, debt, and the revenue and profit of the year. Every medal of *British Isles*,
*California Island*, *Mississippi Valley*, *New Beginnings*, *Poland*, *South East Australia* and *Texas Tea* can be judged in
one. A sandbox has no money and judges them as before.

**Since version 9** ([speeds-and-lines-v1.md](speeds-and-lines-v1.md), #411) the facts have the company's average speed of all it hauls, of
express and of freight, its miles and pieces of track, the last by territory too, and how many territories it joins. 14 medals more
can be judged with costs: gold and silver of *Germany*, *Orient Express* and *Tex-Mex*, silver of *Britain*, gold of *South East USA*, and every one
of *East of Mississippi* and *State of Germany*. What still cannot be ([version 12](seven-maps-v1.md#the-electricity-of-france) counts the electricity):

| Scenario | Not judged | It asks for |
| --- | --- | --- |
| *Britain*, *Germantown* | gold | the number of companies: chairmen could still found some, which is not built (#429) |
| *Third Republic* | gold | the highest net worth of all players, for the same reason |
| *France*, before version 12 | every medal | electricity |
| *Greenland Growing* | every medal | seeded land |

*Southern Pacific*, whose medals ask for the highest of all companies, can be judged since #429.

### When a build is judged

2026-12-26, for [#576](https://github.com/diegoami/rt3engine/issues/576). The gold of *Eastern Canada* (event 5) asks at trigger 6, *track or station placed*, whether *Montreal* is joined to five
towns, by anybody's track (condition 863). Three of six plays by the script won it with *Montreal* and *Boston* not joined: a line was laid between them and taken back by the next order,
at the same tick, and the rules had looked in between. The list of links in the window was right, and **the award was wrong**.

**In the original** (1.05, static; no game was run for it) laid track raises the trigger only when it is there to stay. `0x004a3db0` frees the list that *Undo* goes by, and after that raises trigger 6, if any
of what was laid is left. It is called

- as the track pane is left (`0x0050db10`), and as the bulldozer is taken up in it (`0x0050d7ed`);
- where a computer's company has laid a line to a town (`0x00402cb0`, from `0x004046a0`): **if the line fails it is taken back (`0x004a3ec0`) and no trigger is raised; if it holds it is made
  permanent, and the trigger follows** (`0x00404564`). That is what the script does, and it wins a computer nothing;
- after the track that a station brings with it (`0x00480d1c`, from `0x0040ef10`), and after a line that came as an order in a record (`0x0046f0a0`, inferred: a game of several persons).

A station that is set raises the trigger for itself, at once, and *Undo* does not reach it (`0x0040ef10`). A company that is bought raises it at once (`0x00427e20`).

**In the engine, since version 10:** the rules look at what the player placed **as time goes on**: with the next tick, by the date and the day on which it was placed, and before what a week or a month brings.
What is taken back before that is not looked at. A bought company is looked at at once, as before. A game with a lower version, and *Go West!* (version 4), judge at once, to the same digests.

- **Declared:** a tick stands for leaving the pane, since the engine has orders and no pane. So a medal comes when the game goes on, not while it is paused; and a station, which can be undone here, waits as track does.
- **Declared:** *Undo* still reaches what was looked at. A medal won by a line stands if the line goes later, as in the original where it is bulldozed.
- **A line that another company lays and keeps** is looked at in the moment it is laid, in a game with `rivals` 8 (#538). A map whose condition counts anybody's track can be won by it. Before, it raised no trigger.

By the script, on *Normal*, with version 9 and 10; *joined* is what the window says at the end of *Montreal* and *Boston*:

| Seed | Version 9 | Joined | Version 10 | Joined |
| --- | --- | --- | --- | --- |
| 7 | gold in August 1900 | yes | the same | yes |
| 8 | gold in July 1897 | **no** | gold in February 1898 | yes |
| 9 | gold in March 1897 | yes | the same | yes |
| 13 | gold in December 1897 | **no** | gold in April 1898 | yes |
| 15 | gold in June 1898 | yes | the same | yes |
| 16 | gold in December 1896 | **no** | gold in September 1897 | yes |

**Other maps.** Only *Eastern Canada* gives a medal at trigger 6 itself. On 20 more offered maps an event at that trigger sets a variable for a line that is there, which stays set, and a medal may ask for it
(`cargo run -p rt3-kit --example scenario_events` lists them). So golds on record there can have counted a line that was taken back; which did was not looked into.

The issue has seeds 9 and 15 too: it was of a version before the levels of difficulty and `trains` 4, and of another controller. Tests: `track_that_is_taken_back_at_once_wins_nothing`,
`track_counts_for_the_day_it_was_laid`.

## Checks

`crates/engine/tests/rules.rs`. Six tests use authored events and need nothing. Three
read the installation's maps and give authored facts:

| Scenario | Checked |
| --- | --- |
| *Go West!* | gold at the end of December 1855, silver at the end of 1856 and 1860, bronze at the end of 1861 and 1865, nothing at the end of 1866; the loss in January 1866 and not in January 1865 |
| *Germantown* | gold in 1872 with one company and not with two; silver and bronze only with 30 years elapsed; each threshold; gold unanswered when the number of companies is not known |
| *Texas Tea* | gold in any week; each of cash, 49 and 50 loads of oil, 29 and 30 of coffee, and net worth; silver and bronze only at the end of 1918; coffee from elsewhere does not count; the loss in January 1919 |

```sh
cargo test -p engine --test rules
```

In a session: `crates/engine/tests/session_rules.rs` (authored rules: the moments,
track alone, the loss, digest, reset, replay),
`crates/rt3ctl/tests/playthrough_eastern_canada.rs` (won in January 1893 and lost as
1918 ends, through the session pair; an older game's digest) and
`crates/rt3play/tests/other_scenarios.rs` (each scenario offered, and *Eastern Canada*
won with the mouse by what the window says next). With goods:
`crates/engine/tests/carriage.rs` (49 and 50 loads, an older game that does not learn the
measure, troops unanswered) and `crates/rt3ctl/tests/playthrough_loads.rs` (*Ireland* and
*Louisiana*). That run found a 45 degree corner
refused for a rounding of 5e-12, which is mended.
