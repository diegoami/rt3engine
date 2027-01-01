# Playing together with the bot (v1)

*The owner, 2027-01-01: the bot proposes and the player approves, makes moves of their own, and lets the bot go on; it offers several options to pick from, and the player can nudge it.* ([#776](https://github.com/diegoami/rt3engine/issues/776)) This is its first stage: what the window will stand on, without a window. The code is in `crates/rt3ctl/src/player/together.rs`, `choices.rs` and `month.rs`.

## How it works

**The month is a list of steps:** rights, what the map offers, each condition of the medal, trains, other companies, a loan, four times where to put money, second tracks, a wire, industry, shares and debts. Alone the bot takes one after the other. Beside a person it does each step on a copy of all it knows first. **What that orders is the first choice; a step that orders nothing asks nothing.** Who takes the first choice gets that very copy. So the bot that proposes and the bot that plays are the same code, and not two that have to be kept alike.

**Beside the first choice** stand others of another kind, each tried on a copy, so that nothing is shown that the game would refuse on that day:

| Kind | What it is | Since when it is another (*declared*) |
| --- | --- | --- |
| most profit | brings more in a year than the first | 15 % more |
| cheapest | costs less than the first and is worth it | 30 % less |
| for the medal | does most for what the medal lacks: towns, miles, profit of industry, loads of a cargo | another thing than the first |
| next best | the next best for its price, where there is none of these | |
| wait | nothing now; it can be asked again next month | always there |

Lines, further trains, stations at industry and industry stand beside each other in one question. What goes as a group (trains that are sent elsewhere, old locomotives, idle track, shares and dividends) is taken as the bot would do it, or left.

**A change** (locomotive, cars, cargo, number of trains, size of the stations, a second track, other ends) is reckoned anew by the same rules with what is fixed, and tried, before it is shown.

**No** means none of these for a year, and the month is thought on from there. **The player's own orders** reach the bot by the game's log, to the tick: it weighs anew, and a train that the player buys or sends is theirs until they give it to the bot. **An answer to a question that is gone** changes nothing.

**What it does not do yet:** it is not kept with a saved game, so it begins anew when one is loaded, and a No is forgotten then. Only what is asked about money in lines and industry has several choices; the other steps have the bot's own and *wait*.

## What has to hold

*Written before the games of it were played.* 34 maps, seed 465, which nothing was played with:

1. The bot alone ends in the same digest before this change (8b37fe24) and with it, in all 34.
2. The same games with every first choice taken from outside, as a window would, end in that digest too, in all 34; and each month the bot's own copy is the game.
3. Somebody who takes, changes, refuses and waits as dice fall, and gives orders of their own in between, never brings an order that the game refuses, nor a copy that is another game.

Six games were played before, to build it: *Ireland* 441, *Central Pacific* 442 and *Tex-Mex* 464 held in 1 and 2, *Dutchlantis* 461 in 1.
