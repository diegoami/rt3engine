# Going on from a saved game of the original

For players. Since 2026-12-26 ([#603](https://github.com/diegoami/rt3engine/issues/603)); how it is read and what was compared with the original is in [save-state-import-v1.md](evidence/save-state-import-v1.md).

## How

1. Start rt3engine and choose **Original saves** over the list. It is there if the installation's folder `Saved Games` has any, or the place where Windows keeps them for a game under `Program Files`. The newest are first.
2. Choose one, then **Go on from this save**. The save is looked into, and a page says what the game has and what it has not.
3. **Begin.** The game opens paused. From then on it is one of your saved games, and *Continue* opens it.

A save that lies elsewhere: drop the `.gms` file on `tools\play.cmd`, or start `rt3play --save <file>`.

**Your save is only read, never written.** The new game has a copy of it beside its own files, 10 to 20 MB, for it is worked out from that each time it is opened, and the original writes over its quick save. rt3engine writes no saves for the original: it cannot open games of rt3engine.

## What you have, and what not

You go on with the railway, its trains and books, the towns and their goods, the other companies, and the scenario's goals, news and questions as far as they had come.

**Not taken over:**

- where passengers on their way would change to another train. Those aboard pay their fare at the next stop;
- **a question of the scenario that was open as you saved.** It is not asked again and has no answer. The original does not ask it again either. If you can, answer it there and save once more;
- **famous trains:** rt3engine does not know them yet. Each loses its name, its star and the 20 % more that its passengers pay. The page names them;
- **what you told a train about its priority.** All go by normal priority, and one that you had stopped sets off again. A train that stood broken down runs again at once;
- a margin call that was open, though a new one comes if the debt stays; what you were worth in past years; the chairman's name; older newspapers;
- **a save of 1.05 played as 1.06: a locomotive that an event put on sale is another one.** *Germantown*'s Firefly becomes the F3. 1.06 itself does the same.

## What it cannot take

| It says | It is |
| --- | --- |
| This is a save of RT3 1.06. Change the version with the button below. | a save of the community patch, while the screen is on 1.05 |
| This is a save of RT3 1.05 with a locomotive that rt3engine cannot take into 1.06 yet. | one of eight late locomotives is in it; it plays as 1.05 |
| This save needs data that this installation does not have. | a save of another installation, such as the full patch in the minimal one |
| This save uses a rule of 1.06 that rt3engine does not play yet. | a locked economy, weather, or an event that 1.05 does not know |
| This is a sandbox game. | rt3engine goes on with games of a scenario only |
| Several people play in this game. | the same |
| You have no company in this save. | save again after you founded one. A save from the game's first minute is taken: the company is founded as you begin |
| This file cannot be read as a saved game of Railroad Tycoon 3. | damaged, cut short, or no saved game |

Campaign saves (`.gmc`) are not offered.

## To try by hand on Windows

No test stands for these:

1. The list shows the saves of your own installation, with the right maps and dates, the newest first, as the original's own list has them. If the game is under `Program Files`, Windows may keep your saves in `%LOCALAPPDATA%\VirtualStore` instead. rt3engine looks there too, and of two saves with one name it shows that one, as the original does. This was tried with made-up folders only.
2. Begin from one, play a while, quit, *Continue*.
3. Save in the original over the same quick save, and *Continue* again: the game is still yours from before.
4. Drop a `.gms` on `play.cmd`, from a folder with a space in its name.
5. The original still opens all of its saves.
