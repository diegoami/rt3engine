# Games worth watching

*Games of rt3engine: whether the bot wins them in the original too, nobody has tried yet ([what was checked where](evidence/bot-against-lab-v1.md#our-claims-and-where-they-were-checked)).*

The bot often buys farms and factories first and runs its first train years later. That wins, but there is little railway to see. These ten were **chosen from about 460 games on record** because trains run early in them and they end with a medal. So they do not show how often the bot wins: [the trials](evidence/bot-trials/README.md) do.

**To watch one:** choose the scenario on the start screen, type the number in *game no.* and click *Watch the bot*. With a command line: `rt3play --bot "South East USA" --seed 301`. *Normal*, without computer players that are added.

| Scenario | Game no. | Begins | Ends with | Trains after 1, 2, 3 and 10 years |
|---|---:|---:|---|---|
| **South East USA** | **301** | 1835 | gold, January 1846 | 3, 10, 20, 60 |
| **Coast to Coast** | **326** | 1895 | gold, December 1910 | 4, 10, 16, 37 |
| **Texas Tea** | **302** | 1888 | gold, May 1917 | 3, 7, 14, 48 |
| Russia | 318 | 1858 | gold, June 1878 | 4, 6, 5, 60 |
| Chicago to New York | 325 | 1905 | gold, December 1927 | 2, 4, 9, 45 |
| Germantown | 312 | 1850 | gold, December 1880 | 1, 4, 5, 31 |
| Third Republic | 321 | 1871 | gold, December 1887 | 0, 1, 6, 23 |
| British Isles | 316 | 1829 | gold, December 1849 | 0, 0, 0, 42 |
| Japan Trembles | 301 | 1964 | silver, December 1985 | 19, 21, 22, 15 |
| Eastern China | 326 | 1953 | silver, December 1983 | 0, 2, 3, 26 |

- **The first three** have the most to see from the start.
- *Japan Trembles* begins with a railway that is there, and with one rival.
- *Chicago to New York* has few trains or none from 1917 to 1919.
- *British Isles* runs its first trains in its fourth year. It is here for the country.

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

A number gives the same game only with the same bot and the same engine. **These are of the bot's version 8,** played on 2026-12-28 with vanilla 1.05 on `main` ddaf7a7c. After a new version

```sh
. .cache/env.sh
tools/games-worth-watching.sh /some/folder/outside
```

plays all ten, in about ten minutes on four cores, and says which go otherwise. The full figures are in [worth-watching.tsv](evidence/bot-trials/worth-watching.tsv). One that goes otherwise is no error: it gets its new figures, or another game takes its place.

*It has happened already.* *Coast to Coast* 326 won in November 1911 when it was first played. Since then a line whose bend would run over a house is laid with a sharper one, where it was refused before (#677). The bot lays such a line in January 1902, and wins eleven months earlier.
