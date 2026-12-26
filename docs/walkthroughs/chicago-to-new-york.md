# Chicago to New York in rt3engine

**Gold in January 1919.** Start in January 1905 with $2.72 million in company cash. Build short lines that can earn immediately, connect them into a network reaching New York, then use that network to ship automobiles. The gold objectives are to link New York with Chicago, St. Louis and Chattanooga, earn $5 million in industry profit and haul 50 loads of automobiles.

This play uses seed 8, vanilla 1.05 data, the default scenario setup, the objective controller and paid construction in rt3engine. One rival company was active at the start. Cargo availability and the most profitable opening can differ by seed.

## Open with several short lines

1. **January 1905.** Use station cargo lists to find a price difference that can support several trains. The player chose Nashville–Bowling Green because it offered the highest forecast annual return per dollar among the eligible plans. The railway and its two stations cost $305,166, followed by $120,000 for the first four-car Consolidation. The first train left Nashville. Two more trains started on the same line while the cargo outlook supported them. Orders 123–131 cover construction and dispatch.
2. **January–March 1905.** Build Washington, DC–Richmond for about $321,000, Washington, DC–Baltimore for $176,000 and Winston-Salem–Roanoke for $401,000. Join the southern and eastern services with Richmond–Roanoke for about $304,000. Keep enough cash to buy and dispatch a train after laying a new line. For example, the Washington–Richmond route forecast included both track and a locomotive.
3. **August 1905.** Issue a $500,000 bond at 11% and use the proceeds for Springfield–Peoria. The estimate for a line and train was $481,311 against $139,582 available. The projected annual return on that expenditure was about 40%, above the strategy's requirement of twice the bond rate. The borrowing forecast and order are recorded together at order 166. The company ended 1905 with about $128,000 cash and 19 trains.

## Expand the network and supply chain

- **1906–1908.** Grow from useful short lines. Add trains where station lists still show cargo and double-track bottlenecks where train logs show delays. Buy profitable farms and logging camps when funds allow. The first industry purchase was a $260,000 sheep farm in July 1906. The railway reached 60 trains in 1908 and the company finished that year with $3.50 million in bonds and about $817,000 cash.
- **March 1908 and February 1910.** Build a $900,000 tire factory in Cleveland and a $2.70 million auto plant in Lansing. The controller used the industry catalogue to find a manufacturer and suppliers for the automobile objective. Check that the input cargo is available and that the finished goods can leave on a train. The plant purchase alone earns no credit toward the 50-load objective. Orders 325 and 442 cover construction.
- **1910–1913.** Connect the profitable branches to the required cities. Key stretches included Chicago–Milwaukee and St. Louis–Springfield in 1910, St. Louis–Paducah, Albany–New York and New York–Philadelphia in 1911, Chicago–Indianapolis in 1912 and Chattanooga–Florence in 1913. The $654,000 Albany–New York extension in July 1911 was explicitly chosen for the objective.
- **From September 1911.** Assign selected trains to load only automobiles at Detroit. Do the same at Lansing as more capacity becomes available. The December 1913 Milwaukee–Lansing service loaded automobiles at Lansing, and a Roanoke–Lansing service followed in January 1914. Check the station list and the objective counter as the services run. Orders 579, 755 and 758 record these cargo selections.
- **1914–1917.** Retire the higher-cost debt as cash permits and keep investing in proven industries. Bond principal fell from $3.50 million at the end of 1913 to $1.50 million at the end of 1914 and zero by the end of 1915. The company bought an existing auto plant for $2.60 million in October 1917 after the industry had a trading history. The purchase is order 898.

## Gold and the final accounts

| Gold objective | Verified outcome |
| --- | --- |
| Connect New York to Chicago | Connected |
| Connect New York to St. Louis | Connected |
| Connect New York to Chattanooga | Connected |
| Earn $5 million in industry profit | $29.758 million recorded in the objective pane before the award |
| Haul 50 loads of automobiles | 52 shown before the award |

At the verified stop the company had $13.815 million cash, zero company debt and 60 trains. The player's personal net worth was $9.847 million. The engine awarded gold for January 1919 and saved at the following month boundary, February 1919. At the 1917 year-end choice, order 899 took the first offered answer through the normal controls. The engine applied other effects and reported three omitted confiscations affecting the USRA. An independent replay checked the choice itself. The USRA had zero track miles, stations and trains on both sides of the order, while the human company's cash fell from $9.161 million to $8.616 million. The recorded result is specific to these rt3engine rules. [Engine issue #575](https://github.com/diegoami/rt3engine/issues/575)

## Reproduce the play

Set `RT3_HOME` to an authorized vanilla 1.05 installation. Source revision `820c0f4f3648bf525cbfb6475eec941d703206f3`. Boot versions `bridges=1`, `costs=1`, `events=1`, `express=1`, `freight=1`, `industry=1`, `market=1`, `money=2`, `pull=1`, `rivals=6`, `rules=9`, `standing=1`, `territories=1`, `towns=2`, `trains=2`. Request a recording in a private directory.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
target/release/rt3ctl experiment run --profile vanilla-105 \
  --scenario 'Chicago to New York' --seed 8 --controller objective \
  --record --output .cache/experiments/chicago-seed-8
```

The replay applies 956 orders through tick 5070 and matches final state SHA-256 `3032ea7d8585ed395273fdd9cc37783fe6ba21ef93484b508e62dcbc1f10994b`. The command also generates a chronological walkthrough. See the [experiment guide](../experiments.md) for replay instructions. This result was verified in rt3engine using the vanilla 1.05 data profile. Compatibility with the commercial executable remains unverified.
