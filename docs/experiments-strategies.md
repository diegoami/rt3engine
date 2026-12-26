# Human-seat strategy comparisons

The following results use release build `820c0f4f3648bf525cbfb6475eec941d703206f3`, the vanilla 1.05 profile, the map’s default rival seats and paid construction. Each pair uses the same map, seed and horizon.

| Setup | Seed | Controller | Result | Date | Company cash | Personal net worth |
| --- | ---: | --- | --- | --- | ---: | ---: |
| Chicago to New York | 14 | objective | Gold | January 1917 | $4,061,991 | $5,728,290 |
| Chicago to New York | 14 | scripted | Gold | January 1917 | $4,263,421 | $5,438,956 |
| Chicago to New York | 8 | objective | Gold | January 1919 | $13,814,762 | $9,847,493 |
| Chicago to New York | 8 | scripted | Gold | January 1919 | $13,814,762 | $9,847,493 |
| Germantown (ten years) | 7 | objective | Win | January 1860 | $2,905,046 | $6,465,948 |
| Germantown (ten years) | 7 | investor | Defeat | January 1860 | $1,824,210 | $129,323 |

On seed 14 both policies reached gold before the wartime choice. The `objective` controller delivered 52 automobile loads and earned $12.095 million in industry profit. The frozen policy delivered 56 and earned $10.455 million. The `objective` recording matched all 912 orders and reported no omitted event effects. [Chicago gold walkthrough](walkthroughs/chicago-prewar-gold.md)

