# What a first line earns, and a first factory

2026-12-28. A player who did what the words above the map say lost money in *Italy*. This was measured before anything was changed, on all 34 maps of the start screen with seeds 7 and 8. **The first factory of the *Industry* list brings more than a first line on most maps. A first line needs medium stations at least, and large ones are better. A second train on it does not help.**

## What the bot does

Seed 7, the first four years. In *Italy*, *Britain* and *Germantown* it lays no track at first: it buys industry with all its money, and that brings $503,000 to $583,000 a year in *Italy*. Only in *South East USA* does it begin with a line: large and medium stations, trains of 8 cars, five of them in the first year, towers and sheds at once, a bond by August.

## The two seeds together

What is bought is bought on the first day, and nothing after it. The change of the company's cash after that, less that of a company that does nothing, which has interest on its cash. Of the maps on which every row could be played, 18 with seed 7 and 17 with seed 8; *Go West!*, whose goods pay by rules of its own, is not among them. The first number is of seed 7, the second of seed 8.

| | Better than nothing in three years | Median, three years | Better in the third year | Median, third year |
|---|---:|---:|---:|---:|
| Medium stations, one train of 8 cars | 13 / 10 | $136K / $71K | 10 / 12 | $8K / $13K |
| the same, two trains | 12 / 9 | $98K / $85K | 9 / 10 | -$2K / $5K |
| the same, three trains | 10 / 10 | $16K / $16K | 5 / 8 | -$20K / -$1K |
| Large stations, one train of 8 cars | 14 / 14 | $191K / $164K | 10 / 14 | $12K / $34K |
| the same, two trains | 13 / 14 | $126K / $183K | 10 / 11 | $31K / $32K |
| the same, three trains | 10 / 12 | $66K / $198K | 7 / 11 | -$24K / $22K |
| Smallest stations, one train of 4 cars | 7 / 7 | -$50K / -$50K | 6 / 7 | -$18K / -$4K |
| The best of the eight nearest towns, medium stations, one train | 16 / 15 | $213K / $236K | 10 / 15 | $46K / $59K |
| The same, large stations | 16 / 16 | $426K / $367K | 16 / 17 | $84K / $75K |
| **The first factory of the list**, no line | 16 / 16 | $314K / $236K | 16 / 13 | $118K / $106K |
| Factories for all the money, no line | 17 / 16 | $698K / $435K | 17 / 14 | $252K / $158K |

- **Little of it has paid for itself after three years:** a factory on some maps, and of the lines to the nearest town the one in *British Isles* with large stations. These are the sums that come in, without the price.
- **Why the size of a station matters:** a car leaves with half a load at the least, or with three groups of travellers (`0x0047f910`, [train-cargo-v1.md](train-cargo-v1.md)). A small station has less than that of most things, and the train goes on empty. Between two small stations at Rome and Naples it called twelve times in three years with seed 9 and loaded nothing; between two large ones, seed 7, it brought 12, 10 and 14 loads a year. Medium is what the window offers first.
- The nearest town is the best of the eight on about a third of the maps, and nothing seen beforehand told which would be.

## By map

What came in over three years, in thousands of dollars, seed 7 / seed 8. A dash: no line was laid there.

| Map | Nothing | Medium | Medium, two trains | Large | Best of eight, large | One factory | Factories |
|---|---:|---:|---:|---:|---:|---:|---:|
| Argentina Opens Up | 64 / 77 | 253 / 228 | 189 / 165 | 361 / 320 | 475 / 320 | 434 / 243 | 462 / 346 |
| Britain | 37 / 19 | 175 / 213 | 139 / 202 | 453 / 255 | 457 / 597 | 200 / 158 | 200 / 299 |
| British Isles | 42 / 26 | 381 / 406 | 394 / 414 | 754 / 817 | 754 / 817 | 356 / 35 | 356 / 35 |
| California Island | 93 / 48 | - / - | - / - | - / - | - / - | 310 / 128 | 666 / 591 |
| Central Pacific | -135 / -151 | - / - | - / - | - / - | - / - | 128 / 167 | 432 / 569 |
| Chicago to New York | 162 / 122 | - / - | - / - | - / - | - / - | 613 / 637 | 1378 / 1179 |
| Coast to Coast | 42 / 26 | - / - | - / - | - / - | - / - | 11 / 560 | 11 / 560 |
| Crossing the Alps | 42 / 26 | - / - | - / - | - / - | - / - | 341 / 340 | 564 / 694 |
| Dutchlantis | 185 / 144 | - / - | - / - | - / - | - / - | 381 / 536 | 1492 / 1113 |
| East Coast, USA | 214 / 165 | 379 / 236 | 383 / 388 | 671 / 502 | 806 / 502 | 594 / 531 | 3118 / 3031 |
| East of Mississippi | -437 / -481 | 210 / -229 | 70 / -276 | 568 / 315 | 568 / 371 | -506 / 343 | 651 / 806 |
| Eastern Canada | -15 / -27 | - / - | - / - | - / - | - / - | 114 / 108 | 404 / 353 |
| Eastern China | 114 / 80 | 437 / 35 | 279 / -95 | 530 / 132 | 1081 / 439 | 114 / 80 | 114 / 80 |
| Germantown | 88 / 64 | -6 / 56 | -30 / 63 | 120 / 368 | 375 / 455 | 850 / 361 | 850 / 612 |
| Germany | 114 / 80 | 200 / 94 | 144 / -6 | 189 / 53 | 201 / 346 | 866 / 243 | 1000 / 1038 |
| Go West! | 0 / 0 | -63 / -63 | -63 / -63 | -93 / -93 | -93 / -93 | 0 / 0 | 0 / 0 |
| Ireland | 92 / 67 | -102 / -14 | -155 / -58 | -98 / 82 | 88 / 487 | 468 / 908 | 806 / 1160 |
| Italy | 106 / 68 | 22 / -31 | -89 / -110 | 91 / 173 | 540 / 476 | 537 / 437 | 1301 / 503 |
| Japan Trembles | 62 / 468 | - / - | - / - | - / - | - / - | 428 / 597 | 1128 / 1639 |
| Louisiana | 42 / 26 | 305 / 341 | 428 / 428 | 332 / 393 | 332 / 393 | 245 / 262 | 370 / 313 |
| Mississippi Valley | 42 / 26 | 177 / 117 | 136 / 126 | 328 / 166 | 473 / 252 | 808 / 245 | 860 / 245 |
| New Beginnings | 162 / 122 | - / - | - / - | - / - | - / - | 859 / 237 | 1944 / 1807 |
| Orient Express | 42 / 26 | - / - | - / - | - / - | - / - | 431 / 405 | 797 / 462 |
| Pacific NW | 42 / 26 | - / - | - / - | - / - | - / - | 132 / 570 | 483 / 660 |
| Poland | -815 / -831 | - / - | - / - | - / - | - / - | -505 / -681 | -505 / -651 |
| Rhodes Unfinished | -28 / -38 | - / - | - / - | - / - | - / - | 103 / 89 | 197 / 216 |
| Russia | 71 / 71 | 84 / - | 11 / - | 34 / - | 723 / 671 | 280 / 917 | 754 / 1277 |
| South East Australia | 60 / 60 | 52 / -35 | -37 / -126 | 87 / 52 | 233 / 52 | 163 / 645 | 982 / 1098 |
| South East USA | 57 / 48 | 224 / 368 | 198 / 427 | 153 / 409 | 153 / 409 | 167 / 182 | 179 / 279 |
| Spanish Mainline | 104 / 78 | -19 / 25 | -83 / -71 | 10 / 220 | 64 / 220 | 640 / 169 | 692 / 233 |
| Tex-Mex | 256 / 191 | 452 / - | 399 / - | 545 / - | 1000 / - | 495 / 879 | 1393 / 1680 |
| Texas Tea | 19 / 42 | - / 131 | - / 127 | - / 206 | - / 806 | 338 / 579 | 407 / 579 |
| Third Republic | 42 / 26 | 108 / -2 | 54 / -59 | 93 / 23 | 586 / 623 | 357 / 353 | 700 / 856 |
| War Effort | -2415 / -2415 | - / - | - / - | - / - | - / - | -2415 / -2415 | -2415 / -2415 |

