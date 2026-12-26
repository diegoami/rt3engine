# Chicago to New York with weekly train charges

**Gold in January 1919.** Start in January 1905 with $2.72 million, one active rival and no railway of your own. Connect New York to Chicago, St. Louis and Chattanooga, earn $5 million in cumulative industry profit and haul 50 automobile loads. This run uses the vanilla 1.05 profile, seed 8, the `objective` controller and six-car consists under train rules version 3.

## Open short lines that can earn immediately

1. **January 1905.** Build Nashville–Bowling Green and dispatch a six-car Consolidation. The planner forecast about $184,000 in annual net against $378,000 for the route and train. Actual construction was about $305,000 and the first locomotive cost $120,000. Orders 125–127 covered track, purchase and dispatch. The station lists supported two further trains.
2. **January–April 1905.** Add Lexington–Louisville, Syracuse–Watertown, Washington–Baltimore and Washington–Richmond. These are separate earning lines at first. Use the proceeds to connect them when the next link can carry traffic.
3. **May 1905.** Issue a $500,000 bond at 11%. The planner estimated a $478,000 investment against $353,000 in spare cash, with a projected annual return of about 33%. The threshold was twice the bond rate. Order 159 raised the funds, and order 162 laid Winston-Salem–Roanoke for about $401,000. End-of-year cash was $446,000 with 19 trains and one $500,000 bond outstanding.

## Connect large markets and build the automobile business

- **1906–1907.** Link Richmond and Roanoke. Open Lansing–Grand Rapids, Detroit–Lansing and Detroit–Cleveland while building the southern network from Chattanooga toward Knoxville. The Detroit–Lansing section cost $247,000 at order 260. These services give the railway paying work between the towns that will later produce and receive automobiles.
- **1908–1910.** Build $900,000 tire factories in Cleveland and Chicago at orders 365 and 402. Link New York to Philadelphia and Syracuse, and extend west from the St. Louis end through Springfield and Evansville. In September 1909, put a Saginaw–Detroit train on automobile duty by choosing automobiles at its Detroit stop, order 475. Regular passenger and freight service continues alongside the dedicated trains.
- **May 1911.** Build a $2.70 million auto plant in Detroit, order 587, when the company can afford it. Add a dedicated Detroit–Louisville service and then a Detroit–Grand Rapids service. Check the credited automobile count as trains arrive. The condition tracks deliveries through the railway.
- **1914–1917.** Use cash earnings to repay bonds. The company carried $5 million of bond principal at the close of 1912 and cleared the last two $500,000 bonds in February and March 1917, at orders 865 and 866. The end-of-1918 accounts showed $9.07 million company cash, no bonds and $7.10 million in industry profit for the year.

## Check the result

| Gold objective | Verified at finish |
| --- | ---: |
| Connect New York to Chicago | Connected |
| Connect New York to St. Louis | Connected |
| Connect New York to Chattanooga | Connected |
| Earn $5 million in cumulative industry profit | $27.441 million |
| Haul 50 automobile loads | 53 |

The company finished with $7.771 million cash, $86.771 million book value and zero bond debt. Personal net worth was $9.756 million. The award date was January 1919 and the recorded session stopped in February. At the 1917 year-end choice the engine reported three omitted USRA confiscation effects. Independent replay checked order 896 and found zero USRA track miles, stations and trains on both sides of the choice. The human company's cash fell from $10.616 million to $10.126 million across that order. The run finished before the March 1920 event that targets the human company. [Engine issue #575](https://github.com/diegoami/rt3engine/issues/575)

In the matched seed-8 January 1920 cutoff tests on this version, the default plan reached 41 automobile loads and still had all other gold checks satisfied. The six-car plan reached the automobile target and the native medal before the cutoff.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `b96a71da495540a7787a89d15d0b59140503449c`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=3`. Use the default 1,200-month runner ceiling for the full recording.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Chicago to New York' --seed 8 --controller objective \
  --cars 6 --record --output .cache/experiments/chicago-weekly-seed-8
```

The replay applied all 962 orders through tick 5070 and matched final state SHA-256 `63a26e11f33d71808c8a951fe2620a729195124f8488418fa88d21f067f22cfc`. A separate audit reopened the original train-rules-3 boot and matched the final state with a train-rules-4 build. The result is specific to these rt3engine rules. Compatibility with the commercial executable remains unverified.
