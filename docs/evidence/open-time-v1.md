# How long a kept game takes to open (v1)

2026-12-24 · [#391](https://github.com/diegoami/rt3engine/issues/391). Implemented in `rt3_kit::save::sha256`
([decision 0009](../decisions/0009-sha2-in-rt3-kit.md)), `rt3ctl::session_cmd` and `engine::session`.

A kept game is its orders. Opening it plays them all again and checks the state after each against the digest in the
log. That is what makes a changed file show, and it takes time in a long game.

## In short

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