- **How it was laid:** from the first town of the goal, else the largest, to the nearest; the stations on the town's own mark, or as near as they fit; the cheapest way of the *Route* button; the locomotive the window offers first; towers and sheds as the train asks for.
- **Limits:** two seeds. One kind of train, never changed. Where there is no line, the map gives a railway, or no station could be put at the town, most often for want of rights, which were not bought. The first answer was given to every question.

## The same line in the original

2026-12-28, played beside ours in 1.05 on *Normal*: *Italy*, the smallest stations, the same locomotive with 4 cars, January 1946 to January 1951, seeds 7 to 9.

| Rome to L'Aquila, five years | The original, four games | Here, three games |
|---|---:|---:|
| Paid by the trains | $191K to $278K | $134K to $397K |
| Loads in five years, mean of the games | 21 | 23 |
| Stations / train / office | $56K / $82K / $10K | $56K / $82K / $10K |
| Fuel | $66K to $75K | $60K to $70K |
| Cash after five years, less that at the start | -$99K to -$56K | -$121K to $86K |

- **It brings no more there.** Of Naples the lines cannot be compared in what they cost: the original's had to leave Rome by the west. Its trains were paid $101K to $443K, ours $0 to $368K. One game here was empty for five years; there one year was.
- **The least a car leaves with** shows in its sums by the year too: travellers and mail never less than 0.6 of a load where there were any, and always in steps of 0.2; goods not under half a load.
- **From the same start ours pays the same.** The original's saves of January 1946, Rome to Naples with two large stations and one train of 8 cars, went on in this engine, five draws each. The first year: $141K to $187K, $185K to $186K and $195K to $208K here for seeds 7, 8 and 9, $142K, $190K and $172K there. Five years in the mean: $750K, $911K and $770K here, $642K, $895K and $892K there; 40, 49 and 52 loads here, 33, 50 and 52 there.
- **And the openings agree.** The price at Naples less that at Rome on the first day, in thousands of dollars, mean and spread of twenty fresh starts there and forty here: tires -46 ± 23 and -44 ± 19, plastic -23 ± 21 and -32 ± 24, steel -27 ± 18 and -35 ± 19, alcohol 7 ± 10 and 5 ± 8, livestock -4 ± 42 and 3 ± 42. Of 25 cargoes none is further apart than 1.7 times what chance gives. What a load brings hangs on the towns a seed has, there as here.
- **The shareholders** did as the rule says that was read (`0x00428ad0`, [mergers-v1.md](mergers-v1.md)): performances of -26 and -27 kept their chairman, and -35, the first time over the bound of -32, did too.

## In this window

- With a train at work and too little for the next line of the goal, the words above the map say how much to save, and behind that what the money can do meanwhile: the factory that made most for its price last year, what it costs and what it made, as the list has them. It is none that would need longer for its price than the scenario has years left, or ten, none without rights, and a year's upkeep of the railway stays in hand. A narrow window has a shorter word of it, or the goal alone.
- After two years with a loss, and less than ten such years' cash, they say so, and what most went for.
- The advice of the nearest town, and the size of station that is offered first, are as they were.
- The games of *Italy*, all figures and the programs are private: `rt3drive:rt3engine/experiments/trials/first-line-2026-12-28/`.
