# Strategy guides and the original tutorials

2026-12-22 · [Go West! railway guide](gameplay-guide.md) · [GermanTown economy guide](germantown.md)

For a first playthrough, use **Tutorial → Operations**, then **Money
Matters**. For research, start with the question in the table and compare
the lesson with a recorded game. The two tutorials use their own maps
and examples. A price, available building or restriction in one scenario
need not carry over to another.

## Where to look

| Question | In-game lesson or primary source | Recorded example |
| --- | --- | --- |
| How do I get a railway working? | Operations, language IDs 3739–3791. Learn camera movement, company formation, track, stations and the first train. | Go West chapters 1–17 |
| Should I raise debt or equity? | Money Matters 3792–3803. Check credit, issue a bond, then compare issuing shares. Company Detail also has territory access, 3804–3806. | GermanTown chapters 16–20 and 23–24 |
| Who owns the competition? | Money Matters 3807–3818. Change player portraits, compare holdings and purchasing power and inspect a share. Return to your own portrait before trading. | GermanTown chapters 11–15 and 21–22 |
| Why does freight move without my train? | Money Matters 3819–3832. Start with steel, then compare an isolated source with an easily reached one. | GermanTown chapters 3–5 and field exercise |
| Should I buy, build or upgrade? | Money Matters 3832 and the manual pp. 40–41. Compare the cost of ownership, raw inputs, capacity and demand for the product. | GermanTown chapters 5–10 |

The installation contains `Data/Tutorial/Tutorial_1.gmp` and
`Tutorial_2.gmp` under the same directory. The table indexes lesson
text in `Data/Language/RT3.lng`. The tutorial entry and early Operations
flow are also visible in [captures 06–13](../evidence/original-ui-reference.md#play-observations).
The language records were read directly. This pass did not run the tutorials.

## Follow the freight

1. **Start without trains.** In Overview → Cargo Supply, select one
   ordinary freight type. Locate black load markers and compare the price
   under the pointer with the available amount. Find a low-price source
   and a higher-price consumer. The tutorial uses steel near Milan and
   Turin, then compares supply near Ljubljana.
2. **Compare land and water.** Keep the camera fixed. Record quantities
   and prices at a producer, a river bend and a destination. Run slowly
   for several game dates. Repeat across difficult terrain. Middlemen
   move freight by overland cart, along rivers without ports and between
   ocean ports. These alternatives can narrow price differences before
   rail arrives. The manual and tutorial describe open-land movement.
   Whether a separate road network constrains it remains unverified.
3. **Add a short link.** Connect stations near the source and market.
   Watch cargo concentrate at stations and check what boards. Local
   hauling can connect a supplier outside the immediate station area to
   the railway and distribute arrivals beyond it. A route parallel to easy
   water transport may have little price advantage. Compare a route
   crossing a barrier instead.
4. **Check the factory.** Compare loads consumed, loads produced and
   annual profit. A factory can receive inputs without a direct train.
   Record the price and quantity of its output separately. A falling
   pile alone cannot distinguish consumption, onward movement or pickup.
5. **Try the exception.** Passengers, mail and troops have destinations
   and need rail. Look for an onward connection instead of searching for
   the most expensive destination colour.

Sources are the [publisher's manual](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7610/manuals/manual_en.pdf?t=1569013196),
printed pp. 26–27, 38–41 and 68–77, and Money Matters 3820–3832.
ID 3829 reverses the price direction in one example. Its concluding
rule, ID 3824 and the manual support the higher destination price.
Use that as a route-selection heuristic. Exact routing costs, update
cadence and load allocation require measurements.

## Strategy reading

- [Scott “Zoogz” Jamison, Railroad Tycoon 3 Guide and Walkthrough](https://gamefaqs.gamespot.com/pc/534361-railroad-tycoon-3/faqs/49084).
  Use §§3.2–3.5 for competition, industry and cargo, §4 for controls
  and §§5.1.1–5.1.2 for the two campaigns. Compare the suggested
  Chicago/Milwaukee and Detroit/Toledo/Cleveland starting areas with
  the resources generated in your own scenario.
- [StrategyWiki, Railroad Tycoon 3 gameplay](https://strategywiki.org/wiki/Railroad_Tycoon_3/Gameplay).
  Use the panel descriptions to distinguish issuing company shares
  from trading a personal holding. Check the two different overlays
  for cargo prices and business profitability.
- [Original manual](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7610/manuals/manual_en.pdf?t=1569013196).
  Read chapters 8–9 for competitors, takeover, merger, bonds, margin
  and short sales. Use chapter 10 for freight and express destinations.
  The local copy is `manual.pdf` under `RT3_HOME`.

For project work, treat a walkthrough as advice, a tutorial as the game's
explanation and a recording as evidence of a particular run. Record the
specific map, date, control and before/after values when testing an engine
rule. Preserve contradictory observations and link to the source rather
than copying a guide into Git.

## Texas Tea · first recording pass

**2026-12-23 follow-up.** The [Texas Tea guide](texas-tea.md) now covers
the El Paso crossing, a coffee service to McAllen, stock issuance and
the victory ledger. The original sampling notes below describe day one.

The lynxsupercluster Texas Tea E01 recording (`m1V9L87lP48`) opens in
January 1888. Read both pages of the briefing at 00:00 and 00:19.
The 30-year challenge tests three distinct kinds of progress.

| Medal | Additional condition to track |
| --- | --- |
| Bronze | $15M company cash and 50 loads of oil hauled |
| Silver | Also haul at least 30 loads of coffee from Mexico to the US |
| Gold | Also reach $15M personal net worth |

Do not substitute GermanTown's book value for cash, or an industry's
output for qualifying deliveries. At 03:30 a bond offer quotes $500K,
11% interest and a 2% fee. At 11:00 a $1.3M toy factory purchase is
refused against a treasury of $330,055. The two frames show an offer
and a refusal. They do not prove which earlier expenses caused the gap.

This pass sampled 00:00–14:30 every 30 seconds and checked the briefing
transition at 00:17–00:27. Next, compare the ledger before and after an
oil delivery and a cross-border coffee delivery. Track personal holdings
separately. Identify episodes by video ID because two different files
carry E25 and two carry E58. Skip incomplete downloads.
