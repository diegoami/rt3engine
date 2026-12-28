# Sound (v1)

Issue #731, [decision 0011](../decisions/0011-sound.md). What is heard comes from the player's own copy of the original. **Nobody has
heard it on Windows yet**, and on Linux it was held against the original by recordings, not by ear.

## For the player

- **Music** plays as in the original, on the start screen and in a game.
- **Menu, Sound** (`Esc`): how loud the music is, from off to 100 %, the original's own loudness at full; which piece plays, and a button for the
  next one; silence for all; where it is heard, or in words why not. The loudness is remembered in `options.txt`.
- **The window sounds** too: its buttons, track that is laid, what is built or taken down, what is refused, a stop for a train, shares that are bought and
  sold, news, the company's books, the clock, and money that a train brings. How loud they are is set apart from the music.
- **M** silences all and brings it back where it was. **N** has the next piece.
- **On Linux** a program has sound that was built with `--features device`, for which the package `libasound2-dev` has to be there:
  `cargo build --release -p rt3play --features device`. On Windows it always has it.
- **Trains,** those of other companies too, chug, each as its locomotive does, faster with their speed, and whistle as they leave a stop. What is far from the eye is quieter,
  and what is at the right is heard there. As in the original a pause does not silence them.
- **Buildings** near by are heard at work, each type with its own sounds, those that the original has silent not.
- **Rain and thunder** are heard where the 3D view of a graphics card draws them.
- **Words are spoken** for the 16 maps of the original's campaign: as a new game begins, when it is won and when it is lost. The music waits for them.
  They have a loudness of their own, and are remembered as *speech*.
- **The country** is heard about the eye: woods, marshes, mountains, rivers and the sea, the wind high up, crickets at night, and creatures now and then.
- **A train that breaks down or crashes** is heard, farther than a whistle, and then its wreck or its repair in place of the chug.
- **A film has its sound** (`--film`, below).
- **The start screen** clicks: its large buttons, its small ones and the lines of its lists have the original's own sounds for it.

## The original's music

Read in the program, and heard in the running original (1.05, 2026-12-28) by a sink that records.

| | Where | Heard |
| --- | --- | --- |
| With no game open it is *Shuffle Train Blues*, again and again | `0x00468580` | yes |
| In a game it is any of the others by chance, but none of the last four | `0x00468580` | a new piece as the game began; the chance was read |
| One piece follows the other without a pause | `0x004686d0`, `0x004687f0` | read alone |
| When a game begins the piece fades by 0.12 of its loudness three times a second, and a new one begins at full | `0x00532260`, `0x00531fd0` | it fell for 3 s |
| Loudness: what is set, 1 at first, × 0.24 × 0.32 = 0.0768 of the file | `0x00531d30`, `0x00557d90` | 0.0751 to 0.0759, where Wine left nothing out |
| A game that is paused has its music | nothing in the program holds it | yes |
| *Now playing ' … '* is said as a piece begins | `0x004687f0`, text 448 | not looked at |

Ours, recorded in the same way from the window: 0.0766, the right piece at the right place, 1 to 3 % of it left over.

## The window's sounds

They are in `Data/Sound/RT3SoundInterface.PK4`, plain WAV. The program has a table of 64, each with its loudness (`0x005f0828`), and plays them by
their number (`0x0045ea20`). `sounds::effects` has those of the table that we use.

| What | Where in the program | Loudness in the table | In the running original |
| --- | --- | ---: | --- |
| A tool's button goes down | | 1.0 | 0.489 left, 0.397 right at 269 of 1,024 dots; 0.477 and 0.406 at 317 |
| A line of a list | | 1.0 | 0.446 and 0.391 |
| A large button of the start screen, down and up at the same time | *ButBigSetupDown*, *ButBigSetupUp* | 1.0 | 0.56 to 0.58 and 0.42 to 0.44, both ears alike |
| A line of its list of maps | *SelectSmall* | 1.0 | 0.437 |
| A small button | | 0.45 | 0.414 and 0.553 at 832, more than twice the table's; ours goes by this |
| Track is laid | `0x0049d380` | 0.25 | 0.214 for both ears, once for a line |
| Something is built; it is taken down; it is refused | `0x0046ecd0`; `0x004730ae`, `0x0050e7de`; `0x00509a57` | 1.0 | not listened to |
| A stop is added to a train | `0x00479d30` | 1.0 | not listened to |
| A train's money: once for each $50,000, rounded, at least once for more than $1 and ten times at most, 0.125 s apart, one of four sounds by chance | `0x004adf30`, `0x004a7070` | 1.0 | not listened to |

