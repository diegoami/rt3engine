# Britain in rt3engine

**Gold in August 1841.** With January 1840 starting cash of $1.10 million, build a working railway in short sections. Link London and Edinburgh by 1865, average at least 12 mph and finish with one company. This walkthrough uses vanilla 1.05 data, seed 7, paid construction and the `objective` controller.

## Build the first lines

1. In January 1840, place stations at Gloucester and Birmingham and connect them for about $365,000. The forecast put the first train and route at $476,247 in total and estimated annual net earnings of $204,996. It had the highest projected annual return per dollar among the eligible plans. Dispatch the first train and add two more on the same line while orders remained affordable and the stations still offered cargo. Orders 91–99 cover this opening.
2. In February, build Manchester–Liverpool for about $215,000 and Manchester–Leeds for about $306,000. Issue a $500,000 bond at 11% in March to fund further expansion. The company ended 1840 with 25 trains and about $444,500 cash.
3. Build from London to Guildford in May 1840 and from London to Ipswich in January 1841. Use the existing services to earn money between extensions. Add Edinburgh–Dundee in January 1841, then connect Leeds to Edinburgh in August. That last stretch cost about $762,000 and is recorded at order 229.

## Finish with one company

The map opened with no active rivals, but the rival chairmen founded companies during play. Use the merger preview and buy voting shares when affordable. In January 1841 the company bought Ipswich & Cambridge Railway for $1.04 million, or $52 a share. It followed with Bath & Cardiff Railway in March for $1.12 million, or $56 a share. Both used the normal financing and merger orders. The purchases are orders 164 and 178.

The replay confirmed the London–Edinburgh link, the speed requirement and the absence of another company. The stop in September 1841 showed $1.061 million cash, $2 million in bonds and personal net worth of $905,044. The engine reported no omitted event effects in this run.

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario Britain --seed 7 --controller objective \
  --record --output .cache/experiments/britain-seed-7
```

Replay matched 237 orders through tick 600. Final state SHA-256 `3bce3cdc02b2b55160e9de8a65fef9b248a6f8d0eb43bd99a690c3435c5442d9`. See the [experiment guide](../experiments.md) for replay instructions. Compatibility with the commercial executable remains unverified.
