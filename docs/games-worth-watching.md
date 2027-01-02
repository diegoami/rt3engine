# Games worth watching

*Games of rt3engine: whether the bot wins them in the original too, nobody has tried yet ([what was checked where](evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked)).*

These ten were **chosen from 214 games of the bot's version 14** because they run trains from the first year on, haul much for farms, mines and factories, and all end with a medal. So they do not show how often the bot wins: [the trials](evidence/bot-trials/README.md) do. In half of its games it still buys farms and factories first and runs its first train years later.

**To watch one:** choose the scenario on the start screen, type the number in *game no.* and click *Watch the bot*. With a command line: `rt3play --bot "South East USA" --seed 301`. *Normal*, without computer players that are added.

| Scenario | Game no. | Begins | Ends with | Trains after 1, 2, 3 and 10 years | Loads for industry a year |
|---|---:|---:|---|---|---:|
| **Russia** | **461** | 1858 | gold, March 1875 | 7, 13, 20, 72 | 294 |
| **Eastern China** | **463** | 1953 | gold, March 1980 | 8, 14, 17, 23 | 360 |
| **Texas Tea** | **463** | 1888 | gold, July 1916 | 5, 7, 8, 30 | 189 |
| **Argentina Opens Up** | **441** | 1880 | gold, September 1905 | 5, 8, 8, 16 | 132 |
| **South East USA** | **301** | 1835 | gold, July 1847 | 5, 9, 16, 60 | 104 |
| Central Pacific | 442 | 1855 | gold, August 1872 | 4, 11, 13, 21 | 64 |
| Chicago to New York | 463 | 1905 | silver, December 1930 | 10, 11, 10, 45 | 143 |
| Japan Trembles | 463 | 1964 | silver, December 1985 | 16, 14, 11, 23 | 91 |
| Britain | 462 | 1840 | bronze, December 1865 | 5, 12, 19, 61 | 88 |
| British Isles | 442 | 1829 | gold, December 1850 | 1, 4, 7, 15 | 59 |

- *Loads for industry* are those that trains fetch from farms, mines and factories and those they bring to them, over the whole game.
- **To see goods:** *Eastern China* and *Russia* haul most of them. In *Texas Tea* and *Central Pacific* the bot puts twelve stations at industry beside its own track, in *Argentina Opens Up* and *Britain* nine.
- *Japan Trembles* begins with a railway that is there, and with one rival.
- *Chicago to New York* has hardly any trains from 1917 to 1919.

## As a film

On your own PC, in the repository's folder, in one command. It needs the program `ffmpeg` (`winget install Gyan.FFmpeg`, then a new console):

```bat
target\release\rt3play.exe --bot "South East USA" --seed 301 --path C:\games\RT3 --size 1920x1080 --film-ticks 8 --film-fast --no-panels --film win.mp4
```

- `--path` is the folder of your Railroad Tycoon 3. No window opens; at the end the program says how long the film is.
- The graphics card draws it, if there is one that can. The first line says who draws. Without one the processor draws a plainer picture.
- `--film-fast` makes about four minutes of it. Leave it out for a longer film, about five and a half.
- It has the music and the sounds of the original; `--film-sound no-music` or `none` leaves them out.
- [More about films](experiments.md#as-a-film). A film has the original's own pictures and sounds: it is for you, and stays out of Git.

## Whether they still go so

A number gives the same game only with the same bot and the same engine. **These are of the bot's version 14,** played on 2026-12-31 with vanilla 1.05 and the trains' tenth rules. After a new version

```sh
. .cache/env.sh
tools/games-worth-watching.sh /some/folder/outside
```

plays all ten, in about ten minutes on four cores, and says which go otherwise. The full figures are in [worth-watching.tsv](evidence/bot-trials/worth-watching.tsv). One that goes otherwise is no error: it gets its new figures, or another game takes its place.

**What changed on 2026-12-31.** The bot hauls a third more for industry and more often runs a train early ([bot-yield-v1.md](evidence/bot-yield-v1.md)). All ten of the list before went otherwise: *Eastern China* 326 is lost now, *Third Republic* 321 and *British Isles* 316 still run no train in their first three years, and *Coast to Coast* 326 has none after ten. Only *South East USA* 301 stays; the other nine are new numbers.

A film that was made before shows the game as it was then.
