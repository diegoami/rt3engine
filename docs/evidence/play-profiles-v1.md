# The profile in the play window (CP7, #458)

How `rt3play` chooses an installation profile, what it keeps apart, and what of
1.06 it draws. The contract is
[compatibility-profiles.md](../compatibility-profiles.md).

**Claim level: this program's own behaviour.** Nothing is compared with the
original's window. New games of 1.06 have four of its own rules, all else goes by those of 1.05
([rules-106-v1.md](rules-106-v1.md), [#455](https://github.com/diegoami/rt3engine/issues/455)).

```sh
cargo test -p rt3play --test profiles --test launcher
```

The roots come from `RT3_HOME`, `RT3_HOME_106` and `RT3_HOME_106_FULL`; what
needs a root that is not named skips and says so. `RT3_PROFILE_SHOTS` names a
folder for pictures, which are private.

## The choice

- **Every start is of 1.05**, also after a game of 1.06. Nothing of an earlier
  run is asked. `--profile` chooses for one run, for the setup screen and for
  `--checkpoint`; a drawn scenario refuses it.
- **On the setup screen**, which is where a game is begun and loaded, the button
  beside *Quit* names the profile (*RT3 1.05*, *RT3 1.06*, *RT3 1.06 full*) and
  goes on to the next. The installation is checked first; its art and its saved
  games are then shown together.
- **Quit** moved to the left to make room. It still lies under the middle of its
  old place, so an accustomed click quits.
- **A profile without a good installation** is shown with the reason and with
  how to name one. Nothing can be started there, and the button leads back to
  1.05 and its games.
- **In a game** the window's title and the file menu's line name the profile. The
  file line, the briefing and the setup screen say by which rules 1.06 is played:
  four of its own in a new game, else those of 1.05 (*Go West!*, and a game kept earlier,
  have none). In the briefing this stands in place of the advice on the first
  line, since the page has no line to spare.
- The setup screen does not claim for 1.06 what the test player reached in 1.05.

## What is kept apart

| | 1.05 | 1.06 and 1.06 full |
| --- | --- | --- |
| Saved games, logs, notes | the folder of saved games, as ever | `community-106/`, `community-106-full/` in it |
| Remembered folder | `installation.txt` there | `installation.txt` in that folder |
| Variable | `RT3_HOME` | `RT3_HOME_106`, `RT3_HOME_106_FULL` |
| A game carries | nothing (version 1) | its profile and content (version 2) |

- Nothing is moved or converted, and an older program does not see the folders.
  There are no autosaves and nothing is cached on disk.
- `--path` is the folder of the profile the program was started with. For another
  one it counts only if it holds that very profile.
- **A remembered or named folder that holds 1.06** is refused for 1.05: the
  screen names what it holds, the button and how to name a folder of 1.05. A
  folder that is refused is not remembered.
- A game in another profile's folder is listed, says where it belongs and is not
  opened. A *Reopen* that is refused leaves the running game and its files.

## What of the patch is drawn

The original takes `PopTopExtraContent` and `UserExtraContent` after its own
archives, the first archive that has a name, and a loose file before any
([profile-catalogues-v1.md](profile-catalogues-v1.md)). The window does the same
for what it draws: models, their textures and the layouts of its windows. 147 of
the patch's textures are `.tga`, all of one form (32 bits, no compression, from
the bottom up); the original asks for `.dds` first, then `.tga`.

| Of the full patch | State |
| --- | --- |
| Ten Wheeler, with its tender (`.tga`) | bought, run and looked at |
| Furnace | stands on the map and was looked at |
| The 18 other new locomotives, the 9 other new buildings | model and texture are found; **not looked at** |
| `DefaultDialog.win`, a loose file | used for the sheets |
| Pictures of cargoes, buildings and locomotives in windows, the whistle, the two editor windows | **not drawn or heard**: this window has no place for them in 1.05 either |

## The journey

By mouse at 800 x 600, in *Eastern Canada* with costs, under each profile: the
setup screen, a new game, two stations, track, a train, its stops, a trip, Save,
Quit; then the program again, on 1.05, a change to the profile, and Continue with
the same state. Under the full patch the train is a Ten Wheeler, which the other
two do not sell. Then 1.05 again, whose first game comes back as it was. No
profile's play changes a file of another's.

**New cargoes are words** at a station, aboard, in the choice, in the ledger and
in orders' descriptions; an order keeps the whole name. **No shipped map lists a
new industry or trades a new cargo**, so this was tried on a copy of *Germantown*
with three names in its lists replaced, as in #453.

## By a person's hands, still to do

1. Start from the icon, change to 1.06 and to 1.06 full, and back.
2. In each, begin a game, build, buy, dispatch, save, close and continue.
3. Look at the other new locomotives as they come on sale.
4. On Windows: drop a folder of 1.06 on `tools/play.cmd`, and read what it says.

The program itself was started on a virtual display on 2026-12-25: the setup screen
on each profile, a game of the full patch with `--checkpoint`, and the refusals.
Nothing was done on a real display or on Windows.
