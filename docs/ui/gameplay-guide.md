# Go West! gameplay guide

**[Open the illustrated guide in Google Drive](https://drive.google.com/file/d/1O7Lz42ouFWKWIyhp6GJwFO18b5l8Cmfx/view)** · 29 pages · 56 timestamped screenshots · private project account

Use this guide to learn the original game before working on the native client.
The first route in the recording runs between Boston and Lowell. The
campaign objective is Boston to Buffalo. Select any chapter in the PDF
index and use Index to return. Download the PDF if the preview ignores links.

| Chapters | Try it in the original interface | Recording |
| --- | --- | --- |
| 1–3 | Read the conditions, open the startup row and find the station list in the middle of the grid. | E1 00:01–00:22 |
| 4–5 | Choose the top middle hammer, preview Boston, check the change in cash and inspect the station. | E1 01:29–01:54 |
| 6–10 | Survey Lowell, take the top left track tool, recover from a red connection warning and place the second station. | E1 03:48–05:13 |
| 11–12 | Point at individual goods. Compare the available quantity and price at the bottom with demand on the right. | E1 05:15–05:29 |
| 13–17 | Dismiss an early Buy warning. Select Lowell then Boston on the upper route map, check both rows, inspect cargo and buy. | E1 06:10–07:06 |
| 18–21 | Open View Trains, double-click a row and inspect a car, oil and water. Click the lower arrow beside the train identifier to cycle. | E1 18:42–19:04 |
| 22–24 | Add a train with Boston first. Compare both cargo rows after applying one consist to all stops. Check the speed banner. | E1 27:56–29:00 |
| 25–28 | Inspect a longer route, pause, read the expanded roster, compare reports and return to the line. | E2 12:00, 33:00 · E13 03:00, 31:30, 64:00 · Recap 01:15, 01:45, 03:45 |

## Industry, freight, competitors and financing

Continue with the [illustrated GermanTown guide](germantown.md) for buying
a brewery, building a mill, trading shares and dealing with competitors.
Its chapters 23–24 revisit Go West E1 07:43–07:48. Gateway Eastern opens
Company Detail → Bonds, checks a $500K offer at 11% with a 2% fee and
returns with debt still zero. Compare GermanTown chapter 19 for an accepted
issue. The [freight exercise](strategy.md#follow-the-freight) explains
how a factory can receive supplies even before you serve it by rail.

## Evidence and retrieval

[File keys and initial sampling](../evidence/original-ui-reference.md#coverage) ·
[Original widget inventory](original-widgets.md) · [Native plan](visual-plan.md)

Additional review for the guide on 2026-12-22 used local FFmpeg frames,
including E1 01:45–01:56 and 05:12–05:31 at one-second intervals,
17:50–19:26 every four seconds and 18:42–19:10 every second, plus
E13 00:00–61:30 every 90 seconds. Checked the illustrated moments at
their elapsed times. The arrows in chapter 21 have both visual and
hover-help evidence. The exact input sequence for opening the naming
dialog is unknown. The guide covers the first service and selected
management views. It does not document a complete medal run.

For a development session with the private remote, retrieve the PDF
under the ignored working directory and verify it before use.

```sh
mkdir -p review-tmp/guide
rclone copyto rt3drive:rt3engine/guides/go-west-2026-12-22/Go-West-illustrated-guide.pdf review-tmp/guide/Go-West.pdf
sha256sum review-tmp/guide/Go-West.pdf
```

Expected SHA-256 `f2d9d160c9e3fb5ab16ef69b519a93e451d3928bd46cba4b1eb0561e38d74d61`.
Keep the screenshots and PDF private under the [artifact rules](../artifacts.md).
