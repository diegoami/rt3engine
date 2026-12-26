# Chicago to New York — gold before the wartime choice

In January 1905, you have $2.72 million in company cash, $250,000 in personal net worth, one active rival and no stations or trains. Gold requires a rail connection from New York to Chicago, St. Louis and Chattanooga, $5 million in cumulative industry profit, and 50 deliveries of automobiles. This vanilla 1.05 run earned gold in January 1917 with the `objective` controller in the human seat on seed 14.

## Open a railway that can pay for expansion

1. **January 1905.** Build Washington, DC–Richmond first. The controller forecast $272,000 in annual net on an estimated $514,000 investment and ranked it highest on return per dollar. The stations and track cost $321,000. The first four-car Eight Wheeler cost $180,000. Orders 123–127 place the stations, build the track, buy the train and dispatch it. Add a second train and a line from Washington to Baltimore to keep capital working near the same hub.
2. **February–April 1905.** Start paying lines between Nashville and Bowling Green, Detroit and Cleveland, and Detroit and Lansing. Finance the Detroit–Lansing section with a $500,000 bond at 11% in March. Order 150 brought in $490,000 after the issue charge. The controller forecast $179,000 in annual net on the $451,000 Detroit–Lansing route and train package. At year-end the company ran 17 trains with $220,000 cash and $500,000 in bond debt.
3. **1906–1908.** Connect the Great Lakes services through Milwaukee, Madison, Chicago, Pittsburgh and Cleveland. Open Chattanooga–Knoxville in June 1907. The railway carried $6.5 million of bond debt at the end of 1908. Use the traffic from each added section to cover the cost of the next one.

## Deliver automobiles and complete the long connections

- **June–December 1909.** Build a $900,000 tire factory in Chicago and assign a Milwaukee–Detroit service to load automobiles at Detroit. The factory cost and cargo choice are orders 399 and 445. The Detroit stop loads automobiles for delivery. Factory output by itself earns no credit toward the shipment condition.
- **1910–1911.** Reach New York via Allentown. Extend the St. Louis end through Springfield and Carbondale, and link Chattanooga to Nashville. Assign more Detroit automobile services to Fort Wayne, Columbus, Pittsburgh, Lexington and Charleston. Orders 498, 507, 519, 526 and 571 specify automobiles at the Detroit stop. Build a second $900,000 tire factory in New York. Buy a $1.30 million furniture factory and a $1 million tool-and-die works to build the industry profit total.
- **1912–1914.** Use major links such as Chattanooga–Charlotte, New York–Williamsport and Carbondale–Poplar Bluff to complete and strengthen the network. The recorded annual industry contribution rose from $634,000 in 1912 to $2.54 million in 1914. Use the higher operating return to begin retiring debt. The first recorded bond repayment was in December 1913.
- **1915–1916.** Keep dedicated automobile services running and use the rest of the network for ordinary traffic. In 1915 industry earned $3.18 million and bond debt fell to $6 million. Buy established industry when it fits the budget and let rising cash cover more repayments. By the end of 1916 the company had 60 trains, $4.43 million cash and $4 million in bond debt.

## Check the gold award

| Gold condition | Verified at finish |
| --- | ---: |
| New York connected to Chicago | Connected |
| New York connected to St. Louis | Connected |
| New York connected to Chattanooga | Connected |
| $5 million cumulative industry profit | $12.095 million |
| 50 delivered automobile loads | 52 |

The game awarded gold in **January 1917** and the recorded session stopped in February. Company cash was $4.062 million, book value $55.471 million, bond debt $4 million and personal net worth $5.728 million. The run ended before the wartime USRA choice and reported no omitted event effects. The separate seed-8 diagnostics crossed that choice and encountered missing asset transfers. [Event discrepancy](https://github.com/diegoami/rt3engine/issues/575)

## Reproduce the run

Use source revision `820c0f4f3648bf525cbfb6475eec941d703206f3` and set `RT3_HOME` to an authorized vanilla 1.05 installation. Boot versions are `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`. This revision predates explicit difficulty selection. [Source revision](https://github.com/diegoami/rt3engine/tree/820c0f4f3648bf525cbfb6475eec941d703206f3)

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Chicago to New York' --seed 14 --controller objective \
  --record --output .cache/experiments/chicago-seed-14
target/release/rt3ctl sim session resume --profile vanilla-105 \
  --checkpoint RECORDING_DIRECTORY/session.json \
  --log RECORDING_DIRECTORY/orders.jsonl --json
```

Replay applied all **912 orders** through tick **4350** and matched state SHA-256 `1a301d88a1894867671c83848b6a9b940848c60b30ab32dead0adfb6036d6016`. The original game data and recording are private. This walkthrough describes that rt3engine build. The commercial executable still needs independent verification.
