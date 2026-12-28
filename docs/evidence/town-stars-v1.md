# The stars under a town's name (v1)

2026-12-28 · Track D (#677). `Session::town_stars` counts them, `rt3play`'s `landmarks.rs` writes them in the 3D view on the graphics card. They are for the eye: no rule and no digest asks for them.

## What they count

The original draws one strip of five stars and cuts it off at what the town is worth. Held beside a game that it saved in the same minute (a sandbox game on *Britain*, February 1935, 43 towns; the save and the pictures are private), the
number is the 32-bit float at `+0x312` of the town's record, and **25 of it are a star**:

| | the record | stars by it | on the picture |
| --- | ---: | ---: | ---: |
| London | 61 | 2.44 | 2.49 |
| Birmingham | 52.2 | 2.09 | a little over 2 |
| Cambridge | 20 | 0.80 | nearly 1 |
| Guildford | 17 | 0.68 | 0.6 |
| Northampton | 14 | 0.56 | 0.5 |
| Oxford | 10 | 0.40 | 0.45 |
| Norwich | 5 | 0.20 | a sliver |

The town's *size* (`+0x25e`) does not fit: London has 144 and Birmingham 102.

The number adds up what stands in the town: **its houses by their size, 5 for an industry, 3 for a port and 2 for any other building**, a church, a shop, a cinema or a warehouse. That is the record's number
in 38 of the 43 towns. Portsmouth, Dublin, Middlesbrough, Birmingham and Belfast are off by −1.2, −0.6, −0.6, +1.2 and −3: four of them have offices (*Commercial* medium or large), which seem to count less, and two a school. Three are an eighth of a star.
The program was not read for any of it.

## How they are drawn

`CityStars.imb` has 30 images for each of the five stars, from 7 dots wide to 36, the next beginning 41 on; the first of a star is a sliver of it. So 61 is the 74th image, 2.48 stars wide. Under a name of the smallest size they are drawn at 0.405 of their
own size on the interface's board, and they grow with the name.

**A name grows with its nearness**, evenly, by the root of the distance: it is √(4096 ÷ d) times the smallest, which is the original's face of 22, and never smaller. Measured on *Britain* from ten distances, 2026-12-28; the distance is reckoned from where London stands beside
Guildford in each picture.

| Distance of Guildford | 1,097 | 1,825 | 2,584 | 3,484 | 4,448 | 5,466 to 15,473 |
|---|---|---|---|---|---|---|
| Its name's width there, of 1,024 | 110 | 86 | 73 | 64 | 56 | 59 |
| By the rule | 111 | 86 | 73 | 62 | 58 | 58 |

Until then ours had two sizes, the smaller a sixth too large. *Ours alone:* a town of the objective is never smaller than 1.25 times the smallest, and names do not cover each other. How a name grows pale toward the horizon is by eye still.

Where a town has stars, they take the place of our small square mark. A town with nothing in it, a game without freight and the flat view keep the mark.

## Checks

```sh
cargo test -p rt3play --lib landmarks
cargo test -p rt3play --test window_on_card   # needs RT3_HOME and a card, or a program that acts as one
```