- **In the middle either ear has 0.443 of the table's loudness**, and a button at an edge up to 0.095 more on its side. That fits both buttons to
  0.01. Laid track is twice as loud as that, so two of it sound together.
- Ours, recorded from the window: 0.459 and 0.376 for the tool's button at the same place.
- *Declared:* which of our buttons is like which of the original's, by size and place; when the books, the news and the clock sound, by the sounds' names;
  the loudness of what was not listened to, by the table and the same 0.443. The original's settings for how loud money rings are not there.

## Trains

| What | Where in the program | In the running original |
| --- | --- | --- |
| The last two numbers of a locomotive's `.lco` file say which of 9 chugs and 10 whistles it has | table `0x005f3a60`, `0x0045d130`, `0x0045d2e0` | Class A1, 3 and 2: *chug_steam_04* and *whistle_big_steam_01* |
| Its chug goes 0.8 + 0.4 × speed / top speed times as fast as the file; electric ones 0.87 + 0.26 × that | `0x004a8be0` | 0.964 in a pause, which is 41 % of its top speed |
| Loudness 1 − 0.2 × (1 − speed / top speed); electric ones 0.3 in place of 0.2, and half to all of it below 5 miles an hour | `0x004a8be0` | not listened to |
| As loud as it can be up to 92 units, then as 92 / distance, and nothing beyond 5,888 | `0x0045d130`, `0x0045d2e0`, `0x0056a520` | one distance: 0.175 for either ear at 219 units |
| It whistles as it leaves a stop, and by the key W | `0x004aed60`, `0x00441885` | twice by itself in 40 s with one stop between; the second place was not told apart |
| Chug and whistle sound in a pause | | yes, both |
| Every train sounds, whoever owns it | `0x004ad7a0`, `0x004ada00` | not listened to |
| A breakdown carries 1.5 times as far as a whistle, a crash twice | `0x0045d2e0` | 0.262 and 0.348 at 219 units; ours by the rule 0.265 and 0.353 |
| Then *Train_Breakdown_loop* or *Train_Burning* in the chug's place, by the same law of speed | `0x0045d1e0` | both, at 0.8 of the file's speed, as for a train that stands |

- The distance of 219 units is from the locomotive's length in the picture: 97.8 units on 203 dots.
- *Declared:* a chug has 0.84 of a whistle's loudness at the same place, measured of one train (0.128 at 41 % of its speed, and 0.120 of the two loops while it
  stood; by the law 0.130 and 0.118). Until 2026-12-28 it had 0.35 here, from a comparison that did not line up; how far left or right a sound is heard; at most 12
  trains at a time, the loudest. The original lets a train be heard only while its part of the map is in view; here the distance alone counts. How fast a train of others goes is told by its movement
  and what it runs up to.

## Buildings, weather and words

| What | Where in the program | In the running original |
| --- | --- | --- |
| Which types sound, how loud, how far and how often | table `0x005ed338`, 67 records of 36 bytes; `0x00411da0`, `0x00411e10`, `0x00411e50` | a small station: both kinds of sound |
| A steady sound: 0.75 of the table's loudness, at most 1; full up to 110.4 units times its reach, gone at 64 times that | `0x0045b210` | 0.098 and 0.103 for the ears; ours by the rule 0.095 |
| A chance sound: at the earliest 7 s after the last of the same building, then each millisecond with a chance of its frequency in 20,000, 0.6 of that beyond 6 cells; within 15 cells times its reach | `0x0045baf0` | 0.095 to 0.098; ours by the rule 0.10 |
| Rain: 0.43, by how hard it rains | `0x0054d810`, `0x005ddb40` | not listened to |
| Thunder: with each bolt one of six, 0.4 ms later for each unit, full up to 3,000 units, played at 16,000 to 32,383 samples a second | `0x0054c900` | not listened to |
| Words: file *nnn* `_a` before a map of the campaign and `_b` after it is won, one of four after a loss; 0.8 of what is set | `0x004b89c0`, `0x004b8e60`, names `0x00621cf0` | not listened to |
| Buildings go on in a pause | | yes |

- The original's station was looked at from its usual near view, for which 219 units were measured above.
- *Declared:* the words come in the game itself, for it has no campaign screen; in the original they are spoken there, and a loss is what won less than was asked.
  The music's factor of 0.32 is taken for them too. At most 12 buildings at a time, the loudest. Bolts stand elsewhere than in the original, and so far off thunder
  is by the bolts that are drawn. Not read: the many other remarks among the files of voices, and what the tutorial says.
- Heard in our window on Linux: the words of *Go West!* at 0.256, the music after them, and in a storm over Boston the rain with thunder (at 0.177; 0.099 since the factor for sounds without a place was measured, below).
  While the machine was busy with the whole test suite there were gaps of a second in it.

