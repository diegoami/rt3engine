# Eastern Canada in rt3engine

**Gold in December 1898.** Start in January 1893 with one Montreal station, no trains and $904,791 in company cash. Connect Montreal with Ottawa, Detroit, Quebec, Boston and Toronto by 1918. This walkthrough uses vanilla 1.05 data, seed 7, paid construction and the `objective` controller.

## Make the first lines pay

1. **January 1893.** Build Port Elgin–Port Austin for about $320,000 and put the first train on the route. The planner forecast about $543,000 annual net against $492,000 for the route and train. Add services while cargo lists support them. The first dispatch is order 79.
2. **February–April 1893.** Issue a $500,000 bond at 9%, then lay Cleveland–Erie and Ottawa–Cornwall. The two stretches cost about $303,000 and $239,000 respectively. By the end of 1893 the company had 13 trains, $262,000 cash and $500,000 of bond principal.
3. **1894–1896.** Build from Toronto to St. Catharines and Kingston, from Boston to Worcester and Lowell and from Detroit to Erie. Close the first Montreal gap with a $285,000 extension to Cornwall in October 1895. Add services on connected track where it still has freight. This grows revenue while reserving funds for the remaining objective links.

## Complete the Montreal network

By the end of 1896 the company had 60 trains and $3.27 million cash. Let the operating railway pay down bonds and fund further connections. In December 1898 extend from Montreal to Victoriaville for about $369,000 and from Victoriaville to Quebec for about $397,000. These stretches are orders 476 and 480. The replay confirmed all five required connections when the game stopped in January 1899.

The final accounts showed $4.382 million cash, $39.989 million of company book value and $1.50 million of bond principal. Personal net worth was $25.235 million. The engine reported no omitted event effects in this run.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Eastern Canada' --seed 7 --controller objective \
  --record --output .cache/experiments/eastern-canada-seed-7
```

Replay matched 483 orders through tick 2160. Final state SHA-256 `66751b77ca9520aec6ad35a2036156093439cfe7ce3191e9e5fb0f1daf34440f`. See the [experiment guide](../experiments.md) for replay instructions. Compatibility with the commercial executable remains unverified.


## Rules-10 replay

A separate Normal run on seed 9 earned gold in May 1899 under source `5cad4ef13edcb58f6088647b64dd8a664e08fac8`, `rules=10`, `level=1` and `trains=4`. All five links held at finish, including Montreal–Boston. The replay matched all 474 orders through tick 2310, reported no omitted event effects and reproduced state `d656cccc0b849ebf0292061a0ec59db1e97e4dd5cb4979509ffe0685399a02d3`. This replay used the newer award timing. The opening above still describes its own seed and rules. [Award-timing evidence](../evidence/scenario-rules-v1.md#when-a-build-is-judged)

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Eastern Canada' --seed 9 --controller objective \
  --record --output .cache/experiments/eastern-canada-rules-10
```
