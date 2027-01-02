# Human-seat experiments

The first target of [#554](https://github.com/diegoami/rt3engine/issues/554) is one
verified scenario guide and one scored competition. Run from the repository root
with a local installation. Keep output outside the installation and out of Git.

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
ctl=target/release/rt3ctl
export RT3_HOME=/path/to/your/installation
"$ctl" experiment run --scenario "Chicago to New York" --seed 7 \
  --controller objective --record --output .cache/experiments
```

The command prints one JSON document on stdout. Profile diagnostics go to stderr.
Use `--path` to select a root explicitly or `--profile` for one of the
[installation profiles](compatibility-profiles.md). The default is vanilla 1.05.
The command uses the selected profile's catalogue and fingerprint even on the
default path. A changed installation, map, binary, controller, style, start or
horizon gets a new run ID. The schema version is 1. Build on a clean, fixed
commit for a published experiment. The command above embeds that commit in
`configuration.git_commit`. Keep the same binary for every start in a campaign
and for same-seed comparisons. Each played result includes the exact `boot`
inputs, including the version numbers used by replay.

## Decisions and fairness

The local company pays costs. Its rival code, difficulty and game RNG stay in
the engine. The default `scripted` policy uses the same planner as
`rt3play --example play_scenarios`. Both clients share the implementation in
`crates/rt3ctl/src/player.rs`. Compare a fixed start with
`cargo run --release -p rt3play --example play_scenarios -- "Chicago to New York" --seed 7 --json`.
Experiments take the first offered answer by default. `--prefer-answer TEXT`
lets `objective` and `freight` take a unique case-insensitive match among the
displayed answers. A missing or ambiguous match uses the first answer. The
research example can inspect hidden cash effects and uses the scripted planner's
loss-trigger fallback.
Use `--controller objective` for competitive play. It uses the medal dates in
the objective pane and plans through the 30th year after the starting year when
the pane supplies no date. Where the medal it goes for names none and another does, that
one's year counts, for the scenario is decided then. The session determines when it ends. The default
`scripted` policy preserves the historical baseline for comparisons.

Since version 2 of the bot, `objective` knows of travellers, time and fuel no more than the
original shows a person ([bot-blinkers-v1.md](evidence/bot-blinkers-v1.md)). `objective-1` is
the bot before that, which read them from the session: for comparison, and its wins do not
count. `objective` plays version 14 since 2026-12-31
([bot-yield-v1.md](evidence/bot-yield-v1.md)); `objective-11`, `objective-10` and `objective-8` were in use
before it, and `objective-12` and `objective-13` are steps on the way to it. A result says in `configuration.bot` which
version played; one without the member is of version 1.

| Observation | Player equivalent |
| --- | --- |
| Goal and progress | Scenario status and objectives |
| Available towns, rights and freight | Map, territory and station displays |
| Construction and locomotive costs | Route preview and train catalogue |
| Past earnings and holdings | Train report, balance sheet and stock quotes |
| Rival earnings and a proposed merger's terms | Rival company accounts and merger preview |

The script scouts by placing a station, reading its offers and requesting undo.
Those actions go through the normal order validator and appear in the replay.
This can be tedious by hand. A successful replay establishes engine legality,
without establishing the accuracy of the original game's economics. The
[installed fair-play audit](experiments-fair-play.md) covers cash and territory
refusals and repeats station placement and undo through the player CLI.

Use `--cars 1..8`, `--trains N` or `--locomotive NAME` to vary scripted planning.
The opt-in `freight` controller uses the objective policy and also sends supplies
to reachable existing factories that make the cargo required by a medal. It
uses the displayed industry recipes, station cargo lists and validated orders.
The railway planners forecast cargo earnings at the game's current difficulty.
The train setting limits routine expansion. The controller can add dedicated
services while working on an objective.
There is no track price override. Go West! uses a separate single-train model
and is unsupported by this policy. The small `--controller investor` example
buys lots of 1,000 shares when its personal savings cover twice the quoted
price. It does no construction. Additional Rust controllers implement
`rt3ctl::player::Controller` and pass a mutable policy to `controlled`. Every
month they receive an immutable observation and return ordered proposals.
Session validation can refuse each proposal. The runner owns choices and the
horizon. Keep policy state local to a run. The built-in controllers use no separate
random stream. A stochastic controller must declare and record its own seed
before use in comparisons. No dynamic plugin loading is involved.

## Watch a win

A recorded run can be watched in the window, from its first order to its medal. The short way,
without a command line, is in [From a fresh copy to a watched win](playing.md). With one:

```sh
run=.cache/experiments/RUN-recorded
cargo build --locked --release -p rt3play
target/release/rt3play --watch "$run"
```

On Windows, in the repository's folder, with the recording's folder copied to `C:\games\win`:

```bat
target\release\rt3play.exe --watch C:\games\win --path C:\games\RT3
```

The view goes to everything the bot does, near enough to see it. It goes along each new line from
one end to the other, to each new station, to each farm, mine or factory it buys, with its price and what it made last year, and to a railway
it takes over. It rides beside a train that was just bought as it leaves. The game stands still
meanwhile, or goes slowly while a train is ridden beside. A line grows as the view goes along it.
Large words under the middle of the map say what it is and why. That comes from `decisions.json`, which an experiment keeps beside the recording; without
that file the orders alone are named.

Of several things on one day the weightiest come first: a railway, a line, an industry, a station, a
train. At most three are shown, and a day stands for about eight seconds: what is left over is told at
the upper left. What was built and taken back at once is left out. At *fast* two are shown, and at the fastest speed a line now and then. While nothing is
built the view goes along with one train and another; while there is no train either, the game goes
four times as fast.

The pane at the bottom is folded to one line of what is asked for. Click it to open the pane, with
the industries and the news; its cross folds it again.

`Esc`, or *Menu* in the bar, opens the menu, and the game waits: the options, the list of all shortcuts,
and the ways out, to the start screen or out of the program. `Esc` closes first what stands open. The
options are who draws the world, whether the time of a picture shows, how fast the game goes, which
events are told in the corner, and whether the light goes by from dawn to night, as in the original, or stays at noon, how
much brighter the nights are, and whether the weather comes and goes or stays as it is set, and
whether trees are hidden while track is laid (the original's *Auto-Hide Trees During Track Lay*, off there too). They are remembered beside the saved games, in `options.txt` and, for who
draws, `drawing.txt`. The panels follow the window's size, and can be set to 75, 90, 110, 125 or
150 per cent of that, as far as the window has room: all sheets have to fit in it. At 1920 x 1080 that is
75 to 110, at 2560 x 1440 up to 125.

*Hide*, or the `Tab` key as in the original, puts all panels away, so that the world alone shows with
what is told over it. `Tab` brings them back as they were, and so does the button that comes when the
pointer is at the top. `--no-panels` begins so, and makes a film (`--film`) without them.

What happened stands at the upper left for some seconds, the arrivals with what they earned too, once
the view has come to it.
*Log*, or the `H` key, opens all of it, back to the first day, with the reasons: the wheel turns to
what is older, the buttons show and hide building, trains, money, news and arrivals (these are hidden
at first), and a click on a line goes to its place, or opens the news. What is still to come in a
recording is not listed. It is the same in a game you play yourself, and in one that is opened again.

Each line says why it was laid: what it should earn a year and what the next best plan would earn for
its price, or what of the goal asks for it; each purchase says the same of the next best industry. Only
what the bot could pay for then is compared. A recording made before 2026-12-27 has less to tell.

What was seen often is told at the upper left alone: after six farms and mines, three stations and
four new trains one of them is shown now and then, and all of them while there is no train yet. Every line is shown, and so is every part of the goal that is
reached, with how many are left. The line at the bottom has the goal, how far it is and its year. At
the end the view draws back over the whole railway, before the medal and what it all came to.

The bar at the top has *Pause*, *Slower* and *Faster*, and the `P` key pauses too. *Next* goes on at
once to the next thing worth a look, *+1 year* to the next January. Move the map, and
the view stays with you; *Go along again* gives it back. Every list, sheet and train can be looked
at, and nothing can be ordered. At normal speed a month takes two seconds, at the fastest an eighth
of one.

The window can be made any size, and maximised. Without `--size` it opens nearly as large as the
screen. Rest the pointer on a picture to read what it is.

**Without the command line:** *Recorded* in the launcher lists the recordings and `.rt3game` files that
lie beside the program, where your saved games are, or in a folder `rt3engine-lab` in either, wins
first; choose one and click *Watch*. A game that lies there twice, as a file and as its folder, is
listed once. Or drop such a file on the program itself, or on `tools\play.cmd`.

In the launcher, *Watch* beside *Continue* does the same with a game you kept yourself. The game
is only read, and no other program is needed. At its end the window compares the state it came to
with the one that was kept, and says so where they differ.

### Give a win to others

One command packs a recording, or a game you kept yourself, into one file:

```sh
target/release/rt3ctl experiment pack "$run" win.rt3game
target/release/rt3play --watch win.rt3game
```

The file holds four texts and nothing else: the session, its orders, the bot's notes and the
result. What else lies in the folder stays out. No file of the original is in it, so whoever
watches it needs an installation of their own with the same content: RT3 1.05, or the version of
1.06 the game was played with. Where the content is another one, the window says so in plain words.
A shared game can be taken over like any recording.

A game that was begun from a saved game of the original cannot be packed, for it cannot be played
without that save. The other way round, a file from a stranger is not trusted: it names no other
file, its game begins from a map of your installation, and all it holds is checked before it is
shown.

### The bot at play

In the launcher, *Watch the bot* beside *Play sandbox* starts a new game of the scenario, level
and computer players that are chosen there, and the bot plays it while you watch. It plays as
`--controller objective` does. *Go West!* has rules of its own and is not for it. From the
command line:

```sh
target/release/rt3play --bot "Italy" --seed 48213
```

The number is the game's. The top line and the list of saved games show it, and the same number,
scenario, level and players give the same game. In the launcher, type it: it stands beside
*Watch the bot*, and a click on it empties it. With none, or without `--seed`, it is a new game
each time. The bot is usually far
ahead of the window. Where the window comes up to it, the top line says that it waits for the
next move. The game is kept with your own as far as you watched it, with the bot's notes beside it
in a `.diary` file, and can be watched again or continued.

*Take over*, in the bar, lets you go on yourself from where the game is, whether the bot plays it
or it is a recording. A game of the bot's then goes on without the bot. From a recording a new
kept game is made, and the recording stays as it was.

*Let the bot play*, in a game of your own, is the other way round. The bot goes on with the railway
as it is: it runs your trains, sends those that stand, and buys a train for a line that has none
where that should pay. It stays one kept game. Its log says *The bot plays from here* and *You play
from here*, and the `.diary` file has the same with the number of orders given until then. Neither is
part of the game's state. The bot does not play a sandbox, *Go West!*, a map played by orders, or a
game that is decided.

### As a film

A game of the bot's can be made into a film by its scenario and its number, in one command:

```sh
rt3play --bot "South East USA" --seed 301 --size 1920x1080 --film-ticks 8 --film-fast --no-panels --film win.mp4
```

The bot plays it first, in a minute or some, and it is kept nowhere. [Ten that are worth it](games-worth-watching.md) have
their numbers there. A recorded run, or a kept game, is named by its two files instead. The film is the window's own picture, played again from the
first order: the view goes to what is done as in *Watch a win*, and it ends with the medal. The program `ffmpeg` has to be installed.

```sh
run=.cache/experiments/RUN-recorded
rt3play=target/release/rt3play
cargo build --locked --release -p rt3play
"$rt3play" --checkpoint "$run/session.json" --log "$run/orders.jsonl" \
  --size 1920x1080 --film-ticks 8 --film win.mp4
```

The recording is only read, and the film is refused where it does not come to the very state
that was recorded. `--film-fast` goes to fewer things and stays there for a shorter time, as the window does at *fast*:
*South East USA* 301 is four and a half minutes long with it and five and a half without. It rides beside a train that was just bought every
quarter of a minute. In every film it stays day, for at that pace nights come and go in seconds. `--no-panels` shows the world and
the words alone. `--film-ticks` is how much of the game goes by from one picture to the next
where nothing is looked at: a month has 30 ticks, a second 30 pictures. `--film-months 12` films the
first year alone, and then does not compare the end. Any game kept by the window can be filmed too. A
film shows the original's own pictures, so it stays out of Git like the recordings.

## Batch and resume

The newest grid is [the second campaign of 2026-12-27](experiments-campaign-accounts.md): 125 golds in 320 starts, on
22 of 32 maps. [The first](experiments-campaign-sizes.md) had 98, on 15.

The [pinned vanilla 1.05 campaign results](experiments-campaign.md) cover the
32 standard freight scenarios and ten paired seeds per controller. The [rival-growth
follow-up](experiments-campaign-rivals7.md) uses its own pinned source,
`rivals=7`, and the same scenario and seed grid.

```sh
mkdir -p .cache/experiments
"$ctl" experiment batch --all --seed 7,8,9,10,11,12,13,14,15,16 \
  --workers 4 --keep 3 --output .cache/experiments > .cache/campaign.json
```

The 32 freight maps follow the launcher's list, checked by a test. Alternatively
repeat `--scenario` for a smaller set. The map and seed lists form a Cartesian
product. Use `planned`, `counts` and `runs` to account for every start, including
unsupported starts and errors. A batch can return successfully with failed
individual runs. Check counts before using the results.

Each result includes opening cash and active rivals, final company accounts and
personal net worth. `finish.date` is the simulation clock at the recorded stop.
`finish.outcome_date` is when the engine awarded the medal or declared the loss.
Those fields can differ by one month at a month-end evaluation. For each offered
medal, `finish.objectives` includes the checks the objective pane can describe and
flags whether the engine can judge that medal. Use the actual verdict for the
award and the checks as a snapshot of progress at the stop. `unsupported_event_effects`
counts event effects the engine encountered and could not apply.

Each completed run has a private directory with its configuration and summary
in `result.json`. Workers rename a staging directory only after completion.
Rerun the same command after interruption. Completed summaries are reused and
saved replays are checked again. Incomplete `.attempt-*` directories are ignored.
Use a fresh output directory to investigate corrupted results. Keep the same
binary for resume. Output directories must not include a parent traversal.

`--record` saves every run. `--keep 3` first searches in memory, then reruns up
to three winners per map with recording enabled. Prefer higher medals, earlier
finishes, fewer orders, then lower seeds. A different final state on rerun
fails the comparison. The private pair `session.json` and `orders.jsonl` can
be opened with `rt3ctl sim session resume --profile vanilla-105 --checkpoint
DIR/session.json --log DIR/orders.jsonl --json`. Use the original run's profile.

`decisions.json` records attempted actions, refusals, cash, dated observations,
route estimates and reasons for selected investments. A successful action's
`seq` is one-based. Notes refer to the order count at the time of the note.
The `objective` and `freight` planners include the next eligible route when
one exists. Its forecast records construction and train cost, annual net and
the return used to rank it. A bond decision adds the contemplated route, the
quoted fee and rate, the balance available with the bond and the minimum
return the planner required. `first_seq` and `after_seq` identify the attempted
plan's accepted order range. The individual order entries record refusals and
cash before and after each attempt.
A verified win with matching finishing checks and an empty omission report can
produce `walkthrough.md`, which summarizes major decisions and annual accounts.
The result records the player for a medal event that targets the tested player.
Automatic walkthrough selection skips medals attributed to a rival. Campaign
reports retain these awards. Use `--record` to keep their replays for diagnosis.
Keep the game data, logs and saves private. [#604](https://github.com/diegoami/rt3engine/issues/604)
Original-executable validation is a separate step, related to
[OpenRT3 Lab](https://github.com/diegoami/OpenRT3_Lab/issues/1).

## Ordinary competition

```sh
"$ctl" experiment run --scenario "East Coast, USA" --ordinary-years 25 \
  --seed 7 --record --output .cache/experiments
```

Use a map with active rival chairmen. `--computer-players N` requests a setup
within the map's seat limit. The map's events remain active. The scripted
player pursues net worth and the runner ignores the medal stopping condition.
The native scenario result is separate from the competition score. At the
deadline the highest personal net worth wins. A shared lead is a tie. A human
dismissal or winding-up ends the run as eliminated. A player without a company
can still own shares. Missing valuations prevent scoring and a sole remaining
participant is uncontested. Free construction is excluded.

## Timing

```sh
for map in "East Coast, USA" Germantown; do
  "$ctl" experiment bench --scenario "$map" --seed 7 --repeat 5
  "$ctl" experiment bench --scenario "$map" --seed 7 --repeat 5 \
    --record --output .cache/bench
done
```

Compare finish digests across commands. Repetitions within a command must
agree. Record CPU, build and peak RSS (Linux reports these automatically),
worker count and load. Median and nearest-rank p95 are in seconds. Loading
covers session boot, simulation covers stepping, strategy includes observations
and order application, persistence includes reapplying orders into the store,
and verification reopens the pair. Total includes map fingerprinting and result
construction, excluding CLI startup, shared profile resolution and final summary
publication. Benchmark runs bypass the cache. Use the batch wall clock for
throughput. See [the long-game opening study](evidence/open-time-v1.md) for a
different workload that times verification alone.

All times are taken by the wall clock. A machine that stands still, or is shared, is in them.

### Where the planner's time went (2026-12-26, #596, #572)

`scripted`, seeds 8 and 9, one start at a time on four cores, before and after:

| Scenario | Strategy, seed 8 | Strategy, seed 9 |
| --- | --- | --- |
| *New Beginnings* | 271 s to 26 s | 1,044 s to 28 s |
| *Argentina Opens Up* | 39 s to 32 s | 35 s to 22 s |
| *East Coast, USA* | 4.3 s to 3.6 s | 15.2 s to 3.6 s |
| *Third Republic* | 9.1 s to 5.5 s | 10.8 s to 7.1 s |
| *Pacific NW* | 17.9 s to 15.6 s | 12.6 s to 10.7 s |
| *Germantown* | 13.1 s to 10.8 s | 15.0 s to 12.5 s |
| *Louisiana* | 19.2 s to 18.5 s | 28.3 s to 20.3 s |
| *Eastern Canada* | 11.9 s to 10.2 s | 8.6 s to 8.1 s |
| *Britain* | 1.2 s to 1.2 s | 1.5 s to 1.1 s |

*Pacific NW*, *Third Republic*, *Germantown* and *Argentina* with seed 8 are the middle of three alternating runs, the others single ones, which differ by some 20 % by themselves.

- **All 18 pairs have the same orders to the last one**, with the same state digest after each, and the same record of decisions. So have two plays each with `objective` and `freight`.
- **99 searches for a way took 266 of the 271 s** in *New Beginnings*. Nearly all of their tries were for a place in a territory that the company cannot reach by its rights, and looked at the whole map four times each. The engine divides the map into such lands first. The window's Route button and other companies' searches use the same.
- **The planner** lists what waits at the two ends of a line once for all trains, and leaves out lines that cost too much or lack track before it weighs them. It keeps how a train goes over a line as it was when first asked, in the year of that day, so it still asks for each line when it did before.
- **What is left:** in *Argentina*, a third for how each locomotive goes over each line, and a fifth for ways.

## Vanilla 1.05 results

- [Chicago to New York gold on Normal with the troop pledge](walkthroughs/chicago-normal-gold.md)
- [Chicago to New York gold before the wartime choice](walkthroughs/chicago-prewar-gold.md)
- [Third Republic gold through railway and industry investment](walkthroughs/third-republic.md)
- [New Beginnings silver with both capital connections](walkthroughs/new-beginnings-silver.md)
- [Chicago to New York diagnostic gold](walkthroughs/chicago-to-new-york.md)
- [Chicago to New York diagnostic gold with weekly train charges](walkthroughs/chicago-weekly-charges.md)
- [Britain gold](walkthroughs/britain.md)
- [Eastern Canada gold](walkthroughs/eastern-canada.md)
- [Crossing the Alps gold](walkthroughs/crossing-the-alps.md)
- [Ireland gold](walkthroughs/ireland.md)
- [Germantown ordinary competition](walkthroughs/germantown.md)
- [East Coast, USA ordinary competition](walkthroughs/east-coast-ordinary.md)
- [Headless performance and parallel scaling](experiments-performance.md)
- [What was tried for the scripted player and left out](experiments-tried.md)
- [Every trial, its seeds and where its games lie](experiments-trials.md)
- [Paired strategy results](experiments-strategies.md)
- [Follow-up work](experiments-backlog.md)
