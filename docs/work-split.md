# Two efforts on one repository

> **Closed on 2026-12-26, 20:15 UTC.** The Codex session has stopped, and by the owner's word the Claude sessions do all tasks,
> those of the experiments too. The table below says who did what until then. Of *Where they meet* these still hold: a
> campaign runs on one commit, the policy `scripted` stands still but for a mend of the game's side, and what is said before a
> merge. One such mend is agreed: in a game whose trains need towers and sheds, `scripted` builds them.

By the owner's direction of 2026-12-26 two efforts work here at the same time. Each keeps to its side; a third
party asks the owner.

| | **The game** (Claude sessions) | **The experiments** (Codex) |
| --- | --- | --- |
| Aim | rt3engine plays Railroad Tycoon 3 as the original does | an AI in the player's seat that wins by fair means, and walkthroughs of it |
| Issues | all others, now [#538](https://github.com/diegoami/rt3engine/issues/538), #575, #576, #585, #588, #529, #454, #459, #391, #434 to #450 | [#554](https://github.com/diegoami/rt3engine/issues/554) to #562, [#483](https://github.com/diegoami/rt3engine/issues/483), and what they file |
| Files | `crates/engine`, `crates/rt3-kit`, `crates/rt3play`, the rest of `crates/rt3ctl`, `tools/` (the oracle too), `docs/evidence`, `docs/tracks`, `AGENTS.md`, `CLAUDE.md`, `artifacts.json` | `crates/rt3ctl/src/experiment*`, `crates/rt3ctl/src/player*` and `goal.rs`, `crates/rt3ctl/tests/experiment.rs`, `docs/experiments*`, `docs/walkthroughs/` |
| Branches | `claude/…` | `codex/…` |
| Private files on Drive | `rt3engine/` as it is | `rt3engine/experiments/`, a folder of its own |

## Where they meet

- **A rule of the simulation is the game's side alone.** Whatever changes a state digest, a number in `boot`, a checkpoint, the frozen
  baseline or what another company does goes there. If an experiment shows a discrepancy, a crash or a missing mechanic of the
  engine: file an issue with the scenario, the seed, the commit and the shortest order log, mark such runs in the
  results, and go on. A mend that only stops a crash and moves no digest may come from either side, small and by itself.
- **The policy `scripted` stands still.** Tests of the game (`crates/rt3play/tests/player.rs`, the play-throughs) and the notes on the first
  screen (`OFFERS` in `launch.rs`) hold its results, and it is the baseline of the experiments. A better player is a new
  controller or style beside it. If `scripted` itself has a fault, file an issue for the game's side.
- **The game's rules go on changing,** and results change with them: the growth of other companies (#538), and since
  2026-12-26 weekly charges, loading and braking (`trains` 4, #567) and **the level: a new game is on *Normal*, not on what was mostly *Easy***
  (`boot.level`, #577; `--level easy` or another on the command line). `Session::freight_pays()` tells what a load is multiplied by. So each experiment names its commit and the game's `boot` versions, a campaign
  runs on one commit from beginning to end, and a comparison of two strategies uses the same one. A recorded win replays with the
  versions it was begun with. A walkthrough says which version it is of.
- **`session_cmd.rs`, `main.rs`, `lib.rs` of `rt3ctl`, `README.md`, `Makefile`:** either side, by small additions; merge `origin/main` first.
- **Before any merge:** `origin/main` merged in, `make fmt clippy`, `bash tools/full-suite.sh` with the installation (CI has none and cannot
  see a play-through that fails), CI green. Merge with a merge commit; never force-push `main` or the other side's branches.
- **Never, for both:** tags, releases, original bytes in git, deleting or overwriting on Drive.
