# What the scripted player's trains bring, and what it takes them to bring

The controllers `scripted` and `objective` buy trains by a forecast and give up those that
bring too little. This page has what was measured of both, and the rules that were tried.

## Measured before any change

`objective`, `rivals` 11, the 32 named maps, seed 7: 2,616 trains. The engine's own account of a
train, which the window shows (revenue, fuel, upkeep), beside what the script reckons with.

| Dollars in thousands a train | The script | The account |
| --- | ---: | ---: |
| Forecast for a year, before upkeep | 199 | |
| Came in the first year | 129 | 171, after fuel and upkeep |
| Second and third year, trains that lived three | | 106 and 80 |
| Left in the last year by the 1,194 given up as poor | −26 | +23 |

1. **It cannot see what its trains earn.** It adds up receipts, and a receipt comes with the end
   of a round. The company is paid at every stop. On long lines a round takes more than a year:
   833 trains were given up as having brought nothing, and 337 of them had earned more than they
   cost.
2. **It takes what lies at a station for what comes in a year**, half of it for every trip.

## Declared before the plays

Two rules, `A` and `B`, in a game where locomotives differ in pull:

- **A.** What a train brought is read from its account: revenue in place of the receipts' sum,
  and what it left is that less the fuel and upkeep it really had.
- **B.** A line's first year has what lies there and what comes in a year; every later one has
  what comes in a year. The forecast is the mean over the ten years a locomotive is kept. What
  comes in a year, of a pile that nobody fetches, is what is lost of it: passengers wait 72
  weeks, mail 62, troops 102, of 48 in a year; goods spoil at 0.3 a year. None of these numbers
  is chosen here (`express-v1.md`, `income-of-a-line-v1.md`). What lies at a station that is
  served is what its trains leave, so a further train gets only that; trains of the last year
  are counted as taking theirs first. The half for each trip, and 0.6 for each train beside,
  fall away.

Plays: `objective`, 32 maps, seeds 7 to 10, main with `rivals` 11 against A, B, and both: pairs of
the same map and seed. Looked at: companies lost; the player's fortune by the sign test; points
for medals (3, 2, 1); maps with a gold. A form can be chosen if it loses no more companies, has
no fewer points and no fewer maps with a gold, and more fortunes higher than lower. Of several,
the one with the most fortunes higher. That one is played once against main on seeds 25 to 28,
and goes in only if the same holds there and the sign test has p below 0.05. If none does, both
are written down here as tried and left out.

Added while the plays ran, before any was judged: on the fresh seeds all three are shown by the
sign test, companies saved against lost anew, medals better against worse, and fortunes.
