# Start and continue *Go West!* with the mouse (P1, #337)

`rt3play` with no scenario and no pair opens a launcher: **New Go West!**,
**Continue**, the list of saved games, and **Quit**. The code is
`rt3play::launch`; the binary shows its frames and hands it its polls.
`--checkpoint` with `--log`, and `--scenario`, work as before. The synthetic
scenario that no arguments used to show is `--demo`.

## Starting it

| system | first time | afterwards |
|---|---|---|
| Windows | drop the game's folder on `tools\play.cmd` | double-click `tools\play.cmd` |
| Linux | `rt3play --path "<the game's folder>"` | `rt3play` |

`play.cmd` runs `rt3play.exe` beside it, else the release build. Its console
stays behind the game and holds its messages. The program keeps the console
subsystem: as a windowed program it would print nothing in a terminal, which
the recorded command-line runs depend on.

**The installation** is `--path`, else `RT3_HOME`, else the folder named in
`installation.txt` beside the saved games. The first one named is used, and
must hold `maps/Go West!.gmp`. A good `--path` is written to that file, and
so is `RT3_HOME` when the file names nothing. With none, New and Continue
are disabled and the screen says how to name one.

**The games** are kept in `RT3_SAVES`, else in `rt3engine/saves` under
`%APPDATA%` on Windows, or `$XDG_DATA_HOME`, or `~/.local/share`.

## What it does

**Since 2026-12-23** (#374) *Other*, beside New, turns through thirteen scenarios;
New and New sandbox start the one named, in files of its own name
(`eastern-canada-001.json`). Those beside *Go West!* are judged by their maps' own
rules, and New says which medals this version cannot judge
([scenario-rules-v1.md](scenario-rules-v1.md)). They run for a century.

- **New** makes a pair with the session's own `init --map`, numbered past
  every file there (`go-west-003.json`, `go-west-003.orders.jsonl`), so it
  replaces nothing. It runs for 400 months: past 1866, the bronze year.
  The game opens paused, in 3D, with its briefing.
- **Continue** opens the chosen game, paused, and its button names the
  scenario, the date and the medal. The most recently saved game that can
  be opened is chosen at first; a click on a row chooses another. Five rows
  are a page; Older and Newer turn it.
- **Opening...** is shown before a map is read.
- **Quit** in a game's file menu saves it and ends the program.
- **A pair that cannot be opened** (held by another window, damaged, a
  changed log, another version, a changed map) is explained in words, its
  two files are not written to, and the other games stay usable.

A checkpoint does not record the medal, so the launcher keeps a note beside
each pair (`go-west-003.note`), with the SHA-256 of both files. A note that
does not match, after a CLI command for instance, is not believed: the pair
is opened to see what it is, which replays it.

With an installation the screen is the original's main menu (captures 05
and 19): `Setup_Background.imb` and the blank buttons of
`Setup_Buttons.imb`. The background's picture is 512 of 600 rows and is
stretched to the window; where the original takes the rest from is open.
Without an installation the same layout is drawn plainly.

## Checks

`cargo test -p rt3play --test launcher --bin rt3play`, at 800 × 600, by
polls. Two tests need `RT3_HOME` and one needs a display; each skips without.

| test | what it pins |
|---|---|
| `the_first_start_shows_new_continue_and_quit` | the targets, lettered, inside the window and apart; a click begins and ends on one target |
| `without_an_installation_the_screen_says_how_to_name_one` | New and Continue disabled and explained; nothing is made |
| `the_games_are_listed_newest_first_and_a_row_chooses_what_continue_opens` | order, rows, pages, the choice |
| `a_damaged_game_says_so_and_the_others_stay_usable` | the reason on the screen, the bytes unchanged, the other game chosen |
| `a_new_game_takes_a_number_no_file_has` | numbering, a leftover log included; a map that cannot be read |
| `the_saves_and_the_installation_are_found_where_they_are_named` | both searches, and the remembered folder |
| `new_starts_paused_in_3d_beside_the_saved_games` (installation) | tick 0, 3D, briefing, horizon; a second New leaves the first pair's bytes |
| `continue_brings_back_the_digest_and_the_three_orders` (installation) | two stations and a route: digest, tick 40, orders, pending; the locked and the cut-log refusals |
| `the_program_without_arguments_opens_the_launcher` (display) | the binary itself |

**Made to fail first.** Before the binary was changed,
`the_program_without_arguments_opens_the_launcher` failed on "the launcher's
targets are shown": the program printed only `frames 3`, for the synthetic
scenario. The library was written with its tests; each of these mutations
turned at least one of them red:

| mutation | red |
|---|---|
| a new game reuses the last number | `a_new_game_takes_…`, `new_starts_…`, `continue_brings_…` |
| Continue opens nothing | `the_games_are_listed_…`, `a_damaged_…`, `continue_brings_…` |
| a click may end on another target | `the_first_start_…` |
| a note is believed whatever the files hold | `a_damaged_…`, `continue_brings_…` |
| the oldest game first | `the_games_are_listed_…`, `a_damaged_…` |
| the newest is chosen though it cannot be opened | `a_damaged_…` |
| a failure is not shown | `a_new_game_takes_…`, `continue_brings_…` |
| Opening is not shown | `new_starts_…`, `continue_brings_…` |
| the folder is not remembered | `the_saves_and_the_installation_…` |
| New is offered without an installation | `without_an_installation_…` |
| a horizon of 300 months | `new_starts_…` |
| no briefing | `new_starts_…` |

**The program, by a synthetic mouse on Linux** (Xvfb, XTest clicks): New,
then after a restart with only the remembered folder Continue, run to May
1850, Quit from the file menu, restart, and Continue named May 1850 and
opened at the same tick. A second program refused the game the first held.

## Limits

- Not run on Windows. `tools\play.cmd`, dropping a folder on it and the
  launcher there are for the Windows proof (P5).
- A game interrupted between writing an order and its checkpoint needs
  `rt3ctl sim session recover`; the launcher says so and does not do it.
- When New fails, the screen names the likely causes only: `init` reports
  its reason to the console.
- Games cannot be named or deleted here.
