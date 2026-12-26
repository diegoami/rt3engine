# Win Germantown by personal net worth in ten years

The objective controller in the human seat finished first with **$6.466 million** in personal net worth at the January 1860 scoring date. This is a fixed-horizon competition on the Germantown map with vanilla 1.05 data, paid construction and seed 7. The scenario's own medal was still pending at the cutoff.

## Build and finance the first routes

- **January 1850.** Choose the first displayed answer to the opening question. Begin with $1.60 million for the company and the map's four default rivals. Scout the cargo lists using the normal station and undo controls. Build Milwaukee–Sheboygan for about $300,000 and send a four-car Firefly from Milwaukee. The route and train cost about $370,244 in total, close to the forecast of $370,511. The expected annual return was $182,482. Construction and dispatch are orders 140–144.
- **January–February 1850.** Add a second and third train after checking the remaining cargo. Extend to Green Bay for $316,000 and start a Cleveland–Akron branch for $386,000. Running several shorter services spreads the initial investment and gives the company a way to fund expansion while the lines are earning.
- **May 1850.** Issue the first $500,000 bond at 11% for a route the company could almost afford. The controller estimated $554,373 for a line and train and had $525,733 of working cash. Its projected annual return of 37% exceeded twice the bond rate. Connect Detroit and Saginaw, then add a second service and expand from Saginaw to Mount Pleasant. The bond and first dispatch are orders 164–169.

## Build wealth from an operating railroad

- **January 1851.** Double-track a short bottleneck and set the dividend to 380 cents after reviewing the first year's accounts. The controller reinvested personal savings in stock using ordinary share orders and avoided margin purchases. The company kept allocating capital to new lines, added trains where there was cargo left and reviewed unprofitable services.
- **End of 1854.** The company had 60 trains, $1.47 million cash and $3 million in bonds. Personal net worth had reached $3.67 million.
- **January 1860.** Company cash was $2.905 million and all company bonds had been retired. The player held the highest personal net worth after ten years.

| Player | Personal net worth |
| --- | ---: |
| Human seat | $6,465,948 |
| Jay Cooke | $2,214,795 |
| Daniel Drew | $1,426,860 |
| James Fisk | $1,310,775 |
| Charles Crocker | $980,319 |

## Reproduce the competition

Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`. Set `RT3_HOME` to an authorized vanilla 1.05 installation.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario Germantown --seed 7 --ordinary-years 10 --controller objective \
  --record --output .cache/experiments/germantown-seed-7
```

Independent reopen matched 783 orders through tick 3600, the human's reported net worth and final state SHA-256 `b00f95ebbb65284be334219c32200d09636d819544ed0957d33e2339a83f40b6`. See the [experiment guide](../experiments.md) for the competition rules and replay instructions. Compatibility with the commercial executable remains unverified.

## Ordinary win with active rival growth

A separate seed-7, ten-year game on source `5cad4ef13edcb58f6088647b64dd8a664e08fac8` used Normal difficulty, `rivals=7`, `rules=10`, and `trains=4`. The objective controller finished first in January 1860 with $4.660 million personal net worth, $2,983,202 ahead of the nearest rival. The company recorded $2.339 million cash and $2.50 million in bonds. The same-build investor control finished fifth with $125,323. Four rivals scored at the end of each run.

A fresh CLI process reopened the recorded session and matched all 740 orders at tick 3600 and state `f4c33af2a395fe3dc20a523ec794dcde9a39ec99e4c438cd3cd9375f38e2fd2f`. It reported no omitted event effects. The route and finance details above describe the earlier ruleset.

This replay booted with `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `level=1`, `market=1`, `money=2`, `pull=1`, `rivals=7`, `rules=10`, `standing=1`, `territories=1`, `towns=2`, `trains=4`. The reproduction command above selects Normal by default on this source revision.
