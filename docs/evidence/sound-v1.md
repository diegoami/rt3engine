# Sound (v1)

Issue #731, [decision 0011](../decisions/0011-sound.md). What is heard comes from the player's own copy of the original. **Nobody has
heard it on Windows yet**, and on Linux it was held against the original by recordings, not by ear.

## For the player

- **Music** plays as in the original, on the start screen and in a game.
- **Menu, Sound** (`Esc`): how loud the music is, from off to 100 %, the original's own loudness at full; which piece plays, and a button for the
  next one; silence for all; where it is heard, or in words why not. The loudness is remembered in `options.txt`.
- **M** silences all and brings it back where it was. **N** has the next piece.
- **On Linux** a program has sound that was built with `--features device`, for which the package `libasound2-dev` has to be there:
  `cargo build --release -p rt3play --features device`. On Windows it always has it.
- **Not there yet:** the sounds of the window, of trains, buildings and weather, and the spoken words.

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
- `cargo run --release -p sound --features device --example hear -- <file>` plays one file.

## Declared

- That the music fades as a game is left too was read (`0x00483f70`) and not listened to.
- The original draws its pieces from the order of the folder; ours are sorted by name, which only the chance sees.
