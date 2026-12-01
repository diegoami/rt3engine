# rt3engine

An open, native **stand-in engine for Railroad Tycoon 3** (PopTop, 2003) that
plays the original game from the user's own installation assets, with
headless simulation, observers, original save/map compatibility, and an MCP
interface for AI-assisted play. Structured after the sibling project
[totengine](https://github.com/diegoami/totengine).

The main game experience reads the user's original installation behind
`RT3_HOME`. The original executable is not needed at runtime; no proprietary
artwork, maps, saves, sounds or scenarios are distributed. MIT licensed.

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

## Status

The CLI reads PK4 archives and can run a bounded headless simulation from the
documented British Isles save. With `RT3_HOME` pointing to your original
installation and `RT3_TRACK_SAVE` to the populated British Isles save, run:

```sh
cargo run --release -p rt3ctl -- sim boot --save "$RT3_TRACK_SAVE" --months 24 --saved-route --json
```

The example follows the saved Bath–Gloucester route. Integration tests extend
it with an intermediate stop, a track waypoint and a return leg. Movement and
dwell use the engine's declared rules. The [save-entry report](docs/evidence/save-entry-v1.md)
lists the reconstructed fields, fixture requirements and simulation limits.
See the [milestones](docs/milestones.md) for the wider compatibility work.

## Development

```sh
# Gates (CI runs the same)
make test        # cargo test --workspace + install-backed evidence check
make fmt clippy

# Installation inventory (metadata only; never reads file contents)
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
