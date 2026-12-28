# Renewing locomotives, caboose and dining car: what the bot could do with them (v1)

2026-12-28, #554. **Thoughts for a version 9. Nothing here is built, and no game was played for it.** The orders are there: `replace-locomotive` ([several-trains-v1.md](several-trains-v1.md)) and `add-cars` ([caboose-v1.md](caboose-v1.md)).

## A new locomotive on the train that is there

**What it does now.** Once a year, in July, each locomotive of eight years or more is weighed against what is on sale (`renew` in `player.rs`). If another saves or brings more than it costs, spread over seven years, the bot buys a **new train** for the same line and retires the old one.

**What that costs beside the locomotive,** which has the same price either way:

| | Buy and retire | Replace |
|---|---|---|
| What is aboard | lost, unpaid | stays, and is paid on arrival |
| Where it goes on | from its first stop | where it is |
| The train's own account | begins anew: for a year and a half the bot does not judge it | goes on |
| What the player told it to carry | told again, where a goal asks for a cargo; nothing else | stays |

**So replacing is the better order wherever it is allowed,** and it is refused only for a train that is broken down, on a map that bars it, and for an electric locomotive where the wire is not all the way. Then the bot would go on as now.

**The first form, to be tried alone:** the same trains on the same day by the same reckoning, with `replace-locomotive` in place of the two orders. The number of cars stays then, where a new train gets those that are best now; if the best number is another, it buys as before.

**A second form, only if the first holds:** the age of eight years goes. It was a guess for a time when a renewal cost a load and a year of knowledge. What is left is the reckoning itself: whether another locomotive saves more than its price over seven years.

**What it can be worth.** What the train has aboard at each renewal, and the time to the first stop. Not counted yet. That is little beside what decides a medal, so a trial by medals alone would say nothing; see below.

## Caboose

It halves the danger of a breakdown, takes the place of a car and weighs 7 to 53 tons by the year. A train that breaks down stands for a while; of a locomotive over three years old 9.8 to 14 % of the breakdowns are crashes, and the train is gone.

- **For it:** what a year's breakdowns cost, in time that stands still and in trains that are lost, halved.
- **Against it:** one car of up to eight less, and more weight for the other seven.

The two can be reckoned from what the window shows only if the bot counts its own breakdowns and crashes by the age of the locomotive. **It does not do that yet, and nobody has counted them here.** That comes first, as a measurement: breakdowns and crashes in a train's year, by its age, over the games that are on record. By the rule alone the caboose should pay on old locomotives that run with fewer than eight cars, and not on new ones.

## Dining car

Passengers pay 1.2 times as much, nobody else does. It takes a car's place.

- A train that is not full loses no car by it: it pays wherever 20 % of what passengers bring is more than the fuel for its weight.
- A full train of eight loses an eighth of its load. If all of that is passengers, 7 cars at 1.2 are 8.4 for 8: a gain of 5 %, before its weight. With one car of goods among them it is 2 to 3 %.

So: **where passengers fill at most seven cars and make most of the fare.** The bot knows both from the train's receipts (`TripReceipt::cargo`), stop by stop. This is the only one of the three that brings money from the first trip on, and the one I would try right after the first form of the renewal.

## How each would be judged

One at a time, against the version in use, on seeds that nothing was played on, conditions written before:

1. **that it does what it is for,** by a figure of its own in the game's result, as with the cities' bonuses: loads lost at a renewal; passengers' fare for each trip; breakdowns and crashes in a train's year;
2. **the guard:** medals worse in no more than two pairs more than better, points no more than 3 % fewer, no more than one company more lost;
3. **the same digest** wherever the rule cannot act.

## What I would do first

1. The renewal's first form: the smallest change, and by its nature no worse.
2. The dining car.
3. The count of breakdowns, and the caboose only after that.