On seed 8 Chicago reached the same finish state and accepted order count with the objective controller and the scripted baseline. The objective controller used the displayed objectives and its declared planning horizon. The native gold replay confirms all three required connections, 52 automobile loads against the target of 50 and $29.82 million in industry profit against the target of $5 million. The first 1917 answer called for transfers to the USRA, including eligible human railway property. The native runs omitted those transfers and serve as diagnostics. [#575](https://github.com/diegoami/rt3engine/issues/575) [Event evidence](evidence/event-property-v1.md)

In Germantown the railway-owning objective policy finished first and the investor control finished fifth. The investor made two accepted orders and earned $129,323 in personal net worth. The winning run’s reopened ledger returned $6,465,948 for the human player at tick 3600. The game used the same four opponents and the same ten-year score date in both runs.

The route forecast, bond quote and observed cash changes are documented in the [Chicago diagnostic walkthrough](walkthroughs/chicago-to-new-york.md). See the [Germantown walkthrough](walkthroughs/germantown.md) for the ordinary game.

## Fleet and consist choices in a second ordinary game

East Coast, USA used the same `820c0f4` build and the two chairmen supplied by the scenario. Each game ran from January 1830 to January 1840. Scores are personal net worth.

| Objective planner setting | Seed 7 | Seed 8 |
| --- | ---: | ---: |
| Default | $9,392,978, defeat | $8,354,762, win |
| Six cars | $7,388,509, defeat | $9,068,460, win |
| Eight cars | $8,600,577, defeat | $7,656,371, defeat |
| 40 routine trains | $8,111,166, defeat | $8,360,119, win |
| 80 routine trains | $8,685,007, defeat | $9,635,807, win |

The default plan's seed-7 defeat independently replayed all 621 orders and finished $955,802 behind the leading rival. The six-car seed-8 run replayed all 613 orders, finished $393,296 ahead and matched its search state. Fixed consists and fleet caps change the supply available to rival railways as well as the human ledger. The highest personal net worth on seed 7 still ranked third, and an eight-car consist reversed the seed-8 win. None of these starts reported omitted event effects. [East Coast, USA walkthrough](walkthroughs/east-coast-ordinary.md)

## Candidate that supplies existing factories

The freight candidate serves existing factories that produce the specified objective cargo, using the visible industry recipe and station shortages. Both arms below ran on the same research commit and identical vanilla 1.05 starts. [Candidate revision](https://github.com/diegoami/rt3engine/tree/3fd66033e9c4ef7ad419c036b990e53174b9adbb)

| Chicago seed | Objective controller | Freight candidate |
| --- | --- | --- |
| 7 | Silver, December 1930, 0 automobile loads | Gold, January 1925, 50 automobile loads |
| 8 | Gold, January 1919, 52 automobile loads | Gold, January 1926, 52 automobile loads |

Both candidate finishes crossed the March 1920 event whose confiscation effects are incomplete. They are evidence that supplying factories changes cargo delivery, with a substantial delay on seed 8 and an engine fidelity limitation on the late finishes. The freight controller is an opt-in strategy. [#575](https://github.com/diegoami/rt3engine/issues/575)


## Factory supply without omitted effects

Crossing the Alps provides a second test on the same research commit. Both seeds used the identical default setup within each comparison. The condition requires 30 loads of military freight delivered to the Munich territory.

| Seed | Scripted | Objective | Freight |
| --- | --- | --- | --- |
| 7 | Silver, 27 loads | Silver, 22 loads | Silver, 26 loads |
| 8 | Silver, 25 loads | Silver, 25 loads | Gold, 30 loads |

The seed-8 freight win came in October 1909 and independently replayed 1,034 orders. All finishing gold checks held, and the engine reported no omitted effects in the six starts. The 15-year Chicago tests also compared the two objective policies with the March 1920 human confiscation outside the run. Freight moved 30 automobile loads on seed 7 versus zero for objective. On seed 9 it moved 8 versus 54. These runs show a cargo and seed trade-off. [Crossing the Alps walkthrough](walkthroughs/crossing-the-alps.md)

## Chicago after weekly train charges

The paired seed-8 full games on `b96a71da495540a7787a89d15d0b59140503449c` used boot train rules `3`. `objective` earned native gold in January 1922 with 53 automobile loads. The frozen `scripted` policy earned native gold in January 1926 with 67 loads. Both reached the March 1920 human-company event and reported omitted confiscations. These results are diagnostic. [#575](https://github.com/diegoami/rt3engine/issues/575)

The following pairs used revision `1869fed858d64903b20370d63e761b385e76c1e2`, the same weekly train rules and a January 1920 stop. All four started with the same scenario conditions for their seed. Each completed the three connections and the $5 million industry objective. Each reported three omitted property transfers to the USRA at the 1917 choice.

| Seed | `objective` automobile loads | `freight` automobile loads | `objective` industry profit | `freight` industry profit |
| --- | ---: | ---: | ---: | ---: |
| 7 | 20 | 16 | $32.168 million | $38.904 million |
| 8 | 41 | 8 | $23.609 million | $26.911 million |

Factory supply raised reported industry profit on both starts while reducing automobile deliveries. These starts ended below the 50-load target. The next comparison needs to measure actual supply delivered to the manufacturers and the share of service dedicated to finished automobiles.

On the `b96a71d` build, the six-car setting increased the seed-7 cutoff count from 20 to 24 and the seed-8 count from 41 to 53. Seed 8 earned gold in January 1919. A full-horizon recording independently verified all 962 orders, including the USRA asset counts at the earlier choice. [Chicago walkthrough with weekly charges](walkthroughs/chicago-weekly-charges.md)

A separate replay on `3b43df638c3afcc3d31623cb3618a7a79c358bcd` used the same historical weekly train rules and the displayed troop pledge. It earned gold in January 1919 with 53 automobiles and $27.441 million in cumulative industry profit. The 962-order replay had no reported omissions. Its source bundle, executable and recording are preserved separately in the authorized experiment archive.

A separate seed-8 comparison on `f3c27db07b7f403a9a0632e394312ccdc63df77a` used the shorter-braking train rules `4`. At the January 1920 cutoff `objective` had 29 automobile loads, `freight` had 34 and the six-car objective plan had 23. All three remained below the 50-load target and reported omitted transfers at the wartime choice.

## Normal-difficulty pricing

The Normal pairs in this section use their original pinned builds. The game team later updated the frozen policy to use the active payout at every level. The rival-growth matrix uses its separately pinned release. [Upstream forecast correction](https://github.com/diegoami/rt3engine/pull/602)

Britain seed 7 used `b0388d5212a01efd34d063d56b5373162e001349`, boot `level=1` and `trains=4`. The opt-in planner used the currently displayed freight payout and adjusted its express-fare forecast. Both controllers took gold with all finishing checks met and no omitted event effects.

| Controller | Award date | Company cash | Personal net worth | Orders |
| --- | --- | ---: | ---: | ---: |
| `scripted` | November 1841 | $441,271 | $676,116 | 220 |
| `objective` | January 1842 | $689,859 | $886,235 | 254 |

The `objective` recording independently replayed to state `630942a6f5f6590cc3a7c45061259457175ee089a1d9596228cf9e63d94dea2e`. The extra two months and higher finish balances are from the same seed and Normal boot.


Chicago seed 8 subsequently earned Normal gold in January 1921 on `9dfe9d79d9fbc2fd4dcf733c8019549631049f1c`. It used six cars and selected the displayed troop pledge at the wartime choice. The run delivered 51 automobile loads, earned $27.127 million in industry profit and verified all 989 orders. This is a separate build and trial from the earlier Chicago pairs. [Chicago Normal walkthrough](walkthroughs/chicago-normal-gold.md)

The matched Normal search used the same binary, seed, controller and six-car setting. Both answers yielded the same native award, 51 loads, $27.127 million industry profit and $2.602 million final company cash. The default first answer crossed six omitted property effects, with two occurrences each for stations, track and trains. The troop-pledge recording fulfilled the four-load request, reported no omissions and independently replayed to the same verified award. Use the default result for diagnosis and the troop-pledge result for the walkthrough. The walkthrough uses a separate verification on `5cad4ef13edcb58f6088647b64dd8a664e08fac8`, which repeated the same 989 actions and timestamps with `rivals=7` and `rules=10`. [Chicago Normal walkthrough](walkthroughs/chicago-normal-gold.md)

## New Beginnings finance and connections

The seed-10 `objective` recording on `820c0f4f3648bf525cbfb6475eec941d703206f3` matched the frozen scripted search, including the state digest. Both earned silver in December 2021 after connecting Paris to Berlin and London and reaching $18.602 million of the $10 million personal fortune requirement. The replay verified all 934 orders and reported no omitted effects. The $25 million gold target remained unmet. [New Beginnings walkthrough](walkthroughs/new-beginnings-silver.md)


## Ordinary competition on the rival-growth release

Germantown seed 7 used `5cad4ef13edcb58f6088647b64dd8a664e08fac8`, `rivals=7`, `rules=10`, `trains=4` and Normal. Both controllers played to January 1860, with four rivals eligible to score.

| Controller | Rank | Personal net worth | Orders |
| --- | ---: | ---: | ---: |
| `objective` | 1 | $4,660,159 | 740 |
| `investor` | 5 | $125,323 | 2 |

The winning replay matched its recorded state, with a $2,983,202 lead and no omitted effects. [Germantown rivals-7 result](walkthroughs/germantown.md#ordinary-win-with-active-rival-growth)
