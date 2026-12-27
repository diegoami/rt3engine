# Stations of three sizes for the player (v1)

2026-12-27. The original sells a person small, medium and large stations; the engine sold a person small ones alone, while the other companies built all three. On towns as wide as the original's ([new-game-openings-v1.md](new-game-openings-v1.md#what-it-changes-for-a-player)) that left a person half of each town.

## What the original has

Vanilla 1.05, image base `0x00400000`.

| | Where | Level |
|---|---|---|
| $50,000, $100,000 and $200,000 | `Small Station.bca`, `Medium Station.bca`, `Large Station.bca` at `0x22`, times what events do to the price | read, corroborated by the others' accounts ([rivals-building-v1.md](rivals-building-v1.md)) |
| Cells sold from: 4 or 5, 9 and 25 | `0x0047f320` | read, corroborated by saves ([train-cargo-v1.md](train-cargo-v1.md)) |
| **Price and radius are the only differences.** Passengers and mail use a station only if their house is within its radius; freight comes from farther. "The best strategy is to use medium or large stations in towns and cities", a small one for farms and mines | manual, p. 38 | read |
| **A small or a medium one can be made larger**, a small one at once large, **at the full price of the new size**; nothing comes back for the old one | `0x0040dc40` | read |
| It is refused without the cash, without room, and where the ground is not flat enough | texts 2898, 2901, 2902 | read |
| No upkeep of its own by size: the month's is a share of what the books have as spent on stations | `0x004276d0` | read |
| What its own companies give a town: small up to 5, medium up to 13, large above, by the sizes of its houses added up | `0x00401000` | read |

## In the engine

- **Orders.** `build-trackside-station` and `build-station-on-track` take a `size`, `"medium"` or `"large"`. **Left out it is small**, and the log and the state are then written as before there were others, so kept games need no version. `enlarge-station` makes one larger. `build-station`, without track of its own, stays small.
- **Refused:** a size that cannot be paid for; a station that is not there; a size that is not larger.
- **An undo** takes a station back at the price that was paid for it. It does not make a larger one small again, and one that was made larger and is then taken back gives back what it cost first.
- **Declared: a larger station stands in the way as a small one does**, as the others' do since `rivals` 7. So neither room nor level ground is asked for one, and none is refused for want of them.

## The scripted player

By the original's rule for its own companies: a station by the houses of its town, the largest that the money allows after the track. Nothing was fitted. It does so in games whose trains need towers and sheds; a game begun before is played as it was. It does not yet make a standing station larger.

**What it brings.** The same program with small stations alone and with sizes, seeds 1 to 16, *Normal*, with the towns of #616, towers and bridges 2:

| | Small alone | The middle gold | With sizes | The middle gold |
|---|---|---:|---|---:|
| *Eastern Canada* | 1 silver, 1 bronze, 14 lost | none | **15 gold**, 1 silver | 1911 |
| *Britain* | 2 gold, 6 silver, 2 bronze, 6 lost | 1849 | **15 gold**, 1 bronze | 1847 |
| *Central Pacific* | 12 gold, 4 silver | 1874 | **15 gold**, 1 silver | 1874 |
| *East Coast, USA* | 15 gold, 1 silver | 1852 | **16 gold** | 1842 |

**29 of 64 in gold and 20 lost before, 61 in gold and none lost with it.** So the size of the stations was what the wide towns had taken from the player.

```sh
cargo run --release -p rt3play --example play_scenarios -- "Eastern Canada" --seed 1,2,3,4,5,6,7,8
cargo test --release -p rt3ctl --test station_sizes
```

**Tried and left out: making a standing station larger.** One station a month that a train calls at, up to its town's size, for at most three tenths of what is to spare: **53 of the 64 in gold instead of 61** (*Eastern Canada* 14, *Britain* 12, *Central Pacific* 11, *East Coast* 16), none lost. The money is missed for lines. That one share alone was tried.

## In the window

- **The pane opens on a medium station**, as the original's did on the three maps where nothing else was clicked, in games with towers to build; in older ones on a small one.
- **The three buttons of the original's station pane choose the size.** The one chosen is marked, and the pane has its picture, its price, the towns served, and how many houses and other buildings it reaches where the pointer is. The ring is that reach. In a game without freight it is how far off a town can be, as before.
- **A size that cannot be paid** is refused at the pointer with the reason, and a click builds nothing.
- ***Make medium* and *Make large*** are on the sheet of a station picked in the list, each with its price, where the company can pay it. A click does it at once, and Undo does not take it back.
- **On the map** each size has its own building.
- **The guide says *build* with a tenth more in hand** than its sum for the station and the line, and the sum has the size that is chosen. It said so with $840K in hand where the line then cost $861K.

```sh
cargo test --release -p rt3play --test window_sizes
```

## Not here

- The styles of a station, which are looks alone: all are the clapboard ones.
- That a larger station needs more room. Its building is larger all the same, and can stand closer to its neighbours than the original would let it.
- *Make larger* in a game without freight, where a station has no sheet and its size changes nothing.
