# Ireland in rt3engine

**Gold in December 1890.** Start in January 1865 with $1.64 million, no railway and no active rivals. The December 1890 gold check requires 100 loads of clothing, 100 loads of alcohol and $15 million in cumulative industry profit. This run used vanilla 1.05 data, seed 13 and the `objective` controller.

## Use short lines to fund a network

1. **January–February 1865.** Lay Galway–Ballinasloe for about $247,000, Sligo–Ballina for $530,000 and Belfast–Antrim for $285,000. Dispatch trains on each to earn from the markets already at those stations. The Galway track is order 113.
2. **April 1865.** Issue a $500,000 bond at 11%. The planner estimated a $460,000 project cost against about $209,000 in spare cash, with a projected annual return of 25% against a 22% borrowing threshold. Lay Wexford–Waterford for about $330,000, then extend from Antrim to Ballymena for $158,000. The bond is order 132.
3. **1866–1867.** Link Galway and Limerick via Ennis, and extend the northern chain through Coleraine to Londonderry. Short links build up the connected markets. Add track capacity where trains start waiting for one another.

## Turn railway income into industry profit

Buy a brewery for $1.5 million in October 1869 and a textile mill for $800,000 in January 1870. These are orders 466 and 481. The planner buys operating industries with cash left after reserves for railway work and judges each purchase on the earnings then visible. The textile mill and brewery produce the two medal cargos. By the end of 1870 the company had $2.11 million cash and reported $1.31 million of industry profit for the year.

Repay expensive bonds as the railway earns enough to keep running without them. The first repayment is order 570 in June 1872. By the end of 1880 cash was $12.76 million, bonds were paid off and annual industry profit had reached $4.81 million. Continue buying plants with visible earnings and run trains serving their markets. End-of-year cash reached $27.04 million in 1885.

## Check the result

| Gold objective | Verified at finish |
| --- | ---: |
| 100 loads of clothing | 679 |
| 100 loads of alcohol | 782 |
| $15 million cumulative industry profit | $120.684 million |

The company finished with $65.963 million cash, $184.103 million book value and zero bond debt. Personal net worth was $17.591 million. The engine reported no omitted event effects.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario Ireland --seed 13 --controller objective \
  --record --output .cache/experiments/ireland-seed-13
```

Replay matched 1,268 orders through tick 9360. Final state SHA-256 `0200750360fecc88e959a64a5229d7ef0117519a5ecfcc982db65bc8754784e0`. See the [experiment guide](../experiments.md) for replay instructions. Compatibility with the commercial executable remains unverified.
