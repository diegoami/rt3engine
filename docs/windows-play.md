# Play it in the real window on Windows, with one command

For claim C8 of milestone 10b: somebody with a Windows PC and *Railroad Tycoon 3* lets the real program be played with the system's mouse pointer, and looks at the pictures.

```powershell
powershell -ExecutionPolicy Bypass -File tools\windows-play.ps1 -Install "C:\the folder of the game"
```

Needs Rust, a desktop that is unlocked, and a screen with room for a window of 1280 x 960 at its own pixels. `-Install` can be left out where `RT3_HOME` names the folder or the game is in GOG's place. **Leave the mouse alone while it runs**, some ten minutes with the building; a bump does no harm, for a window that was moved, resized, covered or left is put back, and so is the pointer. One game alone is played again with `-Only costs-800x600`. The original is only read; the games it plays are kept in the run's own folder.

## What it does

1. It prints the graphics card and its driver, and builds `rt3play` and `rt3ctl`.
2. A test plays *Go West!* without a window, drawn by this PC's own card, and writes down every click and the picture that must follow (`crates/rt3play/tests/rehearsal.rs`).
3. `tools/windows-smoke.ps1` clicks the same in the real window: the start screen at 640 x 480 and 800 x 600, then the game at **640 x 480** (sandbox), **800 x 600** (with money) and **1280 x 960** (sandbox). Each game is begun, closed before the train is bought, opened again, won, closed, and opened once more.
4. After each click it compares the window with the test's picture, and the title with the orders and the medal. Each closed game is replayed by `rt3ctl` and must come to the same state. Where a card draws, the world's part of the window is left out, for its sea moves.

**Then look at the pictures**, one for each click, in `target\windows-play\<time>\`: is a word cut, does a thing cover another? They show the original's art: keep them private. `record.json` in each folder says who drew and what was seen.

| Ends with | Means |
|---|---|
| 0 | all checks passed |
| 1 | a check failed, or something is missing: the lines with `FAIL`, or the last one, say what |
| 2 | this desktop lets no program move the pointer or read the screen, as in a sandbox or a locked session. It prints the same journey in ten steps for a hand |

`-StartOnly` clicks through the start screen alone and needs no game; the project's checks run that on Windows with every change. `-Renderer cpu` has the processor draw.

## Where it has run

| What | Where | Result |
|---|---|---|
| The start screen, two sizes | Windows Server of GitHub's checks, the system's pointer, no graphics card | passed, no pixel differs |
| *Go West!* to gold, three sizes, with a card's camera | Linux, PowerShell 7, the same script with stand-ins for its few calls to Windows; the card is a program that acts as one | passed, no pixel outside the world differs |
| The same by the processor, 640 x 480 | the same | passed |
| ***Go West!* on Windows, on a real card** | | **nobody has run it yet** |

Two faults of the older script were found on the way, and it could not have passed anywhere: its own click overwrote the name of the plan's kind, and it took the processor's camera for the card's, whose view is another, so that a click into the world hit another place. It also did not know that Windows enlarges a program on a screen set to more than 100 %. It now asks Windows for the program's own size, and places its clicks by the window's real one if that is refused; **on such a screen it has not been tried**.
