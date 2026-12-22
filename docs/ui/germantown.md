# GermanTown · industry, freight and finance

**[Open the illustrated draft on the project Drive](https://drive.google.com/file/d/1IGwPG5OIc0Bavm8Ul3v3wXO5AeIdmyC2/view)** · 26 pages · 48 screenshots · 2026-12-22

This second guide follows the original *Germantown, U.S.A.* campaign.
For laying the first line and buying a locomotive, start with [Go West!](gameplay-guide.md).
For the game's own lessons and outside advice see [tutorials and strategy](strategy.md).
These are instructions for the original game. They add no native release claims.

## Start with the win conditions

Open **More** on the first briefing. Connect St. Louis and Cleveland by the
end of 1880. You can start one company. Check company book value in the
ledger separately from cash and the market value of your shares.

| Medal | Book value | Industry profits | Competition |
| --- | ---: | ---: | --- |
| Bronze | $10M | — | — |
| Silver | $25M | $5M | — |
| Gold | $40M | $10M | Be the only railroad still in business |

E01 00:00–00:10, PDF chapter 1. The briefing establishes the goals.
The final adjudication is still open.

## Find freight before building

Choose the globe at bottom right → **Cargo Supply** → **All**. Black car
symbols show available amounts. Choose one commodity to see prices.
Red is cheaper, green more expensive. Check quantity under the pointer.
At E01 02:45 the livestock readout gives a price of $114 with none
available there. The Profitability overlay uses similar colours for a
different question, whether a building or train earns money.

At E05 42:02–42:06, compare All with Wool around the St. Louis river bend.
The marks extending along the water are a reason to investigate that
corridor. They do not establish which direction any single load travelled.

A possible chain from the game's [Money Matters lesson](strategy.md#follow-the-freight):

```mermaid
flowchart LR
  A[Sheep farm] -->|overland or river| B[Station A]
  B -->|train| C[Station B]
  C -->|local haul| D[Textile mill]
  A -->|direct non-rail freight| D
  D -->|clothing| E[Town]
```

A river can feed a station or compete with your line. Compare the price
gap along a river with one across a ridge. Follow input and output prices
separately. Wool arriving at a mill and clothing leaving it are two
different markets. PDF chapters 3–5 and the final field exercise.

## Own the industry

**Buy an existing factory.** Use Overview → Profitability to locate a
candidate. Select the building, compare completed years and use the cube
to see its inputs, outputs and capacity. E01 02:15–02:20 shows a mill
turning cotton or wool into clothing. Click **Buy**, check the price and
confirm. At E20 32:00–32:01 a brewery costs $1.4M. Company cash falls
from $3,443K to $2,043K. **Sell** and **Upgrade** appear and the old
accounts remain. The company now bears future losses as well as profits.

**Build a new factory.** Open the station hammer at top centre. Choose
the lower-right list in its tool pane. Scroll past the hotel and other
services to **Textile Mill**. Check supplies, return to the list and move
the preview to a legal site. Click once. At E05 41:40–42:18 the mill
costs $1,200K, leaving $142K of $1,342K. Inspect it again. Its accounts
start at zero. Compare that with the acquired brewery. Choices vary by
scenario and year. PDF chapters 5–9.

**Upgrade only after checking throughput.** At E15 06:03–06:07 the Tool
and Die plant offers to double capacity for $910K. The production view
still shows three loads a year afterwards. The quote is visible, an
accepted upgrade remains unconfirmed. PDF chapter 10.

## Keep three kinds of money separate

| What you want to do | Where to click | How to check it |
| --- | --- | --- |
| Buy shares personally | Bottom middle **Stock Market** → own portrait → company row → **Buy**. Read any margin warning before accepting. | E15 01:35–01:45 shows Saginaw Southern holdings go from 13K to 18K. E20 30:25–30:28 shows borrowing and a rise from 191K to 196K in the first holding. Company cash stays $690K in the latter sequence. |
| Sell shares you own | Choose your portrait, find a positive holding and hover **Sell** to check company and quantity. Click and recheck shares held and personal cash. | E01 06:01 quotes 1,000 Elk River shares. The sale itself remains to be captured. Selling beyond your holding risks a short position. |
| Raise corporate equity | Bottom left **Company Detail** → **Stock** → **Issue Stock**. Check net proceeds and confirm. | E15 00:30–00:35 shows 42,000 new shares, raising outstanding shares from 852,000 to 894,000. Cash rises $1,756K. Existing owners now hold a smaller fraction for the same share count. |
| Borrow for the company | **Company Detail** → **Bonds** → **Issue Bonds**. Check rating, principal, fees and interest before OK. | E15 02:26–02:28 shows a $500K bond at 6% and a 2% fee. Cash rises $490K, debt rises $500K. Full-year interest on this issue is $30K. |
| Diagnose refusal or cancel | Dismiss the rating message or cancel the quote. Recheck the debt list. | E02 22:49–22:52 refuses CCC credit and requires B or better. Go West E1 07:43–07:48 shows an 11% quote dismissed with debt still zero. |

PDF chapters 12–20 and 23–24. The market's **Buy** changes a personal
holding. The company's **Buy Back Stock** uses corporate funds. The
[manual, chapters 8–9](strategy.md) explains the distinction and short sales.

## Investigate computer companies

1. Open the ledger's company list. At E03 19:50, Elk River has four
   competitors. Compare revenue, profit and cash independently.
2. Use **Overview → Holdings by Company** to highlight a rival's tracks,
   stations, trains and buildings (manual pp. 26–27). Compare overlap
   with your intended line. In **Stock Market**, select another portrait
   to inspect holdings. Use **View** on a company row for its shareholder
   and price information. Return to your own portrait to trade.
3. For a merger, use **Company Detail → Stock → Attempt Merger**.
   Choose a target and adjust the price. E03 21:15–21:40 shows offers of
   $2,120K and $814K against $621,263 available. Check the shareholder
   vote as well as affordability. Selecting a company or becoming its
   chairman alone does not demonstrate elimination of a rival.

PDF chapters 11–15 and 21–22. These examples show competing businesses
and the tools for dealing with them. They leave the computer's internal
choices and completed merger mechanics open.

## Recording log and continuation

Draft 01 uses local FFmpeg contact sheets and selected source-size
frames with elapsed mm:ss labels. Actions are reconstructed from visible
changes and tooltips, with the tutorial and manual supplying instructions.
No audio, continuous playback or input log. The PDF is organized by task,
so check the episode before comparing balances.

Private source series by lynxsupercluster, *Let's play Railroad Tycoon III
- GermanTown*. These are the illustrated episodes and identifiers.

| File | Primary intervals represented in the PDF |
| --- | --- |
| E01 `zAgNWD1ee2M` | 00:00–02:45, 06:00–06:01 |
| E02 `Ei--4ivkvYs` | 22:49–22:52 |
| E03 `mOfqqigTvVE` | 19:50–21:40 |
| E05 `tImj1Bt7Kz4` | 41:40–42:18 |
| E15 `2W6TLfGOkqs` | 00:30–00:35, 01:35–01:45, 02:26–02:28, 06:03–06:07 |
| E20 `qqvdVuvIjYA` | 27:30, 30:25–30:28, 32:00–32:01 |
| Go West 1 `bJdf1tbNUpg` | 07:43–07:48, comparative example only |

Additional timeline scouting sampled E06, E09, E30 and E40. Other
GermanTown episodes and intervening footage remain unreviewed. At the
inventory check E11 was absent and E47 still downloading. Re-list
completed files before the next pass. Skip partial files.

**Next pass.** Capture a completed personal sale, an accepted upgrade,
a fixed-camera sequence of non-rail freight over several game dates,
the development of a rival network, a shareholder vote and the scenario
result. Pair each with the preceding state and the first visible consequence.
Keep this draft retrievable when adding a dated successor.

Private file on the project remote:

```sh
mkdir -p review-tmp/guide
rclone copyto rt3drive:rt3engine/guides/germantown-2026-12-22/GermanTown-economy-draft-01.pdf review-tmp/guide/GermanTown.pdf
sha256sum review-tmp/guide/GermanTown.pdf
```

SHA-256 `df4e13c0b2ddb5064c713cb772b725f2b9997dac9acb90acdeeacfd4f8184bfd`.
