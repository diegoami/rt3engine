# Ten years of the original, played by our bot (v1)

2026-12-28, [#737](https://github.com/diegoami/rt3engine/issues/737). By [the mirror](../mirror-protocol.md), Track E's adapter in the original 1.05, the bot of 21e55edc (version 8). *South East USA*, *Normal*, from 1 January 1835 to 28 December 1844: 120 turns, without a hand on it. The files are private, on Drive under `experiments/trials/mirror-2026-12-28/seusa-ten-years/`. **One game. It proves the way across, and nothing of how well the bot plays.**

## What came of it

| | |
| --- | --- |
| Turns | 120, some 6 seconds each: 3 for the bot, 1 to 3 for the month |
| Orders that a save can show | 20 of 20 stand there, by `mirror check` of every turn |
| The line Baton Rouge to Lafayette, along the bot's points | $280,684 there, $274,089 here |
| Cash a month on, forecast from each save | half of the 120 months within $655. Five are more than $5,000 off, and one is a month whose orders were refused |
| The books of 1835 to 1843, read by `mirror table` and by the adapter's own reader | the same in every figure that was compared: revenue of travellers and freight, profit of industry, loads |

So a month of ours, begun from the original's own save, comes to nearly the same money. **Each month began anew there:** it does not say that ten years of ours would.

## What went wrong

**The protocol's word `adapter` was too strong.** One line that the adapter could not lay yet was refused with it, and the bot's memory took that for *never again*: from February 1843 on it laid no line and no station, with a million dollars in hand. The word is for a whole kind of order that cannot be done. The page says so now.

## The same start, carried on here

The bot played straight from the same save, eight seeds, ten years: three farms each, **no line and no train at all,** where it had one line, nine trains and $1.8M of fares there. That looked like a fault of ours, and was followed up:

1. **Not chance:** all eight were alike. Seeds change little in the first months, so eight runs from one save are not eight draws. *A draw for level 1 has to be another start.*
2. **Not the goods.** Round all towns on 28 May 1835, in the original's save and in our run from January to that day: 17 cargoes, loads within a few per cent (cotton 82.6 and 81.6, livestock 34.3 and 34.4), mean prices within half a per cent (`cargo run --release -p rt3ctl --example goods_beside -- FIRST.gms LATER.gms`).
3. **The bot without a memory sees the same line in both** on that day: Paragould to Jackson City for $826K, with $177K a year in the original's world and $188K in ours.
4. **It is what the bot remembers.** It looks at all towns on the first day, and again only at the end of a year in which nothing was built. On the first day it finds no line worth its price here, buys a farm, and holds to that look. Sixty days later the same map has a line at 23 % a year. In the original it took another, poorer line in the summer, 13 % a year, just above its bar of 12; why it passed the bar there and not here was not traced.

**So the engine agrees with the original here, and the bot has a weakness** that no trial of ours had shown: it judges a map by its first day. In fresh games on this map it begins with an industry in six of twelve, and four of seven such games had no train after five years.

*For a later version, not tried:* to look round again after some months, as long as it has no train; or not to spend all on the first day. It needs its own condition and seeds that nothing was played on.
