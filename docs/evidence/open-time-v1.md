# How long a kept game takes to open (v1)

2026-12-24 · [#391](https://github.com/diegoami/rt3engine/issues/391). Implemented in `rt3ctl::session_cmd`,
`engine::session` and `engine::freight::state`.

A kept game is its orders. Opening it plays them all again and checks the state after each against the digest in the
log. That is what makes a changed file show, and it takes time in a long game.

## In short

- A whole *Germantown* of 1,119 to 1,216 orders and 60 to 64 trains opened in 14.6 to 16.7 s and now opens in
  **11.0 to 13.6 s**, on four idle cores, in a release build.
- With four other programs that take all they can get, one such game took 35 s and takes 27 s.
  **The aim of under 15 s is therefore met on an idle machine and not on a busy one.** The game of 1,400 orders and the
  machine on which it took over two minutes (#387) were not at hand, and nothing here says how long it takes there.
- An order placed in the window took 90 to 99 ms and takes 41 to 46 ms.
- Every line of the log is still replayed and its digest compared. No digest, log or checkpoint has changed.

## How it is measured

The scripted player makes the games, the same ones each time but for the ids of their sessions, in some two minutes. They
hold a map's name and orders and no original bytes; keep them out of git all the same.

```sh
cargo run --release -p rt3play --example play_scenarios -- Germantown --seed 7,8,9 --save <dir>
cargo run --release -p rt3ctl --example open_time -- <dir>/Germantown-8.json <dir>/Germantown-8.orders.jsonl [--parts]
```

`open_time` opens the pair as the window does, then places ten orders in a copy of it, a tick apart: the checkpoint at the
order's tick, the order on a copy of the session, its line in the log and the checkpoint. The order is the cheapest there
is, a new horizon, so the time is that of keeping an order and not of working one out.

A cloud container with 4 virtual cores (Intel Xeon, 2.30 GHz), release build, before and after by turns, nothing else running. *Before*
is `9c583af`. Three runs of each, in seconds:

| Game | Orders | Before | After | An order before, ms | After, ms |
| --- | --- | --- | --- | --- | --- |
| seed 7 | 1,119 | 14.74, 14.55, 14.87 | 11.30, 10.96, 11.37 | 95, 90, 97 | 45, 41, 43 |
| seed 8 | 1,216 | 15.88, 15.88, 16.49 | 12.08, 12.18, 13.58 | 93, 95, 99 | 44, 43, 46 |
| seed 9 | 1,157 | 16.12, 15.98, 16.67 | 12.27, 12.28, 13.13 | 99, 97, 98 | 44, 44, 44 |
| seed 8, four busy loops beside it, one run | 1,216 | 35.0 | 27.5 | 155 | 87 |

The state's digest after opening was the same in all runs of a game, before and after.

## What the time goes on

The same work on one core (`--parts`), seed 8, in seconds. *Before* is one run and *after* another:

| Part | Before | After |
| --- | --- | --- |
| Hashing the states | 28.9 | 17.0 |
| Ticks | 4.3 | 4.1 |
| Orders | 4.0 | 3.7 |
| Copying the state for its hash | 3.0 | 2.8 |
| The map's start | 0.5 | 0.5 |

The freight of a large map is megabytes, and its hash was taken after every order. A sampling profile put about 65 % of all processor time in
the hash function itself (`rt3_kit::save::sha256`).

Hashing runs on the other cores while the session goes on. So the sum of the other four parts, some 11 s, is now what an idle
machine with four cores waits for, and the hash is what a busy one waits for.

## What was changed

- **A freight that is the same is hashed once.** The orders of a game come many at a tick (1,216 on 128 ticks), and buying a
  train or doubling track leaves the freight as it was; taking back a station brings back an earlier one. The
  session keeps the last eight states of its freight in memory. One of them is used again only after **all that is hashed**
  was compared, floats by their bits: the text before the cells, and every cell. That is 45 % of the orders of these games. The digest of the whole
  state is made and compared for every line as before.
- **More digests are under way at once**, three for each core and not one: the session waited for the oldest. The most
  memory it had in use went from 129 to 183 MB (seed 8, one run).
- **An order's digest is taken once** for its line and its checkpoint, which record the same state.
- **Trains that may meet** are found by the stretch they are on, not each against each, and the maps by places of the
  track have a quicker hash. Neither changes a result.

What is kept is in the running session only. No file holds it, and none is trusted for it.

## What the checks would catch

`engine::freight::state`'s tests change each part of the freight in turn, with the states kept: the clock, the draws,
the counts, a building, its books, the events, a station, one cell's price, demand and stock, the last by nothing but the sign of a zero.
Each has to change the digest. `rt3ctl`'s `open_freight_game` keeps a game, compares the freight's hash after every order
with one made from nothing, opens the game to the digest of one that never stopped, and has every line refused in turn when its digest is changed,
as well as a changed order and a changed checkpoint. They failed when floats were compared as numbers, and when the
demand, the text before the cells, or the cells were left out of the comparison.

## Left open

- **The processor's own SHA instructions.** The `sha2` crate, which uses them, hashed 8 MB buffers at some 1,300 MB/s on
  this machine and `rt3_kit::save::sha256` at 345, with the same results. It is the one large gain left, most of all on a busy
  machine. `engine` and `rt3-kit` have no dependencies ([decision 0005](../decisions/0005-m9-render-route.md)) and the workspace forbids `unsafe`, so it is
  the owner's decision.
- Hashing four states side by side in plain Rust was tried and was slower, at 265 MB/s.
