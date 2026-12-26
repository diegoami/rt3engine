# Human-seat fair-play validation

The vanilla 1.05 installation supplied maps, industry inventories and opening company finances. The opt-in `objective` and `freight` controllers use the human seat and submit orders through the same session validator as a player. Costs, territory restrictions, company accounts, event consequences, rival policy and the game RNG are owned by the session.

| Planner input | Player-facing source |
| --- | --- |
| Medal requirements, credited cargo and deadlines | The objective pane |
| A pending scenario choice | The displayed question and answer labels |
| Build costs, slopes and path access | Route and station placement previews and the territory display |
| Cargo offers, unmet demand and production inputs | Station listings and industry recipes |
| Locomotive availability and operating costs | Train purchase quotes and financial reports |
| Past route earnings and company assets | Train and company reports |
| A bond, share purchase or merger | The current quote or offer for that transaction |

## Installed checks

The checks below used source `820c0f4f3648bf525cbfb6475eec941d703206f3` and the `vanilla-105` profile. The recordings booted with costs `1`, events `1`, money `2`, rivals `6`, rules `9`, territories `1` and trains `2`. The complete boot and accepted orders are preserved with the recordings.

| Player action | Observed result |
| --- | --- |
| Crossing the Alps, seed 11, April 1875, attempt to build track | The validator returned `TooExpensive`, left company cash at $487,239 and appended no accepted order. |
| Crossing the Alps, seed 11, April 1890, attempt to cross a territory | The validator returned `NoRights`, left company cash at $3,727,477 and appended no accepted order. |
| Orient Express, seed 7, March 1906, attempt to buy territory access | The validator returned `AccessTooExpensive`, left company cash at $3,969,067 and appended no accepted order. |
| Orient Express, seed 7, January 1880, answer a scenario question | Accepted order 1 answered displayed choice 1 for event 7. The full 1,749-order recording replayed to silver and reported no omitted event effects. |
| Crossing the Alps, seed 11, January 1875, scout a station through normal placement and undo | Order 1 charged $50,000. Order 2 restored company cash from $1.05 million to $1.10 million in the same tick. The player-facing `sim session order` command accepted the same two orders from the exact boot. Its reopened session matched the saved state. |

The full Alps recording applied 1,075 orders and independently matched state `1b655abe754296348a6380123cc4781078609d8a1c428fa295eda35622950df4`. The Orient Express recording matched state `6e36edcfbfba549ce9f333974a9aa357cd6cce20cda43ebc0a8a97e36378071a`. The manual station and undo replay is on private Drive under `rt3engine/experiments/2026-12-26-human-seat/fair-play-alps-public-orders-820c0f4f`.

On Normal, Chicago seed 8 offered its wartime question in the ordinary event pane. At tick 4680, order 862 selected the displayed troop pledge. Reopened news confirmed eight credited troop loads against the requirement of four. The gold replay applied all 989 accepted orders and recorded no omitted effects at source `9dfe9d79d9fbc2fd4dcf733c8019549631049f1c`. [Chicago Normal walkthrough](walkthroughs/chicago-normal-gold.md)

The frozen `scripted` planner can consult the scenario loss trigger as a deadline fallback. Competitive walkthroughs use the opt-in public-objective path. Issue #556 remains open on the frozen policy's observation boundary. This audit establishes legality in rt3engine for the recorded orders. A claim about the original commercial executable requires independent reproduction. [#556](https://github.com/diegoami/rt3engine/issues/556)
