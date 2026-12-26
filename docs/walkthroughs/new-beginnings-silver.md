# New Beginnings — two capital connections and silver

Start in January 1991 with $2.72 million in company cash, $250,000 in personal net worth and no railway. Silver calls for Paris to be linked to Berlin and London and for the player to reach $10 million in personal net worth by the end of 2021. Gold raises the fortune target to $25 million. This vanilla 1.05 run used seed 10 and the `objective` controller in the human seat.

## Earn money before building the long connections

1. **January 1991.** Choose the first displayed opening answer, order 1. Open Brussels–Charleroi, orders 18–22. The planner forecast $292,000 in annual net against $774,000 for the route and train package. Extend the Brussels hub to Maastricht. Orders 25–28 record the second opening and its first dispatch.
2. **1991–1994.** Start another earning line between Dresden and Cottbus and extend it to Berlin. Add Rostock–Schwerin in June 1992, then Schwerin–Berlin and Berlin–Leipzig in 1993. The company took $500,000 bonds while these plans remained within its quoted return thresholds. By the end of 1993 it ran 15 trains and carried $5.5 million in bonds.
3. **1995–2010.** Keep paying traffic on the network and add smaller businesses where the company can afford them, including grain farms, logging camps and chemical plants. The cash balance stayed near $1 million and bonds reached $10 million. Train counts varied between 13 and 18 in the reported years. By the end of 2010 the player's personal net worth was $3.83 million and the two long connections still required work.

## Reach the capitals and strengthen personal wealth

- **2015.** Extend Paris to Reims in February, order 633. The controller identified the project as part of the displayed connection objective. By the end of the year the player had $8.11 million in personal net worth and the company had $2.31 million cash.
- **2018–2019.** Lay Paris–Rouen in April 2018, order 739, and Norwich–London in July 2019, order 808. Keep checking both capital connections in the objective pane while the local services fund the rest of the system.
- **2020–2021.** Use improved earnings to reduce debt. The game ended with 39 trains and $6 million in bonds, down from $10 million in 2015. The player reached $18.602 million in personal net worth. Each capital connection remained in the finishing check.

## Verify the award

| Silver condition | Verified at finish |
| --- | ---: |
| Paris connected to Berlin | Connected |
| Paris connected to London | Connected |
| Personal net worth of at least $10 million | $18.602 million |

The game awarded silver in **December 2021** and the recorded session stopped in January 2022. Company cash was $2.656 million and company book value was $33.345 million. The player fell $6.398 million short of the gold fortune requirement. The replay reported no omitted event effects.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation and build source `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions are `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`. This revision predates explicit difficulty selection.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'New Beginnings' --seed 10 --controller objective \
  --record --output .cache/experiments/new-beginnings-seed-10
```

Replay applied all **934 orders** through tick **11160** and matched state SHA-256 `d411f68d847ec492469654c6f2e3bbb189613a47cc3ccc8b512c6a90e23fe69c`. This result is for the pinned rt3engine build. The commercial executable still needs independent verification.
