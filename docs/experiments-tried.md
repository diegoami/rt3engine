# What was tried for the scripted player and left out

2026-12-27, [#554](https://github.com/diegoami/rt3engine/issues/554). Rules that looked right and did not hold, so that they are not tried again without a new reason. All plays are of this engine by the script, `objective`, on vanilla 1.05, Normal. The trials were not kept; the numbers are.

**How a rule is judged since then:** on all 32 maps, by pairs of the same start without and with it, on seeds it was not chosen by, and by a condition written down before the result is read. A win on the maps it was made on says little: the first form below gained 5 points on 16 such maps with new seeds and lost 5 on the other 16.

Points: gold 3, silver 2, bronze 1.

## The goal's line hop by hop

Of 17 lost games in 40, eleven never finished the line the goal asks for. The script lays it only with three times its whole price in cash. Tried: lay the next hop sooner, with up to three bonds.

| When the next hop is laid | Seeds | Points | Gold | Better, worse |
| --- | --- | --- | --- | --- |
| from the second year on | 11, 12 | 84 to 85 | 21 to 19 | 7, 5 |
| if last year's profit is half its price | 11, 12 | 84 to 84 | 21 to 18 | 7, 5 |
| if it is its price | 11, 12 | 84 to 87 | 21 to 19 | 8, 4 |
| **if it is the price of all the rest** | 11, 12 | 84 to 89 | 21 to 20 | 8, 3 |
| from the fifth year on | 11, 12 | 84 to 86 | 21 to 19 | 6, 6 |
| the one in bold | 13, 14 | 76 to 85 | 19 to 21 | 6, 2 |
| **the same, the last word** | 31 to 34 | 149 to 151 | 36 to 37 | **7, 7** |

Over its 256 pairs it is better in 21 and worse in 12 (sign test 0.16; 0.05 was asked), and without the seeds it was chosen by 13 and 9 (0.52). The player's fortune at the end is better in 54 and worse in 66. **Left out.**

- The last test ran with rivals 11, `freight` 3 and `trains` 6, the others before them. What of the difference is the engine's and what is chance is not known.
- *Eastern China* had four bronzes in four with the first form and none in the last test with the one in bold, which seldom fires there.
- A poor company that lays the goal's line early has nothing left to grow with: *Chicago to New York* stays at half its revenue.

## A mine before a line

In the original a mine, a well or a farm that stands brings 10 to 13 % of its price a year where a line between two towns can lose money ([income-of-a-line-v1.md](evidence/income-of-a-line-v1.md#what-an-industry-gives-beside-it)). Tried: a mine, a well or a farm bought when it brings 12 % and more than the best line does, whose return is cut to 0.6 for its later years.

| Seeds 7 to 10, 128 games | Companies lost | Median fortune | Points | Maps with a gold |
|---|---:|---:|---:|---:|
| Without | 28 | $3.0M | 156 | 15 |
| All of the money | 14 | $4.4M | 170 | 15 |
| Half of it | 26 | $3.5M | 150 | 12 |
| All where the open goals are money, else half | 26 | $3.5M | 149 | 12 |

That fewer companies are lost was seen after the fact. So the bar was set before new seeds were played, once: fewer companies lost and a higher fortune in more games than lower, each under 0.05 by a one-sided sign test, and no fewer points or maps with a gold. **All of it had to hold.**

| Seeds 21 to 24, 128 pairs | Without | With | |
|---|---:|---:|---|
| Companies lost | 23 | 19 | 12 saved, 8 newly lost: 0.25. **It fails** |
| Fortune | $3.3M | $4.6M | higher in 81, lower in 36: under 0.0001 |
| Points; gold; maps with one | 151; 35; 16 | 173; 38; 16 | holds |

So it was left out at first: the half of the companies that it saved on the first seeds was in good part luck. Fortune and points had held on both sets, and were asked about once more, with the bar set beforehand and medals as the first question.

| Seeds 43 to 50, 256 pairs, on `rivals` 11 | Without | With | |
|---|---:|---:|---|
| Medal | | | better in 45, worse in 26: 0.016. Holds |
| Fortune | $3.4M | $4.3M | higher in 160, lower in 80: under 0.0001. Holds |
| Gold; maps with one | 74; 15 | 76; 15 | holds |
| Companies lost | 39 | 27 | 19 saved, 7 newly lost. Holds |
| Points; silver; bronze; no medal | 319; 30; 37; 115 | 348; 42; 36; 102 | |

**So it is taken**, and stands on this page for its history. By map, over the eight seeds, it gains most on *New Beginnings* (1 to 12 points), *Dutchlantis* (5 to 12) and *Ireland* (14 to 21), and loses most on *South East USA* (24 to 11), whose medals ask for track, links and loads, which no mine gives.

## The goods a goal asks for

On 14 of the 32 maps a medal names a cargo: *Argentina Opens Up*, *Central Pacific*, *Chicago to New York*, *Crossing the Alps*, *Dutchlantis*, *Eastern China*, *Ireland*, *Japan Trembles*, *Louisiana*, *Pacific NW*, *Russia*, *South East Australia*, *South East USA*, *Texas Tea*. Seeds 11 to 14, 56 pairs, against 76 points, 18 golds, 8 companies lost and 58 % of the asked goods delivered (each cargo up to what the highest medal asks). None did well enough to be played on fresh seeds.

| Tried | Points | Gold | Lost | Medals better, worse | Goods |
| --- | --- | --- | --- | --- | --- |
| stations at the works that make or take the cargo | 71 | 17 | 9 | 3, 5 | 56 % |
| no wait of three years before the goal's goods | 66 | 16 | 10 | 2, 5 | 56 % |
| both | 64 | 15 | 12 | 1, 6 | 51 % |
| works that take a cargo are not built where it is only wanted for other works | 75 | 17 | 8 | 0, 1 | 57 % |
| the first, for the goal's trains only and from the fourth year on | 75 | 17 | 8 | 5, 5 | 61 % |
| the last two together | 75 | 17 | 8 | 5, 5 | 59 % |

**All left out. Money is short before goods are.** In 25 of the 56 games without a rule less than half of the asked goods came. None of these has a gold, and all 8 lost companies are among them. In their fifth year they took $0.9M at the median; the other 31 took $1.9M.

### Four rich games that did not deliver

Read year by year, without a rule. What a person would have done is a judgement, not a play.

- ***Japan Trembles*, seed 12, loss: 8 of 20 loads of meat to Niigata by the end of 1985.** At the end a packing plant that sells some $0.8M a year stands 4 cells from the company's own station at Aizuwakamatsu. The company took $2M to $4M a year from 1966 on, and joined Niigata in November 1979. The first train was told to take meat in 1980. A person joins Niigata by about 1968.
- ***Dutchlantis*, seed 12, silver: 2 of 10 loads of uranium by the end of 2050.** It is made in warehouses by Camelot and Twilligar. Two rights were missing, at $0.5M each. From 2030 on the company ended every year but one with over $1M in cash; it bought them in July 2042 and September 2043. The first train was told to take uranium in 2049.
- ***Chicago to New York*, seed 11, silver: 0 of 50 automobiles, the one thing missing for the gold.** The plants at Detroit and St. Louis stand 1 and 4 cells from the company's stations and sold nothing, for want of tires and steel. The script built three tire factories for $2.7M, one in 1916 and two in 1929, and told no train to take steel or tires. Its eastern and western lines were joined in November 1927, three years before the end.
- ***Eastern China*, seed 11, loss: the goal's line, Beijing to Shanghai, was never begun.** The company took $8M a year in 1955 and 1956 and had sold bonds for $10M by its third year. In 1960 its revenue fell from $7.1M to $4.4M, and it never recovered. The map bars bankruptcy and the winding up by creditors, so the play ran on to a cash of −$302M. So does the original, as far as ten years without a railway show it: from the same start with −$3M it stood at −$22.88M, unwarned, where ours came to −$22.95M and −$22.69M.

In the first two the work for the goal begins nine years before the date, however long it takes. Two rules follow from these four games.

- **Begin in time.** The years are reckoned back from the date: the loads asked, by half of what the two best makers of the cargo sold in their last year, and three years to build; never less than nine. Then no line for it is too dear. Rights that a line of the goal needs are bought from the second year on, when they cost less than half of the cash.
- **Feed the works.** Works that make the goal's cargo and stand by a station get trains of what they lack.

Both were played on top of the script's newer rules for industry and trains (main b1c0ecc with 67324ff). The conditions were written down first: medals better by the sign test under 0.05, companies lost not more, golds not fewer, and the other 18 maps the same to the digest.

| Tried | Seeds | Points | Gold | Lost | Medals better, worse | Goods |
| --- | --- | --- | --- | --- | --- | --- |
| feed the works | 11 to 14 | 90 to 90 | 22 to 23 | 5 to 5 | 4, 3 | 62 to 62 % |
| begin in time | 11 to 14 | 90 to 96 | 22 to 24 | 5 to 4 | 9, 3 | 62 to 67 % |
| both | 11 to 14 | 90 to 93 | 22 to 23 | 5 to 3 | 8, 5 | 62 to 67 % |
| **begin in time, the last word** | 35 to 42 | 209 to 214 | 50 to 54 | 9 to 10 | **11, 7** | 65 to 71 % |

**Left out.** On the 112 fresh pairs the sign test gives 0.48, one company more is lost, and *New Beginnings* and *Rhodes Unfinished* play otherwise, as their lines need rights. It does bring more of the asked goods, in 22 games against 9 (0.03), and *Dutchlantis* goes from one gold to four; but *Eastern China* loses two golds and wins one, and *Japan Trembles*, which it was drawn from, is better in three games and worse in three. Goods delivered are not medals.

A third was looked at and dropped: to make an input only where everything else the goal's works take lies at a station with track to another. In *Chicago to New York* it stopped none of the tire factories.

### Three games on maps without a gold, played twice

Main 8cbd1af, `freight` 4, where the script buys mines and farms while they beat the best line. That rule takes a line at 0.6 of its plan for its later years, and the plan has marked them down already. So each was played again with that 0.6 taken out and nothing else changed (on a52df32, whose player is the same). One game each: a reading, not a measurement.

| Game | First train | Result | Asked goods | Player's fortune |
| --- | --- | --- | --- | --- |
| *Pacific NW*, seed 12 | May 1943 | loss | 19 of 100 furniture, 0 of 70 meat | $2.4M |
| without the 0.6 | January 1930 | loss | 0, 0 | $0.8M |
| *Japan Trembles*, seed 11 | January 1964 | loss | 18 of 20 meat | $3.0M |
| without | January 1964 | bronze | 25 meat | $3.0M |
| *South East Australia*, seed 12 | January 1955 | silver | 507 of 500 wool | $1.7M |
| without | May 1954 | silver | 357 wool | $0.5M |

- **A railway sooner is not a better game.** The first reading of *Pacific NW* was that thirteen years of mines without a train are the fault. With the railway first the company had one train until 1943 and 11 in 1954, where the mines had paid for 44.
- **What *Pacific NW* lacks is lumber.** The script built six furniture factories for $12M from 1945 to 1954. At the end twelve furniture factories stand there, and the best of them sells $0.16M a year. Five of the six lumber mills that sell most lie in Canada, where the company has no rights. No lumber mill was built, and no train was told to take meat.
- ***Japan Trembles* missed its bronze by two loads.** Niigata was joined in January 1978, and the packing plant's town in November, seven years before the date.
- ***South East Australia* has its wool; for the gold the money lacks**: book value $13.7M of $15M, own fortune $1.7M of $5M. The map bars bonds and new shares.

## Others, by the company's value after six years

40 or 56 starts each, seeds 11 to 14. **None of these is a count of medals.** The first one gained most here, and in 40 full games it had 62 points against 61 and two golds fewer.

| Tried | Better, worse | Mean value |
| --- | --- | --- |
| no second train on a line in its first year | 24, 12 | +22 % |
| the same for two years, against one | 5, 12 | −7 % |
| later trips reckoned at 0.35 of the first load, not 0.5 | 22, 14 | +11 % |
| goods counted for half in the plans | 22, 28 | −5 % |
| goods counted for a quarter | 26, 29 | −7 % |
| a tower and a shed counted into a line's price | 8, 27 | −32 % |
| no sheds at all | 17, 18 | +4 % |
| no bonds in the first three years, beside the first of these | 7, 23 | −22 % |
| no dividend for six years | 3, 1 | +1 % |
| the second best first line instead of the best | 16, 18 | −5 % |
| the third best | 17, 19 | +3 % |

## What was found on the way

- **Passengers carry the maps the script wins.** They bring 64 % of the revenue of the lines of the first two years there, and 37 % on the others. The lines are as long and as dear.
- **Goods had piled up.** In a line's second year they bring 31 % of the first year's revenue, passengers 59 %.
