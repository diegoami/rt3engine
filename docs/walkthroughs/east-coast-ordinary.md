# East Coast, USA in rt3engine

**First in personal net worth after ten years.** Start in January 1830 with $3.28 million in company cash, $300,000 in personal net worth and two rival chairmen. The score date is January 1840. This run uses the vanilla 1.05 profile, seed 8, the `objective` controller and six cars per planned train.

## Open short lines and join them

1. **January–March 1830.** Open Philadelphia–Lakewood for $360,000, Richmond–Petersburg for $245,000 and Washington–Dale City for $295,000. Run six-car services where station lists show enough cargo to support them. The Philadelphia–Lakewood stretch is order 49.
2. **April–May 1830.** Connect Baltimore to Washington for $230,000 and to Philadelphia for $543,000. These links join the first services into a longer network. The Baltimore–Philadelphia construction is order 103. Use station lists and train takings to decide where another service can pay.
3. **July–November 1830.** Extend from Richmond to Dale City and from Philadelphia to Allentown, Harrisburg and New York. The New York link cost about $446,000 and is order 155. At the end of 1830 the company had 41 trains, $1.20 million in cash and $3.43 million in annual revenue.

## Invest railway profits and build personal wealth

Double-track occupied approaches where train reports show enough delay to justify the cost. The July 1831 work cost $165,000 and is order 210. Buy profitable industries with cash available after maintaining the railway. Two dairy farms cost $750,000 each in January 1832, and a cotton farm cost $105,000. These purchases are orders 263–265.

Buy shares with personal savings and set dividends from the previous year's profit when the company can afford them. The dividend was $2.32 per share in January 1833 and $4.07 in January 1835, at orders 305 and 424. By the end of 1835 personal net worth had reached $8.12 million with no outstanding bonds. Annual industry profit was $1.95 million.

## Finish first on the score date

| Player | Personal net worth |
| --- | ---: |
| Human | $9,068,460 |
| Rival 2 | $8,675,164 |
| Rival 3 | $5,651,764 |

The lead was $393,296. The railway finished with 51 trains, $7.685 million company cash, $37.053 million book value and no bond debt. The engine reported no omitted event effects. The normal controller also won on this seed with $8,354,762 in personal net worth. Six cars increased the score here, while the same change lowered personal net worth on seed 7. [Paired strategy results](../experiments-strategies.md)

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'East Coast, USA' --seed 8 --controller objective \
  --ordinary-years 10 --cars 6 --record --output .cache/experiments/east-coast-seed-8
```

Replay matched 613 orders through tick 3600. Final state SHA-256 `f9552013782f50f72c395667141f22ade76e14be4f33c2e05f63416181ea7822`. See the [experiment guide](../experiments.md) for replay instructions. Compatibility with the commercial executable remains unverified.