## Nature

All of it is `0x0040b920`, with the tables `0x005ed088` (16 creatures of 27 bytes) and `0x005ed23c` (8 steady sounds of 32).

| What | Rule | In the running original |
| --- | --- | --- |
| What there is about the eye | every second cell within 32, each with 32 less its distance for a weight | |
| Wood, jungle, swamp | trees / 4, or (trees + 0.5) / 4.5 in a swamp, by how the block of 4 x 4 cells is painted; quieter by night | the wood near London 0.114 and 0.115, near Xinxiang 0.051 |
| Mountains | painted so | near Xinxiang 0.013 |
| River, sea | the river 2.2 for its cells and more within 15; the sea more at its shore | not listened to |
| Crickets | open country and woods, by night; night from 18:25 to 20:51 and until 6:51 | not listened to |
| Wind | from 2,000 units over the ground; all others fade from 100 to 3,600 | not listened to |
| Creatures | each in its country and its time of day, where it lives, and not at the same time as another | none came in 200 s |

- **How the blocks are painted** stands in the map's file, four bytes a block behind the per-cell map: 0 mild, 1 swamp, 2 jungle, 3 mountains, 4 a desert without
  a sound. It reads in all shipped maps; *Rhodes Unfinished* has all five.
- **How loud:** these sounds are placed at the ear itself. By the rule the wood near London is 0.45 to 0.5 of the whole, and near Xinxiang 0.22 to 0.25 with mountains
  a quarter of it, as heard. So 0.23 of a file is for each ear; the places were read off the small map, to some 5 cells. Rain has the same.
- That no creature came fits the rule: a picture counts for a tenth of a second at the most, and here the original draws a few in a second.
- *Declared:* the height that lets the ground fade is taken for the eye's over the ground. The hour is that of our light: noon in the middle of the sixth month.
- Heard in our window over Boston: the wood at 0.134, the sea at 0.056, the port at 0.059, two birds and a hawk in 75 s.

## In a film

- `--film` writes the sound beside the pictures and joins both with ffmpeg. `--film-sound all` is what it does without being told; `no-music` leaves the music out, and
  `none` makes a silent film as before.
- **The music is the original's, and so is every other sound.** A film with them is for the player's own use. One that is to be shown to others should be made with
  `--film-sound none`.
- Nothing is recorded from a loudspeaker, and none is needed: the mixer gives a thirtieth of a second for each picture. The same game gives the same sound again.
- The music goes at its true speed. A film goes faster than a game, so its short sounds are thinned: a whistle every 4 seconds at the most, money every 1.5,
  creatures and works by chance every 2, others every 0.7; five trains and five buildings at a time. *Declared,* all of it, as is that a film is 2.5 times as loud
  as the game, its whistles half of that: the view goes close to each new train as it leaves.
- Words that are spoken at the end are heard out before the film ends, for a minute at the most. At the end all fades in three seconds.
- Tried with a finished *Italy* of 1,241 orders: 360 seconds of film in 193, the loudest second at a third of full.

## How it is done

- **`crates/sound`** knows no game. `clip` reads WAV and, with `nanomp3`, MP3; `mix` has a desk for the game and a mixer for the loudspeaker; `device`
  keeps a loudspeaker open.
- **The mixer never waits, asks for no memory and frees none.** It has room for 64 sounds from the first, looks into the desk's box only if that is
  open just then, and lays back what is over, for the desk to throw away.
- **A thread of its own keeps the loudspeaker.** It looks every two seconds whether that is lost, or another one is the usual one, and opens
  that. Tried with the sound server ended and begun again: the window said why it was silent, and played on within two seconds of there being one again.
- **MP3 is read on a thread**, 15 seconds before it is needed. A piece takes 0.04 to 0.29 s and 7 to 47 MB. A file that cannot be read is left out.
- **`rt3play::sounds`** has the rules above. The sound belongs to the window and not to a game.

## Checks

- `cargo test -p sound`, and `cargo test -p rt3play --lib sounds`, need no device. The second plays 70 seconds of the original's music where
  `RT3_HOME` is set: a game begins after 40. With `RT3_SOUND_OUT=<file>` it writes a minute of it (16 bits, two channels, 48,000 a second) to
  hold beside a recording. That file is the original's music: private, never committed.
- `cargo test -p rt3play --test window_sounds` clicks through a small game and asks what is to be heard after each step.
- `cargo run --release -p sound --features device --example hear -- <file>` plays one file.

## Declared

- That the music fades as a game is left too was read (`0x00483f70`) and not listened to.
- The original draws its pieces from the order of the folder; ours are sorted by name, which only the chance sees.
