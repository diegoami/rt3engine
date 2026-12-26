# Win Crossing the Alps on Normal

The `freight` controller earned **gold in June 1906** on vanilla 1.05, seed 8. Start in January 1875 with $1.10 million in company cash and no railway or active rival. Gold requires the Milan–Zurich, Milan–Venice, Zurich–Munich and Munich–Venice connections and 30 weapon loads delivered to the Munich territory.

## Open a railway that can fund the border crossings

- **January 1875.** Build Venice–Portogruaro for $366,455. The route and its first six-car Stirling were forecast at about $454,884, with the highest projected annual return per dollar among the eligible plans. The next eligible plan, Bergamo–Milan, was forecast at 20.6% annually. Orders 29–33 built the route and dispatched two trains.
- **February 1875.** Issue a $500,000 bond at 11%. The planner had $403,141 available against a $639,802 estimate for the Venice–Verona investment. Its projected return exceeded twice the bond rate. Orders 34–40 financed the line and dispatched two four-car trains. Add Bergamo–Milan in August and finish Verona–Milan in October 1876.
- **1876–1896.** Reinvest in industries with positive earnings and add services where stations still have cargo. The first purchases included a $450,000 dairy farm and a $170,000 iron mine. At the end of 1896 the company had $2.77 million cash and zero bonds, giving it room to buy foreign access.

## Connect Munich and dedicate trains to the load target

- **February 1897.** Pay $1 million for German access. Build Munich–Rosenheim for about $413,000. Dispatch a six-car Consolidation from Rosenheim and assign weapons at its source station. Orders 447 and 464–467 record the access, track and service. Check the credited deliveries on the objective pane.
- **March–November 1897.** Pay $500,000 for Swiss access. Link Zurich–Memmingen at order 476, then Memmingen–Munich at order 479. Extend from Zurich to Chur and connect Rosenheim to Bolzano as part of the network carrying southern cargo to Munich. Reserve working cash for trains as each connection opens.
- **1898–1904.** Assign weapons pickup to dedicated trains from Bolzano, Verona, Venice, Chur and Trento as the station offers support them. The January 1898 Bolzano assignment is order 521, and the January 1902 Chur assignment is order 724. The controller used ordinary cargo-selection and route orders, with other trains carrying regular traffic. It repaid its final bond in September 1899.

## Check the result

| Gold condition | Replayed finish |
| --- | --- |
| Milan to Zurich | Connected |
| Milan to Venice | Connected |
| Zurich to Munich | Connected |
| Munich to Venice | Connected |
| Deliver 30 weapon loads to the Munich territory | 32 credited |

The award came in June 1906. At the final replay checkpoint the company held $13.155 million cash, $87.067 million book value and zero bond debt. Personal net worth was $8.473 million. On the same build and seed, frozen `scripted` earned silver in December 1910 with all four links and 27 loads. On seed 7 both strategies earned silver, with 15 loads for `scripted` and 26 for `freight`. [Campaign and paired results](../experiments-campaign-rivals7.md#crossing-the-alps-policy-comparison)

## Reproduce the play

Use source revision `5cad4ef13edcb58f6088647b64dd8a664e08fac8` with an authorized vanilla 1.05 installation in `RT3_HOME`. The boot used `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `level=1` (Normal), `market=1`, `money=2`, `pull=1`, `rules=10`, `standing=1`, `territories=1`, `towns=2` and `trains=4`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Crossing the Alps' --seed 8 --controller freight \
  --record --output .cache/experiments/alps-normal-seed-8
```

A fresh CLI process reopened the recording and matched 824 accepted orders through tick 11340 and final state SHA-256 `a69475785b87187e8c4fa0fd2bbc9788459b5b5ce6ce09e31630c1374edc5d25`. The engine reported no omitted event effects. The session reopened in July 1906. [Replay instructions](../experiments.md)
