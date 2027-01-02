# From a fresh copy to a watched win

For Windows; on Linux the same with `target/release/rt3play` in place of `tools\play.cmd`. You need
[Rust](https://rustup.rs/) and your own copy of Railroad Tycoon 3, patch 1.05. The game's folder is
only read.

1. **Get the newest version and build it**, in the repository's folder. After each `git pull` it has
   to be built again, which takes some minutes the first time:

   ```bat
   git pull
   cargo build --release -p rt3play
   ```

2. **Name the game once.** Drop the folder that holds `RT3.exe` on `tools\play.cmd`. From then on a
   double click on `tools\play.cmd` is enough.
3. **Watch a recorded win.** *Recorded* on the start screen lists the recorded games, wins first:
   choose one and click *Watch*. They are files that end in `.rt3game`, or folders of recordings, and
   are looked for in a folder `rt3engine-lab` beside `rt3play.exe` or beside your saved games
   (`%APPDATA%\rt3engine\saves\rt3engine-lab`). You can also drop one on `tools\play.cmd`.
   No other program is needed. [How to make such a file](experiments.md#give-a-win-to-others).
4. **Or let the bot play a new game**: choose a scenario with *Other*, then *Watch the bot*. This
   game is kept, and *Watch* beside *Continue* shows it again. With a number typed beside it the bot
   plays one certain game: [ten that are worth watching](games-worth-watching.md).
5. **Or play with the bot beside you**: choose a scenario with *Other*, set *Play with the bot* to
   *yes*, and click *Play*. It proposes, and you choose: [Playing together with the bot](together.md).
6. **Or play yourself**: *Play* and the scenario's name. *Take over* goes on with a game that you watch.

**Who is playing?** In your own game the bar at the top has three buttons, and the one that holds is lit: *I play*, *Together* and
*Bot plays*. You can change at any time, as often as you like.

- *Together* has the bot sit beside you. It asks you before the large things, with several ways to choose from, and does the small ones itself.
- *Bot plays* hands your game to the bot, with your money, once you have said that you mean it. Then the bar has the keys of a recorder:
  slower, pause or go on (`P`), faster, to the next thing, and a year on, with the speed beside them. *Take over* gives the game back to you.

In a window narrower than 1,000 pixels the same stands in the menu (`Esc`): *Play together with the bot* and *Let the bot play*. A few maps
the bot cannot play: there the three buttons are missing, and *Let the bot play* in the menu says why.

## Your first line

The words above the map always say what to do next, and name the towns.
Where they are underlined, a click on them goes to the town they name.

- **A station** (the station hammer) turns and moves to the nearest place where it fits, up to three cells away, as in the original,
  and is turned toward the next town until you turn the dial yourself.
  *Locked* has it stand exactly where you point. Beside the pointer you read which town it would
  serve; it has to be near the mark under the town's name.
- **Track** (the track hammer): drag from a station or from the end of your track, or click *Route* and
  the cheapest line between two stations is laid.
- **A river is wider than it looks**, as in the original: a blue line shows its banks while you build.
  Track goes over it on a bridge. At night the ground is lighter while you build.
- **A train** (the train hammer): buy it, choose its stops, *Dispatch*, and let the clock run with `P`.
- **An old train** breaks down more and costs more a year. *New locomotive* in its pane gives it another
  and keeps its stops; *Copy train* buys one more like it.
- **Other companies:** you may join your track to theirs and run to their stations. They get the part
  of each trip's pay that their track is of the way, so a train between two of their stations brings
  you nothing. The train window says how much it is before you send the train.
- **A city's offer** stands behind its name on the map. Click it in the *Log* to go there. It is paid
  once a station there is joined to another city.

## The campaign

*Campaign* on the start screen has the original's sixteen maps in its four rooms. All are open from
the start; the one that is next is only proposed. The level is *Easy*, *Normal* or *Hard*. Beside a
map stands the best you reached on it: a medal, or a black ribbon after a loss. Only games that you
begin on this page count, and games that go on from a state of one. A game of *Play*, of the bot or
of a sandbox does not.

**With the bot beside you** (*Play with the bot: yes* on this page, or *Together* in the game) a game counts, and its medal is marked: *together*
stands beside it on this page, and the sheet at the end says so too. Win the same medal or a better one alone,
and the mark goes. If the better one was won together, the page says both: *gold, together; silver alone*.
So the owner decided on 2027-01-02. A game that you hand to the bot (*Bot plays*) does not count any more.

*Resign this scenario* in the menu (`Esc`) goes back there and counts as a loss, until you do better;
the game itself is kept. At the end of such a game the card has a button *Campaign* beside *Continue*.
The results are in `campaign.txt` beside the saved games. How they were won, alone or together, stands in
`campaign-together.txt`: an older version of the program does not know it, and keeps every medal. In the original these maps are in the
campaign alone; here they are under *Other* too.

## Keep a state under a name

Your game is kept with each order and as you leave it, so there is one state of it. *Save as* in the
menu (`Esc`) keeps the game as it is now under a name of your own, and yours goes on. *Load* keeps
your game and goes to the start screen, where the states stand in the list with their names. *Continue*
on one begins a **new** game from there: the state stays as it is, as often as you load it. The same
name again takes the place of the older one, and the box says so before. They lie in the folder
`states` beside the saved games.

## While you watch

The view goes to what is built, bought and sent off, and large words say what it is and why. A month
takes two seconds at normal speed, and a whole win ten to fifteen minutes. *Next* goes on at once to
the next thing worth a look, *+1 year* to the next January. If you move the map the view stays with
you, until *Go along again*. You can open every list and sheet, but give no order.

## Keys

The same list is in the game: `Esc`, *Shortcuts*.

| Key | What it does |
| --- | --- |
| `Esc` | Closes what is open; else opens the menu, and the game waits. There are the options, the shortcuts, and the ways out |
| `Tab` | Puts all panels away, and brings them back; *Hide* in the bar does the same |
| `H` | Opens the log of all that happened, back to the first day |
| `P` | Pauses, and goes on |
| Arrows, `+` `-`, `Q` `E`, `Home` `End` | Move, zoom, turn and tilt the view; the mouse drags, and its wheel zooms |
| `F` | Find a town by its first letters |
| `Shift+0` to `Shift+9`, `0` to `9` | Keep this view under a figure, and go back to it (in the train window the figures are stops) |
| `Page Up`, `Page Down` | The train, station or company before and after the one you look at |
| `V` | Changes between the map and the 3D view |
| `F8` | Changes between the graphics card and the processor |
| `F9` | Shows who draws the 3D view, and how long a picture takes |
| `S` | Saves a game that you play. Closing the window saves it too |

On Windows `Alt+F4` does not close the window. Its cross does, and `Esc`, *Quit*.

## How it looks, and how fast

- **The graphics card draws by itself** where there is one that can, and else the processor. *Graphics*
  on the start screen, *Options* in the menu and `F8` change it, and it is remembered. A card that fails
  is let go of, and the game goes on.
- **If it is slow**, look with `F9` who draws and for how long. A smaller window helps most where the
  processor draws.
- **The size of the panels** is in the menu's options: 75 to 150 per cent, as far as the window has room.
  At 1920 x 1080 up to 110, at 2560 x 1440 up to 125. Windows counts a scaled screen smaller: one of
  2560 x 1440 at 150 per cent is 1707 x 960 for the program.
- The options have the speed too, and which events are told in the upper left.
- **The view moves** while the pointer rests at the window's edge, unless a button lies there or a sheet
  is open. *The pointer at the window's edge* in the options turns that off.

Everything that is set is kept beside the saved games, in `%APPDATA%\rt3engine\saves`.

[Playing 1.06](playing-1.06.md) · [going on from a saved game of the original](original-saves.md) ·
[more about watching, sharing and filming](experiments.md#watch-a-win)
