# Playing 1.05 and 1.06 side by side

rt3engine plays the original game, patch 1.05, and the data of the unofficial
community patch 1.06. This page is for a player who has both.

> **1.06 is played by six of its own rules so far, and else by those of 1.05.** You get
> the patch's data: its recipes, and with the full patch its locomotives, cargoes and
> industries. On the game's own maps the patched program does seven things differently
> ([in full](evidence/rules-106-v1.md), [#455](https://github.com/diegoami/rt3engine/issues/455)).
>
> **In new games of 1.06, except *Go West!*:**
>
> 1. a station's price is not held down to where its cargo last went;
> 2. goods delivered at a loss cost the company money;
> 3. a value that an event sets for a time returns to what it was;
> 4. an event can bring a depression (*New Beginnings*, January 1999);
> 5. a rival's train waits for a load at its first stop;
> 6. a train told to take **one** cargo alone, by its name, takes it even at a loss. The sheet says
>    what a load will cost. Name a second cargo, and it takes neither at a loss.
>
> **Not yet:**
>
> 7. rivals buy industry in any month.
>
> A game of 1.06 keeps the rules it was begun with. The file menu says how many it has.

## Three folders

| Version | Its name here | The folder holds |
| --- | --- | --- |
| RT3 1.05 | `vanilla-105` | the original game with patch 1.05 |
| RT3 1.06 | `community-106` | a copy of it with the patch, none of its extras chosen |
| RT3 1.06 full | `community-106-full` | a copy of it with the patch and all its buildings and locomotives |

- **Keep each in a folder of its own.** Copy the whole folder of 1.05 first, then
  install the patch on the copy.
- You need only those you want to play. 1.05 never needs 1.06.
- Another choice of the patch's extras is not one of the three and is refused.
- rt3engine only reads these folders. The folder's name does not matter.

## Name each folder once

**Linux and WSL**

```sh
target/release/rt3play --path "$HOME/games/RT3"
target/release/rt3play --profile community-106 --path "$HOME/games/RT3-106"
target/release/rt3play --profile community-106-full --path "$HOME/games/RT3-106-full"
```

In WSL a Windows folder is, for example, `/mnt/c/Games/RT3`.

**Windows** (PowerShell, in the repository's folder)

```powershell
target\release\rt3play.exe --path "C:\Games\RT3"
target\release\rt3play.exe --profile community-106 --path "C:\Games\RT3-106"
target\release\rt3play.exe --profile community-106-full --path "C:\Games\RT3-106-full"
```

For 1.05 you can also drop the folder on `tools\play.cmd`. That does not work for
1.06.

Each command opens the game, which remembers the folder for that version. Quit and go
on with the next. Instead of this you can set `RT3_HOME`, `RT3_HOME_106` and
`RT3_HOME_106_FULL`; a variable goes before a remembered folder.

## Choose a version, and go back

- **Every start is 1.05**, whatever you played last.
- On the first screen the button beside *Quit* names the version. Click it for the next:
  RT3 1.05, RT3 1.06, RT3 1.06 full, and 1.05 again. The saved games shown are that
  version's.
- To begin with 1.06 from a command or a shortcut, add `--profile community-106` or
  `--profile community-106-full`. It holds for that start only.
- To go back to 1.05, start without it, or click on.

## Your games

- Games are kept in `rt3engine/saves` under `~/.local/share` (Linux, WSL) or `%APPDATA%`
  (Windows), or in the folder `RT3_SAVES` names. Those of 1.06 are in `community-106` and
  `community-106-full` inside it.
- **A game stays with its version.** It is not converted, and moving its files into
  another folder does not change it.
- **Games from before 1.06 was supported are games of 1.05.** They open as ever.
- A game of 1.06 also needs the very data it was begun with. You may move or copy the
  installation.
- To keep a game safe, copy both of its files, for example `go-west-001.json` and
  `go-west-001.orders.jsonl`.

## Maps and saves of the original

| File | 1.05 | 1.06 and 1.06 full |
| --- | --- | --- |
| The maps that came with the game | played | played |
| A map from 1.05's editor | `rt3ctl` only; not tried | `rt3ctl` only; not tried |
| A map from 1.06's editor | no | `rt3ctl`, unless it uses something that only 1.06 has; then it is refused and says what |
| A save of 1.05 | [`rt3ctl` only, with one plain line](../README.md) | the same |
| A save of 1.05 with one of the eight locomotives of *Coast to Coast* | no; `rt3ctl save inspect` lists it | the same |
| A save of 1.06 | no | not yet; `rt3ctl save inspect` lists it |

A map belongs in the `maps` folder of the installation that is to play it. rt3engine's own
games cannot be opened in the original.

## The command line

`rt3ctl` takes the same names, and one folder with `--path` or the variables:

```sh
export RT3_HOME="$HOME/games/RT3" RT3_HOME_106="$HOME/games/RT3-106"
target/release/rt3ctl sim session init --checkpoint a.json --log a.jsonl --map "Go West!" --months 24
target/release/rt3ctl sim session init --checkpoint b.json --log b.jsonl --map "Go West!" --months 24 --profile community-106
target/release/rt3ctl sim session step --checkpoint b.json --log b.jsonl --ticks 30 --profile community-106
target/release/rt3ctl sim session resume --checkpoint a.json --log a.jsonl
```

In PowerShell set a variable with `$env:RT3_HOME_106 = "C:\Games\RT3-106"`. Name the
profile at every step of a 1.06 game.

## When it is refused

Nothing is changed by a refusal: neither the game's files nor the installation.

| It says | Do this |
| --- | --- |
| The folder holds RT3 1.06, not RT3 1.05 (or the other way) | Click the button to that version, or name the right folder with `--path` |
| The folder holds something other than that version alone | Two versions were installed into one folder, or other extras were chosen. Install into a fresh copy of 1.05 |
| It is not a whole installation | Copy the whole folder again: `Data` and `maps` are needed |
| This is a game of RT3 1.06 (or 1.05) | Choose that version and continue it there |
| The installation's data is not what this game was begun with | Put the earlier data back, or name the folder that has it |
| The program stopped while an order was being saved | Run `rt3ctl sim session recover --checkpoint <game>.json --log <game>.orders.jsonl`, with `--profile` for a game of 1.06 |
| This game is open in another window | Close it there |

`rt3ctl inventory --path <folder>` lists what a folder holds, whatever it is.

## What has been tried

The Linux commands above were run on Linux. **The Windows commands were not run**, and nobody
has yet played 1.06 by hand; a program's mouse has. What is tested, and what is not, is in
[profile-qualification-v1.md](evidence/profile-qualification-v1.md).
