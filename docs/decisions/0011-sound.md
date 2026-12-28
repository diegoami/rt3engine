# Decision 0011 — playing sound

Date: 2026-12-28. Status: **accepted by the orchestrator under the owner's yes to the kind; reversible**. The owner, diegoami, on
28 December 2026: "yes do it", asked whether to add sound and music with **one** outside component for playing it (#731). It became
**two small ones**, one for the loudspeaker and one that reads MP3, for one that does both brings twice as many packages and another
licence. The choice of these two is not the owner's own; they are told of it.

**Conditions:** Windows is type-checked each time. What fills the device's buffer never waits, asks for no memory and cannot panic. A
device that is lost while playing means silence or the new device, never a stop of the game. MP3 is read off the window's thread, and a
broken file is skipped. The options say in words why there is silence, and on Linux how to build with the device.

## The question

The engine is silent. The original has 36 pieces of music and 73 spoken texts as MP3, and 197 short sounds in six archives that
`rt3-kit` reads already. All short ones are plain WAV: one channel, 11 to 44 thousand samples a second, 8 or 16 bits. So two things are
missing: a way to the loudspeaker, and a reader for MP3.

## Proposal

1. **`cpal` 0.18** (*Apache-2.0*) gives samples to the system. It speaks WASAPI on Windows and ALSA on Linux.
2. **`nanomp3` 0.2** (*MIT OR Apache-2.0*) reads MP3. It is written in Rust, and needs no C compiler.
3. **The mixer is ours**, in a new crate `crates/sound` that only `rt3play` uses: what sounds, how loud, from which side, how fast. It fills a
   buffer and knows no device, so tests hold what is to sound when, on every machine, and a film can have its sound from it.
4. **Windows always has the device. On Linux it is a cargo feature, off at first** (`--features rt3play/device`): `cpal` wants ALSA's headers to
   be built there and its library to be started. Without the feature all builds, runs and tests as before, and is silent.
5. **No device, or one that fails, is no error:** the game goes on in silence, and a line in the options says why.

`engine`, `rt3-kit`, `client-core` and `rt3ctl` get nothing. `unsafe_code = "forbid"` stays.

## Measured, in a throwaway project

| | `cpal` + `nanomp3` | `rodio` 0.23, for playing, MP3 and WAV alone |
| --- | --- | --- |
| Packages, Windows | 21, of which **6 versions are not in our `Cargo.lock`** | 45 |
| Packages, Linux with the device | 12, of which 8 are new | 38 |
| Packages, Linux without it | 4 | not possible: it brings `cpal` or no output |
| Licences | MIT, Apache-2.0, Zlib, Unicode-3.0: no copyleft | the same and MPL-2.0, a weak copyleft (its MP3 reader, `symphonia`) |
| Mixer | ours to write | there, with volume, speed and place |

- **The reader is right:** a stereo piece, another at 128 kbit/s and a spoken one agree with `ffmpeg` to 0.7 to 0.8 of 32,768 (root of the mean square).
- **And quick:** each of the 36 pieces is read in 0.04 to 0.29 s, on one core of the cloud machine.
- **Windows:** type-checks for `x86_64-pc-windows-gnu`. **Not run there.** The cloud machine has neither a sound device nor ALSA's headers, so
  nothing was heard yet. The first that hears it is the owner.

## Not chosen

- **`rodio`:** it does more than is needed and brings twice as much, with a second licence. Its mixer is good, but ours has to follow the
  game's own clock, its pause and the original's rules for how far a sound carries, and to be tested without a device.
- **`tinyaudio`:** smaller still, 7 packages on Windows with the reader. Its device has a form that is fixed in advance, and what it does when one is lost was not
  looked at. It is the way back if `cpal` should trouble us.
- **`symphonia`** alone as the reader: MPL-2.0, and it reads far more than MP3.
- **`minimp3`:** a wrapper round C, which wants a C compiler.
- **The system's own calls:** they are `unsafe`, which the workspace forbids.
