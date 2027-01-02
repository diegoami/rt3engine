# Play it in the real window on Windows, with one command

For claim C8 of milestone 10b: somebody with a Windows PC and *Railroad Tycoon 3* lets the real program be played with the system's mouse pointer, and looks at the pictures.

```powershell
powershell -ExecutionPolicy Bypass -File tools\windows-play.ps1 -Install "C:\the folder of the game"
```

Needs Rust, a desktop that is unlocked, and a screen with room for a window of 1280 x 960 at its own pixels. `-Install` can be left out where `RT3_HOME` names the folder or the game is in GOG's place. **Leave the mouse alone while it runs**, some fifteen minutes with the building; a bump does no harm, for a window that was moved, resized, covered or left is put back, and so is the pointer. One game alone is played again with `-Only costs-800x600`, or the one with the bot with `-Only together-1280x960`. The original is only read; the games it plays are kept in the run's own folder.

## What it does

1. It prints the graphics card and its driver, and builds `rt3play` and `rt3ctl`.
2. A test plays *Go West!* without a window, drawn by this PC's own card, and writes down every click and the picture that must follow (`crates/rt3play/tests/rehearsal.rs`).
3. `tools/windows-smoke.ps1` clicks the same in the real window: the start screen at 640 x 480 and 800 x 600, then the game at **640 x 480** (sandbox), **800 x 600** (with money) and **1280 x 960** (sandbox). Each game is begun, closed before the train is bought, opened again, won, closed, and opened once more.
   Then it plays the **British Isles together with the bot**, five years at **1280 x 960**, from *Play with the bot: yes* on: [below](#together-with-the-bot).
4. After each click it compares the window with the test's picture, and the title with the orders and the medal. Each closed game is replayed by `rt3ctl` and must come to the same state. What stands open over the world is compared at every click, also after the clock ran. Where a card draws, the world's part of the window is left out, for its sea moves.

**Then look at the pictures**, one for each click, in `target\windows-play\<time>\`: is a word cut, does a thing cover another? They show the original's art: keep them private. `record.json` in each folder says who drew and what was seen.

| Ends with | Means |
|---|---|
| 0 | every check that was made passed. The last lines, and `pictures` in each `record.json`, name the pictures that were **not** compared with the test's, for the clock had run: those only a person can judge |
| 1 | a check failed, or something is missing: the lines with `FAIL`, or the last one, say what |
| 2 | this desktop lets no program move the pointer or read the screen, as in a sandbox or a locked session. It prints the same journey in ten steps for a hand |

`-StartOnly` clicks through the start screen alone and needs no game; the project's checks run that on Windows with every change. `-Renderer cpu` has the processor draw.

## Together with the bot

`together-1280x960` answers each of the bot's questions with the mouse, as a player would: it looks at another way, has a train go with fewer cars, opens *Asks about*, puts the panel aside and takes it back, refuses once, leaves a month to the bot, and takes what it proposes after that. The newspapers and ledgers between are read and closed. The game is closed at a question, opened at the same one, played on into its sixth year, closed, and opened once more.

The bot works as a month begins and the player answers while the clock stands. So every step must come to the same month, the same orders and the same windows as in the test, though years lie between, and **every picture is compared**: the bot's panel, and all outside the world. The world itself is not, for its sea and its trains move. In the end the folder holds the game with its `.record` of at least ten questions.

What to look at by eye: does the map show what the bot means, and can you read the panel without effort?

## Where it has run

| What | Where | Result |
|---|---|---|
| The start screen, two sizes | Windows Server of GitHub's checks, the system's pointer, no graphics card | passed, no pixel differs |
| *Go West!* to gold, three sizes, with a card's camera | Linux, PowerShell 7, the same script with stand-ins for its few calls to Windows; the card is a program that acts as one | passed, no pixel outside the world differs |
| The same by the processor, 640 x 480 | the same | passed |
| Five years together with the bot, 1280 x 960 | Linux, as above, with a program that acts as a card (2027-01-02) | passed in three and a half minutes: 52 of 52 pictures, 23 of them after months had passed, and 19 questions of the bot. **Not yet on Windows** |
| ***Go West!* on Windows, on a real card**, three sizes, twice (2026-12-31) | the owner's PC: Windows 11 at 100 %, NVIDIA GeForce RTX 4090 Laptop GPU (Dx12), driver 32.0.16.2114 | gold in all three, no crash, every closed game replayed to its state; **the file menu lay over the outcome's sheet** (#769, mended since). The script did not say so, nor that it compares no picture after the clock ran (#770, mended since) |

Two faults of the older script were found on the way, and it could not have passed anywhere: its own click overwrote the name of the plan's kind, and it took the processor's camera for the card's, whose view is another, so that a click into the world hit another place. It also did not know that Windows enlarges a program on a screen set to more than 100 %. It now asks Windows for the program's own size, and places its clicks by the window's real one if that is refused; **on such a screen it has not been tried**, and as no picture can be compared there the run fails and asks for 100 % (#771).

## The tests on Windows

The project's checks run on a Windows without a game and without a graphics card, so what needs either skips itself there. With both, on a PC like the owner's:

```powershell
$env:RT3_HOME = "C:\the folder of the game"
$env:CARGO_BUILD_JOBS = "2"
cargo test --workspace --no-fail-fast
```

With more jobs at once Windows can run out of memory while it compiles (*The paging file is too small*, os error 1455, and then errors inside the compiler itself): that is no fault of the code.

**A folder that was cloned before 2026-12-31** may still have the kept games of the tests with Windows' line ends, for git changes no file that it takes for unchanged. Dozens of tests then say *CheckpointCorrupt*. `git ls-files --eol` shows such a file with `w/crlf` beside `attr/-text`; delete those files and run `git checkout -- .`, or clone anew.

In round 2 of the review of `v0.12.0` four of these tests failed there and passed on Linux: they took for granted a card that is a program, a folder with nothing beside the game, and Linux' sines for a game from before `angles` (#768). On 2027-01-01 three more failed there with *Access is denied*: a kept game is written beside and put in the place of the old one, which Windows refuses while a virus scanner has that open. It is tried again for two seconds now.
