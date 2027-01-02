# rt3engine

**[Go West! illustrated gameplay guide](docs/ui/gameplay-guide.md)** · 56 screenshots from the original game · [Private PDF](https://drive.google.com/file/d/1O7Lz42ouFWKWIyhp6GJwFO18b5l8Cmfx/view)


An open, native **stand-in engine for Railroad Tycoon 3** (PopTop, 2003). The
goal is to play the original game from your own installation. The project
includes a command-line toolkit, a headless simulation that continues one
of your saves, and a browser *observer*. The native client
offers 41 of the original's scenarios in 3D, with money, freight, industry,
shares, rivals and sound, and a bot that plays them. There is no MCP server yet. Structured after the
sibling project [totengine](https://github.com/diegoami/totengine).

Everything reads your original installation behind `RT3_HOME`; you need your
own copy of the game. The original executable is not needed at runtime; no
proprietary artwork, maps, saves, sounds or scenarios are distributed. MIT
licensed.

Read [`AGENTS.md`](AGENTS.md) if you work with OpenCode, or
[`CLAUDE.md`](CLAUDE.md) if you work with Claude Code. Both read
[`PRINCIPLES.md`](PRINCIPLES.md).

## Mission

[Mission](docs/mission.md) · [Delivery plan](docs/plan.md) ·
[Milestones](docs/milestones.md) · [Backlog](BACKLOG.md) ·
[Decisions](docs/decisions/0001-founding-decisions.md).

Product targets: playable stand-in · original-format compatibility (PK4,
maps, typed data, saves) · headless campaigns · observation and recording ·
staged MCP agent interface · enhanced playing (opt-in QoL).

## The play interface

The [UI reference](docs/ui/README.md) shows the original railway workflow,
the native interface target, and how to find the original-game captures.
The [implementation plan](docs/ui/implementation-plan.md) orders the work
from visible controls through construction, train operation, and save/load.

## Status

| | What you can do | State |
|---|---|---|
| Original formats | Read PK4 archives, typed data, maps and saves (`rt3ctl inventory`, `pk4`, `typed`, `map`, `save`) | released (up to `v0.9.0`) |
| Headless simulation | Continue a bounded run from your own populated save (`rt3ctl sim boot`) | released (`v0.9.0`) |
| Browser observer | Watch a run in your browser: map, train, cash, economy (`rt3ctl observe`) | released (`v0.8.0`) |
| 2D window | Lay track, buy and dispatch a train, save and resume (`rt3play`) | released in `v0.10.0` ([milestone 9](docs/milestones.md)). Track laying uses the engine's declared model. |
| Native 3D window | Start and play *Go West!* from the map to its medal (`rt3play`) | released in `v0.11.0` ([milestone 10](docs/milestones.md)). Verified by automated play on Linux and under Wine; on native Windows since `v0.12.0`. The interface is still being developed: see the [UI target](docs/ui/README.md). |
| 41 scenarios and the bot | Play or watch with money, freight, industry, shares and rivals; hand a game to the bot and take it back (`rt3play`, [how](docs/playing.md)) | released in `v0.12.0` ([milestone 10b](docs/milestones.md)), played on native Windows too; wins of the bot: [rt3engine-lab](https://github.com/diegoami/rt3engine-lab) |
| MCP agent interface, enhanced play | | planned; see the [mission](docs/mission.md) and [milestones](docs/milestones.md) |

[Headless AI experiments and verified walkthroughs](docs/experiments.md) · `rt3ctl experiment --help`

## Quick start

You need a stable Rust toolchain and your own installation of Railroad Tycoon
3 (a copy of the files is enough). The commands below use `cargo run`; add
`--release` for speed, or build once with `cargo build --release -p rt3ctl`
and call `target/release/rt3ctl`.

```sh
export RT3_HOME="/path/to/Railroad Tycoon 3"      # the folder that holds RT3.exe and maps/
```

(`--path <folder>` on any command does the same for that call.)

**1. See a map: an installation is all you need.**

```sh
cargo run --release -p rt3ctl -- map list                                   # the shipped maps, by name
cargo run --release -p rt3ctl -- map terrain "British Isles" --png british-isles.png
```

Success: the command prints a coarse text picture of the terrain and writes
`british-isles.png`, the map's height field as an image (north up; water
dark). Any name from `map list` works.

**2. Watch a run in the browser: this needs one of your saves.**

```sh
cargo run --release -p rt3ctl -- save inspect --path "<your save>.gms"      # says "source British Isles.gmp"
cargo run --release -p rt3ctl -- observe "British Isles" --track-save "<your save>.gms"
```

Open the printed address (`http://127.0.0.1:7777`; `--port` changes it; it
listens on your own machine only). Press **Start**: the tick and month count
up, the train moves along the saved route, and Cash and Economy change. In the
**Dispatch** panel, pick how many ticks the train waits at the first station
and press **Dispatch**: a new run starts with that wait, and when the first
trip arrives a receipt shows the fare, the cost of the time and of the
distance, and the change in cash. Dispatch again with another wait to see what
it did (same map, route, train and seed). At the end of the bounded run (24 months by default, `--months`) the page says *Run
complete* and offers **Reset**.

Choosing matching inputs: the map name must be the save's *source map*, the
line `save inspect` prints (here `British Isles.gmp`, so `"British Isles"`).
The save must be a version-9701 save with track that forms one route and at
least two stations, such as one saved in the original game after you built a
line between two stations. If it is not, the observer says why and exits:

| It says | Try |
|---|---|
| `the track save is for X.gmp, not Y.gmp` | use map `X` |
| `no track collection in the save`, `the declared graph is not one ordered path` or `missing origin station record` | the track is not one plain line. The message counts the line ends (a line has 2), junctions (none) and separate parts (1). In the original game build exactly one line between two stations, with no branch, loop or second line, and save again. A save from a fresh start has no track, but step 1 still works |
| `the track save is not a supported version-9701 save` | use a save made by the original game 1.05 (`.gms`/`.gmc`) |

**3. Run the same continuation headless** (no browser; prints each month's
state digest):

```sh
cargo run --release -p rt3ctl -- sim boot --save "<your save>.gms" --months 24 --saved-route --json
```

The [save-entry report](docs/evidence/save-entry-v1.md) lists the
reconstructed fields, fixture requirements and simulation limits. The
[observer notes](docs/evidence/observer-v1.md) describe what the page shows.

**4. Play, or watch a win, in the native window.** Build it with `cargo build
--release -p rt3play`, and again after each `git pull`. Then, on Windows, drop your Railroad Tycoon 3 folder
on `tools\play.cmd`; from then on, double-click `tools\play.cmd` (right-click
it, *Send to*, *Desktop* for an icon). On Linux, run
`target/release/rt3play --path "<the game's folder>"` once, then
`target/release/rt3play`. The start screen begins a new game, goes on with a
saved one, lets the bot play while you watch, and shows recorded wins; quitting
a game saves it. In a game `Esc` opens the menu, with the options and all keys.
[From a fresh copy to a watched win](docs/playing.md) ·
[how it works](docs/evidence/ui-launch-v1.md). `rt3play --demo` shows the
committed synthetic scenario without an installation, and `rt3play --help`
lists the rest.

**5. Play 1.06.** The data of the unofficial community patch 1.06 can be played beside
1.05, from folders of its own; six of its rules are in so far.
[Playing 1.05 and 1.06 side by side](docs/playing-1.06.md) tells how, on Linux, WSL and
Windows. Every start is 1.05 unless you choose otherwise.

## Install on a new computer

You need three things: a Rust toolchain, this repository, and your own copy
of Railroad Tycoon 3. Nothing else is installed or downloaded by the engine,
and it never writes to the game folder.

1. **Rust.** Install the stable toolchain with [rustup](https://rustup.rs/)
   (Windows: the installer also asks for the MSVC build tools; the GNU
   toolchain works too). Linux also needs a C linker (`sudo apt install
   build-essential` on Debian and Ubuntu). The `rt3play` window loads the
   system X11 libraries when it runs (any Linux desktop has them); `rt3ctl`
   and the observer need nothing beyond Rust.
2. **The code.**

   ```sh
   git clone https://github.com/diegoami/rt3engine.git
   cd rt3engine
   cargo build --release -p rt3ctl -p rt3play
   ```

   The programs are `target/release/rt3ctl` and `target/release/rt3play`
   (`.exe` on Windows).
3. **The game.** Point `RT3_HOME` at the folder that holds `RT3.exe`, `Data/`
   and `maps/` (the original game, patch 1.05, from a disc, GOG or Steam
   install; a plain copy of that folder is enough). It is only read.

   ```sh
   export RT3_HOME="/path/to/Railroad Tycoon 3"          # Linux, macOS
   ```

   ```powershell
   $env:RT3_HOME = "C:\Games\Railroad Tycoon 3"          # Windows PowerShell
   ```

4. **Check it.**

   ```sh
   target/release/rt3ctl map list        # the shipped maps
   target/release/rt3ctl observe "British Isles" --track-save "<your save>.gms"
   ```

   The first command lists the maps: the installation is found. The second
   prints `listening on http://127.0.0.1:7777`: open it in a browser. The
   saves the original game writes are in its own save folder; use one made
   after you built a line between two stations (see *Quick start* above for
   what makes a save usable).
5. **Optional: the project's own tests.** `make test` (or `cargo test
   --workspace`) runs the unit tests with no game files, and the install-backed
   checks too when `RT3_HOME` is set, plus `RT3_SAVE`, `RT3_CONTROL_SAVE`,
   `RT3_CONTROL_SAVE_2` and `RT3_TRACK_SAVE` for the save-based ones
   (they skip themselves when a variable is unset).

**If you are the project owner**, the installation and the save fixtures are
on your project Drive and `bash tools/cloud-setup.sh` restores them into
`.cache/` and sets those variables (Linux; it installs rclone and needs the
`rt3drive` remote, see [docs/artifacts.md](docs/artifacts.md)). The Windows run
of milestone 9 is in [docs/evidence/m9-windows-run.md](docs/evidence/m9-windows-run.md).

## Development

```sh
# Gates (CI runs the same)
make test        # cargo test --workspace + evidence check + tool tests
make fmt clippy

# Installation inventory: what the game ships, never what was put beside it
# (metadata only; never reads file contents; --excluded lists the rest)
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
cargo run -p rt3ctl -- inventory --json
```

Toolchain and reference setup (Ghidra, JDK, Wine oracle): 
[environment](docs/environment.md). Format findings:
[evidence](docs/evidence/README.md). Reuse policy:
[prior art](docs/prior-art.md).

## Policy

- **mode:** OpenCode mode — the implementer's tool is OpenCode (the project slot in `CLAUDE.md`).
- **merge:** `owner` — the owner merges.
- **design:** `none` — no design stage; the implementation review alone decides.

## License

[MIT](LICENSE) © 2026 diegoami. Railroad Tycoon 3 is a trademark of its
respective owners; this project is not affiliated with or endorsed by them.
