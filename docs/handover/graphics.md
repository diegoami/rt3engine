# Handover: graphics and sound (Track D)

2026-12-28, issues #677 and #731, branch `claude/track-d-graphics`. The orchestrator merges; what is green is named to it by hash.

1. **Done and in use:** the 3D world on the graphics card (`crates/gpu3d`, `crates/rt3play/src/{on_card,world,assets}.rs`), smoke, water, ore and money by the original's own law, overviews, sounds, music and speech (`crates/sound`, `crates/rt3play/src/sounds/`), films with sound.
2. **What is open, by weight,** stands in [`gpu3d-v1.md`](../evidence/gpu3d-v1.md#what-is-still-not-as-the-originals): speed on the owner's card first, then the land mirrored in the sea, then the long trail of a fast train, then fields of saved and later farms.
3. **Speed:** the owner's picture with `F9` decides. If *copy* or *wait* without *card* is the floor, the next step is a window that the card draws into, which needs a new dependency and the owner's yes.
4. **The long trail:** let each puff be a smoke of its own with one puff, as `host/bursts.rs` does for money, put where the engine was. Draw those with 6 corners, not with those of 64 puffs.
5. **The mirror:** draw land, buildings and near trees once more, turned over at the sea's height, into a small picture, and let the sea's shader look it up where it mirrors the sky.
6. **Sound** is asked of the owner's ear alone: [`sound-v1.md`](../evidence/sound-v1.md) says what was measured against recordings and what was not.
7. **The software card:** Mesa's llvmpipe (`mesa-vulkan-drivers`), taken only with `--renderer software`. Pictures without a window: `cargo run --release -p rt3play --example look -- --card <map or game> 1024x768 <folder> <view>`; its first lines say how a view is named. Tests that need a card skip without one.
8. **The original beside it:** `tools/oracle/drive.py`, with the capture lock; at *Ultra High*, and with 0 in the word at byte 196 of the staged `engine.cfg`. `Ctrl+B` breaks a train down and `Ctrl+C` crashes it.
9. **Checks before a hash is named:** `make fmt`, `make clippy`, clippy of `sound` and `rt3play` with `--features device`, a type check for Windows, and `tools/full-suite.sh`. The suite needs some 4 GB of disk.
10. **Never:** the source of OpenRT3, or original bytes, pictures of the original and sounds in Git. They are in `.cache/` and on the private Drive.
