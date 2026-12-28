# The other overviews: grade, traffic, holdings, profit

2026-12-28. Vanilla 1.05, **read in the program, and held beside pictures of the running game.** The cargoes' overview is on a page of its own ([cargo-map-v1.md](cargo-map-v1.md)).

## In the original

*Overview mode* has five: cargo supply (0), track grade (1), traffic density (2), holdings by company (3), profitability (4). One function opens each (`0x004f4970`), and all colour by one scale (`0x0051dfc0`): 0 red, a half yellow, 1 green.

| Overview | What is coloured | The share | Read at |
|---|---|---|---|
| **Grade** | track | 1 less the grade over 6 %: 0.50928 % for each unit that a piece rises | `0x0048a7f0` |
| **Traffic** | track | 1 less what ran over the piece, over that of the busiest, which counts as 12 at least | `0x00493080`, `0x0048dfe0` |
| **Holdings** | track, trains, stations, buildings somebody owns | the chosen company's 1, all others' 0 | `0x00493000`, `0x004b29e0`, `0x00413660` |
| **Profit** | industry | below | `0x0040fcc0` |
| | trains | below | `0x004a9630` |

**Traffic.** Each vehicle that comes onto a piece adds 1 to it, a half on double track (`0x0048a590`). As a month is worked off all counts are multiplied by 0.97 (`0x00493190`).

**An industry's profit** is the mean of up to ten years since it was put up, this year ten parts by the months of it that are over, and each one before a part less. That over its price, an upgrade with it, times 3.33333; a loss times 33.333 again; a half of it, about a half. So 30 % of its price a year is all green, and a loss of 0.9 % all red.

**A train's** is the mean of up to five years, this year by 6 times its months, the one before by 5 times 12, and so on: what it kept over what it brought, times 0.65 where that is a gain, about a half. Without a loss and without a gain it is yellow; green from 77 % on.

## In this window

- The same button. The four stand beside *All*, in the row over the cargoes. *Holdings* is the player's company first and with each further click the next.
- `Session::overlook` works them out, as one opens, as a month begins and as something is built. **Looking changes nothing.**
- **What ran over the track is a view:** a count in each company's fleet, in no digest and no checkpoint. A kept game counts it again as it is opened. No rule and no number moved.
- The pointer says the grade of the track under it, how much runs there, and whether a building or a train earns.
- **Where the graphics card draws the 3D view the world is the original's** (below): grey land, and tinted track, buildings and trains. In the other views track is a
  band and a building or a train a round mark over the world, and the ground keeps its colours.
- *Declared:* A tender is not counted as a vehicle. A bought company's track begins at nothing; that of a game taken over from a save has what the save counted ([ledger-v1.md](ledger-v1.md#beside-the-running-original)). The colours are the original's usual ones; it has others for those who cannot tell these apart. The colours are the original's usual ones; it has others for those who cannot tell these apart.

## How it looks

Measured on pictures of the running original at one save, *Britain* in July 1845 (on the private Drive, `graphics-reference/overviews-ledger-2026-12-28/`), and held beside ours of the same save.

| What | The original | Ours |
| --- | --- | --- |
| Land, everywhere the same and without the sun | 125, 126, 120 | the same |
| Sea | 119, 122, 127 | the same |
| Rivers | about 88, 95, 88 | the same colour, a little fainter |
| Sky | black | black |
| Trees, dwellings, waves, smoke, weather | none | none |
| What has no share | its texture at a half: track about 40, 38, 36 | a half |
| What has one | its texture times the colour, without light | the same |
| Grade | a figure over each piece of track, rounded, in a brighter colour | the same, where a piece is 9 pixels long or more |

- Along the line by Dumfries the figures are the same to one, but for the steep pieces in its loop: 14 there and 12 here.
- The cargo map has the black sky and the dark things too, on its own colours. The original shows loads as cars that stand there, ours as boxes.
- *Declared:* names of stations, numbers of trains and the coins of industries stay, which the original has not. The figures' colours are by eye. From what
  zoom on the original writes them is not known.

## Checks

`crates/engine/src/session/overview.rs` holds the shares against numbers worked out by hand; `crates/engine/tests/pull.rs` the count, its fading, whose is what, and the digest; `crates/rt3play/tests/window_standing.rs` opens all four by mouse. Played in a kept game of *Britain* in both ways of drawing.
