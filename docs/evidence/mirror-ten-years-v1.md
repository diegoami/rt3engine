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

The bot from the same save for ten years, ten seeds played straight and ten by the mirror in our own engine:

| 1835 to 1844 | The original | Here, straight | Here, by the mirror |
| --- | ---: | ---: | ---: |
| Lines laid | 1, in June 1835 | none in 9 of 10, one in May 1844 | none in 10 |
| Fares and freight | $1.84M | 0, one with $0.29M | 0 |
| Profit of industry | $1.04M | $0.32M to $0.49M | $0.32M to $0.49M |
| Book value at the end | $1.92M | $1.31M to $1.70M | $1.29M to $1.45M |

**So the bot did better there than here,** from this start. That looked like a fault of ours, and was followed up:

1. **Seeds are no draws here:** nearly all were alike. They change little in the first months, so ten runs from one save are not ten draws. *A draw for level 1 has to be another start.*
2. **Not the goods.** Round all towns on 28 May 1835, in the original's save and in our run from January to that day: 17 cargoes, loads within a few per cent (cotton 82.6 and 81.6, livestock 34.3 and 34.4), mean prices within half a per cent (`cargo run --release -p rt3ctl --example goods_beside -- FIRST.gms LATER.gms`).
3. **The bot without a memory sees the same line in both** on that day: Paragould to Jackson City for $826K, with $177K a year in the original's world and $188K in ours.
4. **It is what the bot remembers.** It looks at all towns on the first day, and again only at the end of a year in which nothing was built. On the first day it finds no line worth its price here, buys a farm, and holds to that look. Sixty days later the same map has a line at 23 % a year. 
5. **Why it laid another, poorer line there in June: one house.** Baton Rouge to Lafayette stood in its memory at $567,699, 10.5 % a year, under its bar of 12. By the end of May Baton Rouge had 13 houses there and not 14. The bot takes the size of a station from the houses, so it reckoned with a medium one, $100,000 cheaper: $467,699, 13.8 %. In twelve runs of ours Baton Rouge kept its 14. All towns together had 491 houses there, and 485 to 491 in ours: one house more or less is chance, and here it decided between a railway and ten years of farms.

## What held it back there

- **Money, from 1836 to 1842.** Two bonds by January 1837, and farms with them. From then on $110,000 of interest a year took most of what came in, and cash stayed between $120,000 and $300,000: no line could be paid.
- **From February 1843 the ban** described above, with $1M in hand: it wanted a line from New Orleans, joined to its own.

## What follows

**The engine agrees with the original here, and the bot has a weakness** that no trial of ours had shown: it judges a map by its first day. In fresh games on this map it begins with an industry in six of twelve, and four of seven such games had no train after five years.

*For a later version, not tried:* to look round again after some months, as long as it has no train; or not to spend all on the first day. It needs its own condition and seeds that nothing was played on.
