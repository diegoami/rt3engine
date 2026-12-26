# Human-seat strategy comparisons

All four results use release build `820c0f4f3648bf525cbfb6475eec941d703206f3`, the vanilla 1.05 profile, the map’s default rival seats and paid construction. Each pair uses the same map, seed and horizon.

| Setup | Seed | Controller | Result | Date | Company cash | Personal net worth |
| --- | ---: | --- | --- | --- | ---: | ---: |
| Chicago to New York | 8 | objective | Gold | January 1919 | $13,814,762 | $9,847,493 |
| Chicago to New York | 8 | scripted | Gold | January 1919 | $13,814,762 | $9,847,493 |
| Germantown (ten years) | 7 | objective | Win | January 1860 | $2,905,046 | $6,465,948 |
| Germantown (ten years) | 7 | investor | Defeat | January 1860 | $1,824,210 | $129,323 |

Chicago reached the same finish state and accepted order count with the objective controller and the scripted baseline. The objective controller used the displayed objectives and its declared planning horizon. The gold replay confirms all three required connections, 52 automobile loads against the target of 50 and $29.82 million in industry profit against the target of $5 million. The engine reported three omitted rival confiscations after the 1917 year-end choice. [#575](https://github.com/diegoami/rt3engine/issues/575)

In Germantown the railway-owning objective policy finished first and the investor control finished fifth. The investor made two accepted orders and earned $129,323 in personal net worth. The winning run’s reopened ledger returned $6,465,948 for the human player at tick 3600. The game used the same four opponents and the same ten-year score date in both runs.

The route forecast, bond quote and observed cash changes are documented in the [Chicago walkthrough](walkthroughs/chicago-to-new-york.md). See the [Germantown walkthrough](walkthroughs/germantown.md) for the ordinary game.
