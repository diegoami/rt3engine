# How long a kept game takes to open (v1)

2026-12-24 · [#391](https://github.com/diegoami/rt3engine/issues/391). Implemented in `rt3_kit::save::sha256`
([decision 0009](../decisions/0009-sha2-in-rt3-kit.md)), `rt3ctl::session_cmd` and `engine::session`.

A kept game is its orders. Opening it plays them all again and checks the state after each against the digest in the
log. That is what makes a changed file show, and it takes time in a long game.

## Measured again on 2026-12-26

With all that came since: rivals 8, events 3, weekly bills, towns that change, four levels. The same kind of container (4 cores, release build, nothing else running), the games of the scripted player with seed 8, and two in which the player does nothing but answer questions.

| Game | Years | Orders | Trains at its end, own and others' | To open |
| --- | ---: | ---: | --- | ---: |
| *Germantown*, played to gold | 15 | 978 | 62, none | **10.2–10.4 s** |
| *British Isles*, played to gold | 16 | 1,023 | 60, none | 6.3–6.4 s |
| *Germany*, to gold | 12 | 1,078 | 60, none | 9.8 s |
| *East Coast, USA*, to gold | 9 | 652 | 60 | 2.6 s |
| *War Effort*, lost | 8 | 309 | 65 | 2.6 s |
| *Alternate USA*, to the end of its hundred years | 100 | 2,010 | 80, none | **97 s** |
| *Germantown*, nothing done | 10 | 2 | 0, 39 | 3.2–3.3 s |
| *Germantown*, nothing done | 30 | 3 | 0, 273 | **13.3–13.5 s** |
| *Germantown* from the original's save of 1860, nothing done | 10 | 1 | 0, not counted | 4.0–4.2 s |

Beside four endless loops *Germantown* played took 22.4 s, and thirty years of nothing 30.7 s: twice as long.

**What was feared did not come:** a played *Germantown* opens as quickly as on 2026-12-24 (10.6 to 12.1 s). **It hangs on the orders and on the years.** An order costs some 4 to 7 ms (carried out, and the state copied for its digest), a year 0.1 to 0.9 s by the trains there are. So a game of 15 years that is played hard has half of its time in each, and a long one nearly all in its years:

| Seconds on one core | *Germantown*, played, 15 years | the same, 30 years of nothing | *Germany*, 12 | *Alternate USA*, 100 |
| --- | ---: | ---: | ---: | ---: |
| Ticks | 3.9 | 11.2 | 4.5 | 73.3 |
| Orders | 2.1 | 0 | 1.8 | 3.0 |
| Copying the state for its digest | 2.6 | 0 | 2.9 | 11.9 |
| Digests, which run beside the rest | 6.8 | 0 | 5.6 | 27.0 |
| The start | 0.5 | 0.4 | 0.3 | 0.6 |

A year of *Germantown* without a train takes 0.13 s, with 273 trains of others 0.71 s; one of *Alternate USA* with 80 trains 0.6 to 0.9 s. A sampling profile of the thirty years has some half of the time in the goods of the map's cells and the passengers' ways, and no single place that is waste. **Tried and left out:** a quicker look for who waits at
a station, which had 13 % of the samples, made it 1 to 3 % quicker, no more than the runs differ.

`open_time --parts` now goes on to the game's present, not to its last order alone, and gives the seconds of each year.

### What is proposed

**First, that the window shows it: built the same day** (`rt3ctl::session_cmd::{Progress, WorkedOut}`, `rt3play::launch`). Until then the window said *Opening...* and stood still for all that time, and Windows may call such a program not responding.

- **A kept game is worked out beside the window,** which goes on, shows a bar and the year the game has come to, and has a way *Back*.
- **The game that *Continue* offers is begun as soon as the list is there,** on one core, from its files alone: nothing is locked and nothing written. When it is asked for it gets the whole machine. If another is chosen, it is let go; after *Back* it goes on.
- **No check is dropped.** The game is worked out by the same function with the same refusals. Then the pair is locked, and both files have to be, byte for byte, what the game was worked out from; if not, it is opened anew. If another program has the pair, that is said at the click and not after the wait.
- One core or all: the goods of the cells come to the same to the bit, as they did, and the digests are compared either way.
- **It is not quicker.** What is saved is what is done before the click.

**Then, only if a player's own games need it, a stored state.** It makes opening a matter of one or two seconds however long the game is. A file beside the pair, written as the game is saved, has the state, the digest of the log and of the boot, and the build that wrote it. To open: the log and the checkpoint have the digests that the file names, the
state is read, and **its own digest is worked out and has to be the checkpoint's**. If anything differs, or the file is not there, the game is played from its orders as now. So a changed line, order or checkpoint is refused as before.

- *What it costs:* some 100 to 150 kinds of state have to be written and read, but for the map and the rules, which the start gives. About 1,500 lines by hand, or a dependency that derives them. A day's work or more, and each later rule has to keep it up.
- *What can go wrong:* a thing that is in no digest and was forgotten changes the game later on. A test would open every kept game both ways and play them on for years, comparing the digest of each month. The program could also play the orders through beside the game and say so if it comes to something else.
- *What the digest does not prove:* that the state follows from the orders. Only the play from the first order does. `rt3ctl sim session resume` would go on doing that always.

**Not proposed:** quicker digests, which run beside the rest, or quicker goods, where the work already goes by eight cargoes at once.

## In short, 2026-12-24

- A whole *Germantown* of 1,119 to 1,216 orders and 60 to 64 trains opened in 14.6 to 18.0 s and now opens in
  **10.6 to 12.1 s**, on four idle cores, in a release build.
- With four other programs that take all they can get, it took 34 to 40 s and takes 26 to 28 s.
  **The aim of under 15 s is met on an idle machine and not on a busy one.** The game of 1,400 orders and the
  machine on which it took over two minutes (#387) were not at hand, and nothing here says how long it takes there.
- Keeping an order that was placed took 90 to 102 ms and takes 23 to 30 ms.
- Every line of the log is still replayed and its digest compared. No digest, log or checkpoint has changed.

## How it is measured

The scripted player makes the games in some two minutes. Seed 7 was made twice, with the same orders and digests. They
hold a map's name and orders and no original bytes; keep them out of git all the same.

```sh
cargo run --release -p rt3play --example play_scenarios -- Germantown --seed 7,8,9 --save <dir>
cargo run --release -p rt3ctl --example open_time -- <dir>/Germantown-8.json <dir>/Germantown-8.orders.jsonl [--parts]
```

`open_time` opens the pair as the window does, then places ten orders in a copy of it, a tick apart: the checkpoint at the
order's tick, the order on a copy of the session, its line in the log and the checkpoint. The order is the cheapest there
is, a new horizon, so the time is that of keeping an order and not of working one out. The window itself was not timed.

A cloud container with 4 virtual cores (Intel Xeon, 2.30 GHz, with SHA instructions), release builds by turns. *Before* is `9c583af`.
*Idle*: nothing else running, two runs of each game. *Busy*: beside four endless loops, one run of seeds 7 and 9 and three of
seed 8. Seconds to open, the lowest and the highest, and the most memory in use (seed 8, one run):

| Build | Idle, seed 7 | Idle, seed 8 | Idle, seed 9 | Busy, all | MB |
| --- | --- | --- | --- | --- | --- |
| Before | 15.8–16.1 | 17.4–17.5 | 17.3–18.0 | 34.2–39.8 | 128 |
| `sha2` alone | 11.6–12.1 | 12.4–12.5 | 12.8–13.4 | 27.2–29.0 | 119 |
| **`sha2` and the small changes: this one** | **10.8–11.2** | **12.0–12.1** | **11.9–12.0** | **25.7–28.1** | **124** |
| The same with a longer queue of digests | 11.1–11.6 | 11.5–11.7 | 11.7–12.4 | 26.2–27.8 | 205 |
| The same with the queue and the reuse (*Tried and left out*) | 10.3–11.2 | 11.0–12.1 | 11.3–11.6 | 23.8–26.0 | 145 |

The machine is not always as fast: *before* took 14.6 to 16.7 s in nine runs an hour earlier, and *this one* 10.6 s for seed 8 an hour
later. Compare within the table. The state's digest after opening was the same in all runs of a game, in every build.

## What the time goes on

The same work on one core (`--parts`), seed 8, one run of each, in seconds:

| Part | Before | After |
| --- | --- | --- |
| Hashing the states | 27.8 | 7.2 |
| Ticks | 4.1 | 3.5 |
| Orders | 3.8 | 3.2 |
| Copying the state for its hash | 2.3 | 2.1 |
| The map's start | 0.5 | 0.4 |

The freight of a large map is megabytes, and its hash is taken after every order. Before, a sampling profile put about 65 % of all
processor time in the hash function.

Hashing runs on the other cores while the session goes on, and the other four parts, some 9 s, run one after another. They are now
what opening waits for, on an idle machine and on a busy one. A quicker hash would no longer help much; quicker ticks and orders would.

## What was changed

- **The hash** is the `sha2` crate's, with the processor's own instructions where it has them. Without them (`--cfg sha2_backend="soft"`)
  seed 8 opened in 14.3 s, one run, to the same digest.
- **An order's digest is taken once** for its line and its checkpoint, which record the same state.
- **Trains that may meet** are found by the stretch they are on, not each against each, and the maps by places of the
  track have a quicker hash. Neither changes a result.

## Tried and left out

- **Hashing a freight that is the same only once**, after comparing all of it with the last eight. It spared the hash of 45 %
  of the orders. Beside `sha2` that is some 4 % idle and 8 % busy, for state that has to be kept right.
- **More digests under way at once.** Beside `sha2` it gained nothing that could be told from chance, for 80 MB.
- **Four states side by side in plain Rust**: slower, at 265 MB/s against 345.

## What the checks would catch

`rt3-kit` compares the hash with the published vectors and with the implementation it replaces, at every length to 300 bytes and to
5 MB; the plain path of `sha2` passed the same tests. `rt3ctl`'s `open_freight_game` keeps a game with freight, opens it to the digest of one that never
stopped, and has every line refused in turn when its digest is changed, as well as a changed order and a changed
checkpoint. It failed when the replay was made to pass over one line's digest.
