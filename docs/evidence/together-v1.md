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
| a line, an industry | the best new line that can be paid, and the best industry, where none of the others is one: also where the bot would not think it worth its price, with its honest figures | always, if there is one; at most four choices beside *wait* |
| wait | nothing now; it can be asked again next month, and after the second time in a row in half a year, unless its figures changed by a fifth | always there |

Lines, further trains, stations at industry and industry stand beside each other in one question. What goes as a group (trains that are sent elsewhere, old locomotives, idle track, shares and dividends) is taken as the bot would do it, or left.

**What is taken is ordered at once,** and the bot thinks of the next question only after it: a line that was taken lies there meanwhile. Who lets the clock run then does without the rest of the month.

**The first choice and *wait* come at once,** and the others one by one, each after those that are there, so that one can read and answer meanwhile.

**How much is asked** is one choice of three, and what is not asked the bot does by itself and says:

- **the large things,** the first at every start: a new line, the company's first industry and any that is built or sold, rights, another company, a loan, going bankrupt, what the map asks, and what costs more than a quarter of the cash there is, other industries among it. Where a month's money goes, loan, lines, trains, second tracks and industry together, is **one** question here: the first choice is all that the bot would do with it, told thing by thing. Any other choice is done alone, and no more of that money is spent this month than it shows.
- **everything,** each step by itself;
- **what the medal hangs on:** what it asks for beyond money, what the map asks, and the large things while there is no cash left.

**Who does what** stands beside that, for each area: the bot without a word, the bot after asking, or the player alone. What the player does alone the bot never orders, whatever it would be for: that is held at the one place through which all of its orders go. So it neither buys industry where that is the player's nor shows any beside a line. Two things are to be known: a new line comes with its first train, also where further trains are the player's; and it builds a station to look and takes it back on the same day, also where lines are the player's.

**A change** (locomotive, cars, cargo, number of trains, size of the stations, a second track, other ends) is reckoned anew by the same rules with what is fixed, and tried, before it is shown.

**No** means none of these for a year, or for three months where a medal hangs on it or it is a loan; and the month is thought on from there. **The player's own orders** reach the bot by the game's log, to the tick: it weighs anew, and a train that the player buys or sends is theirs until they give it to the bot. **An answer to a question that is gone** changes nothing.

**It can be written down and read again** at any question, and comes back to the same one.

**It tells nothing that nobody can know yet.** Dice that fall later are not told, nor how a vote would end, what a map gives for a line as it is laid, what it asks because of a step, or how far one's own purchases move the price of a share. What a person can find out on the same day by building and taking back is told.

**What it does not do yet:** only what is asked about money in lines and industry has several choices; the other steps have the bot's own and *wait*.

## What has to hold

*Written before the games of it were played.* 34 maps, seed 465, which nothing was played with:

1. The bot alone ends in the same digest before this change (8b37fe24) and with it, in all 34.
2. The same games with every first choice taken from outside, as a window would, end in that digest too, in all 34; and each month the bot's own copy is the game. At every question the bot is made again from what it wrote down, and asked again as if all dice that have not fallen yet fell otherwise: the proposal is the same in every field, and so is what one change would make of its first choice.
3. All that in each of the three settings for how much is asked. With *the large things* there are four to six questions a year, in the one in the middle, or fewer.
4. In each area that is the player's alone there is no order of the bot, over some years, and there is one where it may: a test.
5. Somebody who takes, changes, refuses and waits as dice fall, and gives orders of their own in between, never brings an order that the game refuses, nor a copy that is another game.

Games were played before, to build it, with seeds 441 to 464, and some forty with seed 465 on states that were changed afterwards, by what was asked for and not by what they showed: those games are played anew.

## What came out

**1 to 3 hold.** 2027-01-02, d055fa24 beside 8b37fe24, 34 maps, seed 465 ([table](together-v1-seed-465.tsv)). Of each map five games were played: the bot alone before the change and with it, and every first choice taken from outside in each of the three settings. **All five end in the same digest, on all 34 maps.** With the large things, at each of the 2,487 questions the bot was made again from its memory and asked as if all later dice fell otherwise, and the question was the same in every field.

| Questions a year | The large things | Everything | What the medal hangs on |
| --- | ---: | ---: | ---: |
| the map in the middle | **2.9** | 9.5 | 0.3 |
| the fewest | 0.5 | 1.5 | 0 |
| the most, *Russia* | 7.0 | 20.9 | 3.5 |
| in all 34 games | 2,487 | 7,557 | 498 |

With the large things nine questions in ten are of where a month's money goes. There 2.9 choices stand beside each other in the mean, *wait* among them.

**How long one waits,** on four cores with four games at a time: for the first choice 0.3 s in the middle with the large things, 0.1 s with everything. Nine in ten took no more than 1.1 s on the map in the middle. **The longest was 38 s,** in *Chicago to New York*, and 26 s in *Rhodes Unfinished*. With everything, where such a question is a single step of the bot's own, these are as long: it is its own thinking, and not the other choices.

**How it came to these games.** A first trial, on 9e509984, was stopped for what was asked for meanwhile (how much is asked). 28 of its 34 maps were whole by then, and held. Since then the code was changed three times more, once for a fault, and the trial begun anew each time, so that the numbers here are of one state for all maps.

**4 is a test** (`what_the_player_does_alone_the_bot_never_does`), and holds.

**5 found a fault,** on two of the 34 maps, and it is mended: a No to a month in which a station would be built and a second train sent there brought the program down. Played anew with that mended (cfa4f890), on the 34 maps with the large things and seed 465, and with everything and seed 466: 68 games, 5,351 first choices, 1,276 others, 435 changes, 838 times No, 858 times *wait* and 2,541 orders of the player's own, and nothing refused by the game nor any copy that was another game.

## Does it cost that the rest of a month's money lies?

A game won together with the large things ended with a silver where the one with *everything* had a gold, and it was thought that the rest of the month's money, after another choice than the bot's, was missing. **Measured before it was decided** (2027-01-02): six maps, seeds 467 and 468, somebody who takes another choice in every fifth question, if there is one beside *wait* ([table](together-rest-of-the-money-v1.tsv)).

| 12 games each | Points | Questions a year |
| --- | ---: | ---: |
| everything | 27 | 10.8 |
| the large things, and the rest lies until the next month | **33** | 3.3 |
| the large things, and the rest is asked about in the same month | 30 | 3.2 |

**No sign that it costs,** so it stays as it is: nothing is spent beyond what was chosen. Twelve games prove no order of the three. And who is asked more often takes another choice more often too, one in five: that, and not how much is asked, can be what *everything* lacks here.

**What did come of that game:** the best line and the best industry beside the bot's own choice may use what is put by for the medal now, as the bot itself may, and say so. Until then there was often none.
