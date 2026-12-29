# Games worth watching

*Games of rt3engine: whether the bot wins them in the original too, nobody has tried yet ([what was checked where](evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked)).*

The bot often buys farms and factories first and runs its first train years later. That wins, but there is little railway to see. These ten were **chosen from about 600 games on record** because most of them run trains early and all end with a medal. So they do not show how often the bot wins: [the trials](evidence/bot-trials/README.md) do.

**To watch one:** choose the scenario on the start screen, type the number in *game no.* and click *Watch the bot*. With a command line: `rt3play --bot "South East USA" --seed 301`. *Normal*, without computer players that are added.

| Scenario | Game no. | Begins | Ends with | Trains after 1, 2, 3 and 10 years |
|---|---:|---:|---|---|
| **Coast to Coast** | **326** | 1895 | gold, July 1911 | 4, 10, 16, 43 |
| **Russia** | **318** | 1858 | gold, June 1878 | 4, 6, 5, 66 |
| **South East USA** | **301** | 1835 | silver, January 1850 | 3, 7, 11, 65 |
| Texas Tea | 422 | 1888 | gold, July 1916 | 3, 4, 9, 34 |
| Britain | 423 | 1840 | bronze, December 1865 | 1, 5, 13, 55 |
| Third Republic | 321 | 1871 | gold, May 1887 | 0, 0, 0, 30 |
| Chicago to New York | 423 | 1905 | silver, December 1930 | 0, 1, 3, 24 |
| British Isles | 316 | 1829 | gold, December 1848 | 0, 0, 0, 22 |
| Japan Trembles | 301 | 1964 | bronze, December 1985 | 12, 14, 17, 10 |
| Eastern China | 326 | 1953 | silver, December 1983 | 0, 1, 3, 25 |

- **The first four** have the most to see from the start, and *Britain* soon after.
- *Japan Trembles* begins with a railway that is there, and with one rival.
- *Chicago to New York* has no trains from 1917 to 1919.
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

A number gives the same game only with the same bot and the same engine. **These are of the bot's version 10,** played on 2026-12-29 with vanilla 1.05. After a new version

```sh
. .cache/env.sh
tools/games-worth-watching.sh /some/folder/outside
```

plays all ten, in about ten minutes on four cores, and says which go otherwise. The full figures are in [worth-watching.tsv](evidence/bot-trials/worth-watching.tsv). One that goes otherwise is no error: it gets its new figures, or another game takes its place.

**What changed on 2026-12-29.** All ten games of the first list go otherwise now: new games begin with every building where the original puts it, and the bot is another version. Seven numbers stay, with new figures. Three were replaced, by games that version 10 had played in [its trial](evidence/bot-stations-v1.md):

- *Texas Tea* 302 and *Chicago to New York* 325 are lost now. *Texas Tea* 422 and *Chicago to New York* 423 stand for them.
- *Germantown* 312 still ends with a bronze, but has five trains after ten years, and no other *Germantown* on record has more. *Britain* 423 stands for it.

A film that was made before shows the game as it was then: *South East USA* 301 ended with gold in 1846, and ends with silver in 1850 now.
