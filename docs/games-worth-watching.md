# Games worth watching

*Games of rt3engine: whether the bot wins them in the original too, nobody has tried yet ([what was checked where](evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked)).*

The bot often buys farms and factories first and runs its first train years later. That wins, but there is little railway to see. These ten were **chosen from about 600 games on record** because most of them run trains early and all end with a medal. So they do not show how often the bot wins: [the trials](evidence/bot-trials/README.md) do.

**To watch one:** choose the scenario on the start screen, type the number in *game no.* and click *Watch the bot*. With a command line: `rt3play --bot "South East USA" --seed 301`. *Normal*, without computer players that are added.

| Scenario | Game no. | Begins | Ends with | Trains after 1, 2, 3 and 10 years |
|---|---:|---:|---|---|
| **Coast to Coast** | **326** | 1895 | gold, April 1909 | 4, 11, 18, 60 |
| **South East USA** | **301** | 1835 | gold, November 1846 | 3, 9, 19, 60 |
| **Russia** | **318** | 1858 | gold, May 1877 | 4, 6, 4, 68 |
| **Texas Tea** | **422** | 1888 | gold, November 1915 | 3, 4, 9, 55 |
| **Chicago to New York** | **422** | 1905 | silver, December 1930 | 5, 9, 9, 23 |
| Britain | 423 | 1840 | bronze, December 1865 | 1, 5, 16, 62 |
| Third Republic | 321 | 1871 | gold, June 1886 | 0, 0, 0, 35 |
| British Isles | 316 | 1829 | gold, December 1847 | 0, 0, 0, 39 |
| Japan Trembles | 301 | 1964 | bronze, December 1985 | 12, 14, 17, 10 |
| Eastern China | 326 | 1953 | gold, February 1980 | 0, 1, 3, 29 |

- **The first five** have the most to see from the start, and *Britain* soon after.
- *Japan Trembles* begins with a railway that is there, and with one rival.
- *Chicago to New York* has hardly any trains from 1917 to 1919.
- *British Isles* runs its first train in its fourth year and *Third Republic* in its fifth, and both many soon after. They are here for the country.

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

A number gives the same game only with the same bot and the same engine. **These are of the bot's version 11,** played on 2026-12-30 with vanilla 1.05 and the trains' tenth rules. After a new version

```sh
. .cache/env.sh
tools/games-worth-watching.sh /some/folder/outside
```

plays all ten, in about ten minutes on four cores, and says which go otherwise. The full figures are in [worth-watching.tsv](evidence/bot-trials/worth-watching.tsv). One that goes otherwise is no error: it gets its new figures, or another game takes its place.

**What changed on 2026-12-30.** The bot does not lay a second line beside its own any more ([bot-branch-v1.md](evidence/bot-branch-v1.md)), and trains no longer turn back to their first stop where a new branch leaves the line. All ten went otherwise, most of them better: *South East USA* 301 has its gold again, and *Eastern China* 326 comes to one. Nine numbers stay. *Chicago to New York* 423 is lost now, and 422 stands for it.

A film that was made before shows the game as it was then.
