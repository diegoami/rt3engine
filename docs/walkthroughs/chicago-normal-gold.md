# Chicago to New York — gold on Normal with the troop pledge

Build a railway from New York to Chicago, St. Louis and Chattanooga, earn $5 million in cumulative industry profit, and deliver 50 automobile loads. The seed-8 opening in January 1905 gives you $2.72 million in company cash, $250,000 in personal net worth, one active rival and no railway. The human-seat `objective` controller ran six-car consists and earned gold in January 1921 on Normal.

## Start with short routes that can fund a network

1. **January 1905.** Open Nashville–Bowling Green. The controller forecast $145,000 in annual net on a $396,000 investment, about 37% projected return. Lexington–Louisville was the next eligible plan at the same decision, with $142,000 in annual net on $489,000, about 29%. Orders 123–127 place the stations, lay the track and dispatch a six-car Camelback. Stations and track cost $328,000, and the train cost $80,000.
2. **February–April 1905.** Build from Washington to Baltimore and Richmond, and open Lexington–Louisville. In April, the controller forecast $133,000 in annual net against $519,000 to open Syracuse–Watertown. The 25.7% projected return cleared its 22% financing threshold. It issued a $500,000 bond at 11% and received $490,000 after the fee. Orders 154 and 157 cover the bond and construction.
3. **1906–1909.** Expand the earning corridors and build Chattanooga–Knoxville in December 1908. The company ran 57 trains by the end of 1908 and carried $3.5 million in bond debt. Buy or build industry when the freight network can support it. An initial $900,000 tire factory in Chicago was built in April 1909 at order 366.

## Develop automobile freight while joining the regions

- **1911–1912.** Build a $2.70 million automobile plant in Detroit, order 479. Set the Detroit pickup to automobiles on the Milwaukee service and then the Chicago service. Orders 484 and 489 made those assignments. Add automobile service through Saginaw as traffic grows. Check the credited load count after deliveries.
- **1912–1914.** Build St. Louis–Carbondale and St. Louis–Springfield. Open New York–Philadelphia in April 1914, order 670, and Chattanooga–Bowling Green in December, order 722. These projects link the previously profitable sections to the three required regions.
- **1915–1917.** Dedicate capacity to industrial inputs as well as finished products. The diary shows steel orders for Pittsburgh and Columbus and tire orders for Grand Rapids. Build a second $2.70 million automobile plant in Grand Rapids in October 1916, order 801, and buy an existing tire factory. Annual industry profit grew to $3.94 million in 1917.

## Keep the railway through the wartime choice

Select the displayed answer offering to haul troops when the December 1917 news reaches the January 1918 turn. Order 862 records answer 2 for event 8. The first answer would give eligible railway property to the USRA. The December 1918 news confirmed eight credited troop loads against the four-load pledge. The company kept its railway and continued delivering automobiles through 1920. [Original-game event evidence](../evidence/event-property-v1.md)

Keep cash available through the event and use later earnings to retire debt. The last $500,000 bond repayment was in February 1919, order 919. Buy or run automobile capacity where the network can serve it. Order 939 acquired an existing auto plant for $2.20 million in October 1919. By the end of 1920 the company had $4.67 million cash, zero bond debt and 60 trains.

## Verify the gold award

| Gold condition | Verified at finish |
| --- | ---: |
| New York connected to Chicago | Connected |
| New York connected to St. Louis | Connected |
| New York connected to Chattanooga | Connected |
| $5 million cumulative industry profit | $27.127 million |
| 50 delivered automobile loads | 51 |

The game awarded gold in **January 1921**. The recording stopped in February with $2.602 million in company cash, $81.432 million in book value, zero bond debt and $8.247 million in personal net worth. The engine reported no omitted event effects.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation and build source `c157efbc8b0f44efaa4c12b329c687796cc1fd63`. Boot versions are `bridges=1`, `costs=1`, `events=3`, `express=1`, `freight=1`, `industry=1`, `level=1` (Normal), `market=1`, `money=2`, `pull=1`, `rivals=7`, `rules=10`, `standing=1`, `territories=1`, `towns=2`, `trains=4`. The answer preference matches the displayed answer containing “troops.”

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Chicago to New York' --seed 8 --controller objective \
  --cars 6 --prefer-answer troops --record --output .cache/experiments/chicago-normal-seed-8
```

A fresh CLI process reopened the recording and applied all **989 orders** through tick **5790**. Final state SHA-256 `8debb2945cab7b07fa6c3d0aff8e1eb6c6a7160a13ba8d9161565400d9b32b67`. The private recording preserves the original boot and order log.

The earlier Normal build `5cad4ef13edcb58f6088647b64dd8a664e08fac8` used `events=1` and produced the same accepted actions and ticks with state `2b59d2b2464d54714e38c88079d0e207cecff99943c039a83d4bb9b81d0a4e3b`. The newer CLI also reopened that original recording and matched its state. The earlier train-rules-4 build `9dfe9d79d9fbc2fd4dcf733c8019549631049f1c` independently replayed to state `09279990cb5fadc6d5beaf1a2634714ec8748c8feeb87bb9237fe7e07758c5e1`. These are verifications in rt3engine using the original vanilla data.
