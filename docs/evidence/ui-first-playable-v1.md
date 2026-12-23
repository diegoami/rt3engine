# The first playable build (V7)

2026-12-22 · Task V7 of the
[backlog](../../BACKLOG.md#native-3d-play-backlog-2026-12-22), issue
[#348](https://github.com/diegoami/rt3engine/issues/348). It asks for
**optional** feedback. It is no Windows acceptance: that is P5 and the owner's
[C9](https://github.com/diegoami/rt3engine/issues/286).

## Start it

Windows: drop the game's folder on `tools\play.cmd` once, then double-click it.
Choose *New Go West!*. Details: [ui-launch-v1.md](ui-launch-v1.md).

## What was run

1. **`mouse_journey.rs`**, over the installation, by pointer polls alone. The
   sites are found in the view as it stands, so nothing but clicks moves it.
2. **The real program under Xvfb**, with `tools/x11-journey.py`: the same clicks
   as X pointer events, one process up to Quit after Route, and a second one on
   the same pair.

| Process | Ended with | The pair then held |
| --- | --- | --- |
| Up to Route, Save, Quit | 0 | 3 orders, tick 0, January 1840, pending |
| Buy, one-stop refusal, second stop, Dispatch, medal, Follow, Run, Pause, Quit | 0 | 5 orders, tick 21, gold in January 1840 |

The launcher was driven the same way apart from this pair: New, Continue after a
restart, a locked game, Quit ([its record](ui-launch-v1.md)).

The script has since been replaced: see [ui-rehearsal-v1.md](ui-rehearsal-v1.md).

## Compared with the original

Installed native frames at 800 × 600 beside the private references, by eye.
Clicks count what the journey needed; the refusals were deliberate.

| Reference | Native state | Clicks | Seen | Still different |
| --- | --- | ---: | --- | --- |
| E1 01:50, 01:54; captures 72, 73 | Station at Boston | 3 | Coast, port, houses, footprint, its two track points, the ring it covers, the town it serves | One station size. The picture is the small station's. Ground is plain, no trees. The ring is a line, not a tint |
| E1 04:09, 04:13; capture 71 | Track refused and drafted | 2 | Reason beside the pointer and in the strip, dashed draft, join marks, grade | No cost. The original's reason has no plate behind it. Route has no counterpart |
| E1 06:17; capture 47 | Train window | 5 | Same frame and places; numbered markers and rows; the radar stays | One locomotive, no figures for it, no cargo. Buy then Dispatch, where the original buys once |
| E1 07:06, E13 64:00; capture 50 | Service, paused | 2 | Train followed, status, both stops, the next one marked | The short pane, without gauges or money. Two stops are text, not car symbols |
| Captures 54 to 58 | Return before buying | 2 | Same date, stations, track and pending objective | One pair a window; no naming of saves |

## Known gaps

- **Route holds the window for about 0.4 s** (release build, loaded machine). A
  press and release inside that time is not seen. The first run of the driver
  clicked faster than a person and lost one that way.
- Gold comes at tick zero, when the train is dispatched. The rule is the
  engine's and is not changed here.
- The clock has one speed. A trip across the map takes minutes.
- Town houses are a declared marker; the ground is untextured (V8); the wheels
  do not turn (V10).
- A medal does not end the game: the train runs on, and the player can lay more.
- Frame times are in [ui-lower-strip-v1.md](ui-lower-strip-v1.md).

## Private evidence

`rt3drive:rt3engine/evidence/ui-v7-2026-12-22-01/`: the installed frames of each
state at both sizes, the captures of the real program, its final pair, the
clicks, the launcher's screens and `SHA256SUMS.txt`. They show the original's
art and stay private.

`rt3drive:rt3engine/evidence/ui-v7-2026-12-22-02/windows/` holds `rt3play.exe`,
`rt3ctl.exe` and `play.cmd`, cross-compiled with MinGW on Linux from the code of
the change that adds this record. Put the three in one folder and drop the
game's folder on `play.cmd`. (The `windows/` folder of `-01` is an earlier build.)

**Under Wine 9 on Linux** that `rt3play.exe` opened the launcher with the
installation's art, made a new game by a click, closed the briefing, opened the
station pane, and saved and ended by Quit with code 0. It has **not been run on
Windows**.

## The build with stations' own track (#353)

`rt3drive:rt3engine/evidence/ui-trackside-2026-12-22-01/` holds the Windows files
of the change that gives a station its own track (`windows/`, use these), a
capture before every click of the journey played again in the real program under
Xvfb with its final pair (`journey/`), and close views of both stations before
and after the line joins them (`stations/`). The first process ended with 0 and
three orders, the objective pending; the second with 0 and five orders, gold in
January 1840, the train on its way in March 1840. The Windows files were
cross-compiled and have not been run anywhere.
