# How to check what is claimed of the bot: C10 and C11 of v0.12.0

For somebody who has never seen this project. Every command here was run on 2026-12-30, on `main` c96c9ff9's engine and bot, on Linux; the times are of a machine of four cores that had other work.

**What you need:** `git`, [Rust](https://rustup.rs/), and for most of it your own *Railroad Tycoon 3* with patch 1.05. Nothing of the game is in either repository. **Without it only the parts marked † show anything**; what needs it says so or skips itself.

```sh
git clone https://github.com/diegoami/rt3engine.git
git clone https://github.com/diegoami/rt3engine-lab.git
cd rt3engine
export RT3_HOME="/path/to/Railroad Tycoon 3"
cargo build --release -p rt3ctl -p rt3play
```

> **A trap:** a test that lacks the game's files skips itself and still ends with `ok`. Run it with `-- --nocapture` and look for `RT3_HOME unset; skipping`. Six and five such lines are what C11's two tests print without an installation.

## C10: the bot plays by a player's orders alone

*Claimed: it wins a medal in at least 25 of the 41 scenarios in recorded games that anybody can replay; what it knows that a player is not shown is listed.*

**1. How many.** † By the list, which is to be believed only as far as the next step bears it out:

```sh
awk -F'\t' 'NR > 1 && $2 != "none" && $2 != "" { print $2 }' ../rt3engine-lab/results/scoreboard.tsv | sort | uniq -c
```

**2. That each is a win.** A recording is the scenario's name, its number and the bot's orders, nothing else. The engine starts the scenario from *your* game, gives the orders one after the other through the same checks that a person's go through, and compares the state after each with the one that was recorded. Take the newest folder `medals-version-…`:

```sh
for one in ../rt3engine-lab/medals-version-*/*/; do
  target/release/rt3ctl sim session resume --json \
    --checkpoint "$one/session.json" --log "$one/orders.jsonl" 2>/dev/null |
    grep -o '"outcome":"[^"]*"' || echo "DID NOT REPLAY"
  echo "  $one"
done
```

Each has to print a medal and a date. One game takes a quarter of a minute to two minutes, all thirty took 16 minutes beside other work. **All thirty of version 10 came to the end that the list said,** 16 gold, 7 silver and 7 bronze. Those of version 11, which took their place on 2026-12-30 (18 gold, 8 silver, 4 bronze), were resumed to their recorded state at once, all thirty.

**That it can fail:** take one `buy-train` line out of a copy of an `orders.jsonl`. It ends with `LogMismatch: log line 191: seq 192 where 191 was expected` and no outcome. Without the game it says `InstallMissing`.

**3. To see one:** `target/release/rt3play --watch ../rt3engine-lab/medals-version-11/russia --size 1024x768`

**4. That the bot and not somebody else gave the orders.** Let it play a game anew; the same number gives the same orders and the same end, on every machine. The recordings are of version 11, which is played as `objective-11` since version 14 is in use:

```sh
target/release/rt3ctl experiment run --scenario "Coast to Coast" --seed 326 --controller objective-11 --output /tmp/one | grep -o '"scenario":"[^"]*"\|"state_sha256":"[^"]*"'
```

The state it ends with is `85156e8f…`. [games-worth-watching.md](../games-worth-watching.md) says how ten games end with the bot that is in use, and `tools/games-worth-watching.sh /tmp/ten` plays them and compares. A recording by an older version is not the same game as a new one of its number.

**5. What it knows.** †

```sh
cargo test --release -p rt3ctl --test fair_play
```

It reads the bot's source, collects every question that it asks of the game, and compares them with [fair-play-v1.md](fair-play-v1.md), where each has a line: what it is, where a person sees it, and whether they do. A question that is not on the page fails the test, and so does a line for one that is not asked. **It proves that the list is complete, and not that what the list says is right:** that is for a reader.

**That it can fail:** in `Player::new` in `crates/rt3ctl/src/player.rs`, begin with `let inspection = &session; let _ = inspection.news();` and run it again. It names `news`. Until 2026-12-31 it did not, as a review found (#761): it knew the game by the word `session` alone.

**Where to press.** These are known, and stand on that page or here:

- 9 lines of the page say *partly*: a person sees less, or has to do more for it.
- **Numbers of how the world works** are in the bot's source that no window tells, such as how long passengers wait. The test does not find them, for they are not questions. The page names them.
- **The bot tries things on a copy of the game** where they could not be taken back whole: houses that would have to go for a station, a station at an industry's side, or a build while the game refuses an undo. No day passes on it. A person can build, look and take back too, but would lose the houses.
- **It has endless patience:** it looks at every town and every industry in one day.
- **The numbers say nothing of the original game.** These are wins in rt3engine ([what was checked there](bot-against-lab-v1.md)).

## C11: a game goes to the bot and back

*Claimed: as often as one likes; it stays one kept game, and replays to the same state.*

**1. The tests,** which need the game:

```sh
cargo test --release -p rt3play --test handed_to_the_bot -- --nocapture   # 11 seconds after building
cargo test --release -p rt3ctl --test handed_over -- --nocapture          # 5 seconds
```

The first plays in the window's own code with a mouse: a game is begun, handed over from the menu and from the bar, taken back, handed over again, closed in the bot's hands and opened. It is one kept game all the time, its diary says who had it when, and it is played again from its orders to the same state. The second hands over what a person may leave behind: one station alone, two lines and trains without stops, a company in debt.

**2. By hand,** in ten minutes, with the game and a screen:

1. `target/release/rt3play`, choose *Ireland*, *Play*. Build two stations and a line, or nothing at all.
2. Menu, *Let the bot play*. The bar says that the bot plays. Watch some months.
3. *Take over*. Build something, or retire one of its trains. Hand it over again.
4. Close the window while the bot has it. On the start screen it is there **once**, and *Continue* gives it back to you.
5. Its two files lie in the folder of saved games. Play them again without the window, and compare the date and the money with what you saw: `target/release/rt3ctl sim session resume --json --checkpoint NAME.json --log NAME.orders.jsonl`

**Where to press:** hand over on a day in the middle of a month; with a question of the map still open; with a train that stands still; after a medal was won, where it has to say why it cannot. *Go West!* and a sandbox cannot be handed over, and say so.

**Without the game** nothing of C11 can be shown. The tests can be read.
