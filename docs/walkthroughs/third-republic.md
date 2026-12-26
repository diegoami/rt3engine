# Third Republic — turn railway earnings into industry profit

Gold on this vanilla 1.05 scenario calls for $25 million in company book value, the highest personal fortune and $5 million in cumulative industry profit by 1896. The seed-15 opening in January 1871 gives the company $1.10 million and the player $100,000 in personal net worth. There are no owned stations or trains and no active rival company at the opening. The human-seat `objective` controller earned gold in May 1878.

## Build the first earning lines

1. **January 1871.** Build Rennes–Le Mans. The controller ranked it first on projected return per dollar and forecast $362,000 annual net on a $498,000 opening package. Orders 93–97 placed the stations, laid the track and dispatched the first train. Stations and track cost $333,000, and the four-car Stirling cost $140,000. Add trains on the same line while the cargo lists support them.
2. **February–December 1871.** Issue the first $500,000 bond at 11%. Order 104 added $490,000 after the issue fee. Open Brussels–Maastricht, Bordeaux–Mont-de-Marsan and branches from Rennes to Angers and St. Malo. At year-end the company ran 13 trains with $420,000 cash and $500,000 outstanding.
3. **1872–1873.** Link the western railway to Tours, Nantes and Bordeaux, and extend through Caen toward Paris. Build Toulouse–Mont-de-Marsan to join paying routes in the south. The controller continued borrowing while it saw profitable expansion. At the close of 1873 the company had 60 trains, $1.91 million cash and $6 million in bonds.

## Build the industrial and personal ledgers

- **1874.** Begin investing in existing businesses once the railway can fund the purchases. Order 327 bought a lumber mill for $900,000, and order 328 bought a grain farm for $320,000. Company industry contributed its first $261,000 that year. The player also bought two lots of 1,000 shares in January at orders 307–308. These came from the player's account. The company cash trace was unchanged by both orders.
- **1875–1876.** Add a $600,000 paper mill and a $1.50 million distillery, alongside lower-cost supplying industries. Keep the railway earning and begin reducing the bond balance. Annual industry profit grew to $1.33 million in 1876, personal net worth passed $7.35 million and outstanding bonds fell to $5 million. The 1875 purchase of 2,000 shares at order 394 supported the personal fortune condition as the company grew.
- **1877–1878.** Use selectively doubled track to serve the busy network, including the accepted work at orders 541–542. Add profitable food and drink businesses such as the $1.20 million distillery bought in April 1877. Industry profit was $1.66 million in 1877. The player bought 9,000 shares over the full run in ordinary lots. By the award, bond principal had fallen to $3.50 million.

## Check the result

| Gold condition | Verified at finish |
| --- | ---: |
| Company book value of at least $25 million | $48.023 million |
| Highest personal fortune | $7.800 million, condition met |
| Cumulative industry profit of at least $5 million | $5.103 million |

The game awarded gold in **May 1878**. The recording stopped in June with $3.078 million in company cash and $3.50 million in bonds. The engine reported no omitted event effects.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation and build source `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions are `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`. This revision predates explicit difficulty selection.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Third Republic' --seed 15 --controller objective \
  --record --output .cache/experiments/third-republic-seed-15
```

Replay applied all **604 orders** through tick **2670** and matched state SHA-256 `65800af79a06af90fffd68c650e089f17d30f3bf424bf5fd7545b9ad913c9bdb`. This result is for the pinned rt3engine build. The commercial executable still needs independent verification.
