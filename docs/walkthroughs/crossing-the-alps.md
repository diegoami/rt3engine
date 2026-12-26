# Crossing the Alps in rt3engine

**Gold in October 1909.** Start in January 1875 with $1.10 million in company cash and no railway. Join Milan to Zurich and Venice, and Munich to Zurich and Venice. Deliver 30 loads of the scenario's military freight to the Munich territory. This walkthrough uses vanilla 1.05 data, seed 8, paid construction and the `freight` controller.

## Make the opening railway earn

- **January–February 1875.** Build Venice–Portogruaro for $340,000 and run the first trains while the terminal cargo lists support them. Add Venice–Verona for $364,000. The route forecasts favored these shorter legs while cash was limited. Orders 27–38 include the initial construction and early dispatches.
- **1892–1893.** Buy access to Germany in December 1892 and start Munich–Rosenheim. Add Augsburg–Munich the following January. Buy Swiss access and connect Zurich–Rottweil for about $706,000 in June 1893. Alternate investment in cross-border connections with profitable services on the network.
- **January 1894.** Extend from Zurich to Chur for $1.075 million and from Chur to Bolzano for $1.65 million. Use the connected network to shift trains onto freight deliveries without laying a new line each time. These extensions are orders 513 and 518.

## Supply factories and deliver to Munich

Pay attention to both the production side and the destination counter. The freight controller uses an existing factory's displayed recipe and station cargo list to send trains for inputs that are short. It can supply an existing plant as well as a plant the company built. Start dedicated runs on the railway to move finished cargo into the Munich territory.

- **February 1894.** Dispatch a train between Verona and Munich and restrict its Verona pickup to the target cargo. Later trains repeat this from Venice, Chur and Bolzano. The first cargo assignment is order 533.
- **March 1905 through April 1909.** Retain direct services from Chur, add a dedicated Augsburg service and add one from Ulm. Orders 1003–1004, 1028–1029 and 1032–1033 record the dispatches and cargo assignments. Let them run until the delivery counter reaches 30.

The final replay confirmed all four connections and 30 deliveries. The company ended with $80.695 million in cash, $169.386 million in book value and no bonds. Personal net worth was $13.589 million. The award was in October 1909 and the replay stopped at the next month boundary. The engine reported no omitted event effects.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Use source revision `3fd66033e9c4ef7ad419c036b990e53174b9adbb`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Crossing the Alps' --seed 8 --controller freight \
  --record --output .cache/experiments/alps-seed-8
```

Replay matched 1,034 orders through tick 12540. Final state SHA-256 `a602e25b36e4db8efd4f299fa047b1d4be08728edc98ab1471587caccd7895db`. See the [experiment guide](../experiments.md) for replay instructions. Compatibility with the commercial executable remains unverified.
