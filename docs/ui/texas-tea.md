# Texas Tea · borders, freight and the race for gold

**[Open the illustrated guide on the private Drive](https://drive.google.com/file/d/1g6vpyKyv_AR963MdMOQ4s9BfwusoWQyK/view)** · 17 pages · 30 timestamped screenshots · 2026-12-23

Start with the briefing, then read the ledger before spending the last
of the company's cash. You can have an extensive railway and a wealthy
chairman and still be short of bronze. In this playthrough, issuing stock
takes the treasury over the threshold.

## Read the scorecard

The two briefing pages (E01 00:00 and 00:19) give 30 years from January
1888. Each medal adds requirements to the preceding one. The final column
is the **later** Game Status screen, E125 01:36, year 22 of 30.

| First required for | What to check | Target | Observed |
| --- | --- | ---: | ---: |
| Bronze | Company cash | $15,000,000 | $18,059,907 |
| Bronze | Oil hauled | 50 loads | 891 |
| Silver | Coffee hauled from Mexico to the US | 30 loads | 131 reported from Mexico |
| Gold | Personal net worth | $15,000,000 | $48,248,806 |

The progress line abbreviates the coffee condition to its origin. Keep
the destination from the full briefing when planning a route. The ledger
does not reveal how the game treats a transfer or a partial load.

## Build across the river

1. **Check rights separately.** Company Detail → Territories is where
   the manual (pp. 58–59) and Money Matters (3804–3806) explain access.
   Some scenarios charge for entry. The sampled Texas Tea footage does
   not establish a Mexican access purchase, price or starting entitlement.
   Compare the [original track warnings](../evidence/track-refusals-v1.md)
   for water and missing rights.
2. **Choose both banks.** At E60 14:56 near El Paso the German warning
   concerns an endpoint in water. Start and finish on land. At 15:08
   the extension across the river shows a connected preview at $224K.
   This quote is for the candidate. At 19:00 a bridge is visible on the
   branch towards Ciudad Juarea, the spelling used on this map.
3. **Check the footprint.** At 17:44 the station preview is red even
   though the town label indicates coverage. At 19:20 the preview is
   green and the placement instruction appears. By 19:23 the station
   pane is open and cash has fallen from $318K to $118K.
4. **Read the whole itinerary.** E60 19:32–19:42 shows Ciudad Juarea,
   El Paso and a maintenance stop in the draft. After purchase the pane
   shows two rows while the help strip reports five stops. Train 258
   is loading. Do not equate visible rows with the length of a route.

## Plan a coffee run

- At E60 29:36 hover the cup in the Monterrey - Anschluss station pane.
  *Kaffee* shows 2.5 loads at $77. The right side compares Monclova
  ($67) and higher-priced destinations including Austin ($110). This
  is local availability, separate from the company's cumulative haul.
- At 31:40–31:44 follow the first three rows in the train window.
  Monterrey - Anschluss comes first, McAllen second and the McAllen
  service tower third. The commercial stop and the service point have
  different roles. A route can include both.
- At 31:47 automatic cargo management and the apply-to-all box are
  selected. At 31:49 train 260 is loading and the treasury is $80K lower.
  At 31:56 the map shows both cities and the pointer strip reads Mexico.
  This is a candidate cross-border service. The pictures do not identify
  a particular coffee car delivered by train 260.
- Compare E65 64:00. Beaumont has 8.7 loads of oil at $101. Use the same
  price panel to plan a pickup. The briefing attaches a country pair
  to coffee only.

**To verify a delivery**, read Game Status before loading. Record the
cargo actually on the car, where it loaded and where it unloads. Compare
the counter at the border, after unloading and at the next date change.
Isolate other trains. Repeat for a domestic trip, the reverse direction
and a transfer. Until then, the recording supports the displayed target
and total, leaving the credit event open.

## Finish without confusing the two accounts

| E125 | What changes |
| --- | --- |
| 00:13 | Central and Southern has $7,731K cash, 3,840,000 outstanding shares and a $69 quote. Its high market capitalization does not satisfy the cash requirement. |
| 00:17–00:18 | Issue Stock offers 192,000 shares at $50. Deducting the 5% fee from $9.6M leaves $9,120K. Cash becomes $16,851K and shares outstanding become 4,032,000. |
| 00:19–01:00 | The personal portfolio changes while company cash remains $16,851K at both samples. At 01:00, $65,325K of stock less $17,076K of personal debt gives $48,249K net worth at the displayed precision. |
| 01:06–01:12 | The clock speeds up. A victory panel appears over the stock display in December 1910. The frames cannot isolate the exact evaluation tick. |
| 01:25–01:36 | The continue question is followed by the ledger. Verify each measure in the scorecard above. The changing cash balance explains why the final ledger is a different snapshot. |

## Which assumptions travel to other maps?

| Evidence | Implication for future implementation |
| --- | --- |
| [Go West!](../evidence/m10-objective-v1.md) uses one city pair and different deadlines. [GermanTown](germantown.md#verify-the-gold-result) checks a connection, book value, industry profit and competitors. Texas Tea adds conditions within one horizon. | Preserve the current Go West evaluator for its supported map. Represent each new medal with its own conditions and timing. Allow a goal without a city pair. Do not infer the meaning of an event from its English title alone. |
| E60 14:56–19:23 separates a water refusal, bridge, coverage and placement. E60 31:56 displays a country. | Check authority to build, physical feasibility and cargo eligibility independently. Never classify country from a river crossing, town spelling or a red preview. |
| E60 29:36–31:56 and E125 01:36 show supply, route, loading and aggregate credit on different screens. | Preserve cargo type, quantity and origin through transfers for investigation. Test qualified delivery once across save/reload. Keep a train's current stop separate from the cargo's origin. |
| E125 00:13–01:36 and GermanTown E87 00:40 use different financial measures. | Test high book value with low cash, high personal wealth with low corporate cash, and negative personal cash with positive net worth. Render the relevant unit and scope beside each target. |
| E01 uses English. E60 and E125 mix German controls with English scenario text. | Use stable identifiers for actions and goods. Test translated help, long labels and number formatting. Preserve the map's own text. |

The current `engine::session::Objective` and `rt3ctl`'s `map_objective`
are deliberately narrow. At revision `48b2415` the reader looks for
a city pair and derives medal spacing from the bronze year. Keep unsupported
maps explicit until their rules have evidence. These are research cases
for later scope, with no change to M10 or C9.

## Sources and continuation

All timestamps are elapsed minutes and seconds in lynxsupercluster's
Texas Tea files. Local FFmpeg contact sheets guided the search. I checked
the key transitions at higher resolution and used visible help, balances
and lists. No narration, input trace or live original-game run.

| Episode and file ID | Selected coverage |
| --- | --- |
| E01 `m1V9L87lP48` | Opening pages 00:00 and 00:19, factory refusal 11:00. See [first pass](strategy.md#texas-tea--first-recording-pass). |
| E55 `DaJVinoMsT4` | Laredo and cargo comparisons, 58:20–70:00 every 20 seconds, detail 64:00 |
| E60 `KaGzpgDx9DA` | Track and routing, 10:20–21:20 every 12 seconds and 21:40–34:40 every 30 seconds. Closer checks include 14:46–15:20 and 19:20–19:58 sampled as closely as one second, with selected frames at 29:36–32:00. |
| E65 `_VVu_MCoKDA` | 60:00–87:25 every 35 seconds, detail 64:00 |
| E125 `D4KrkDVnNGo` | 00:00–03:00 every six seconds, plus close checks of the issue and 01:05–01:30 every second |

Scouting included available multiples of five and selected material in
E56, E57, E59, E63 and E124. The rest is unreviewed. At inventory time
116 files readable by FFprobe represented 113 episode labels across
E01–E125. E25, E58 and E108 each have two IDs. Use file IDs when resuming.
Avoid partial downloads. The next useful evidence is a territory access
screen and a single controlled change in the coffee count.

```sh
mkdir -p review-tmp/guide
rclone copyto rt3drive:rt3engine/guides/texas-tea-2026-12-23/Texas-Tea-borders-01.pdf review-tmp/guide/Texas-Tea.pdf
sha256sum review-tmp/guide/Texas-Tea.pdf
```

SHA-256 `b6c08bf93b277d807c23af1078ce39e976c012d723ca9d88ae85f74ca7ccbb80`.
