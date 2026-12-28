# The names of rivers, seas and mountains on a map (v1)

2026-12-28, RT3 1.05. **Read in all 43 maps: 33 of them have such names, from 1 to 26.** `rt3_kit::labels`; the window writes them in perspective.

## Where they are

A map's file (`.gmp`) has a collection of its own for them, after the three tags `0x520b`, `0x32d1` and `0x5209`, which stand in a row once in every map. Its head has eight words, of which the fifth is how many places there are (10 or 30) and the sixth how many names. A bit for
each place comes later, so that the head is two bytes longer with 30. The first name is 764 or 766 bytes after the last tag, and the next 723 after that.

| From the name | What |
|---|---|
| −420, −416, −412 | where it stands: east, height, north, in world units |
| 0 to 60 | the name |

The place is there a second time, and once more in the list of markers that follows. The rest of a record was not read: it has colours and a size in it, and much that looks like what was in memory by chance.

**Checked by:** the seven names of *Britain*, whose places lie by their rivers and seas in the original's own picture, and that all names of all maps are readable. A map without names has the head with none.

Players can place such a name in the original's sandbox (*Add a label*).

## How they are written

As the names of towns, by the same rule of size ([town-stars-v1.md](town-stars-v1.md)), in yellow (254, 254, 174) and without a mark. Held beside the original on *Britain*.

*Ours alone:* where one would cover the name of a town it is left out; the original writes both. The flat view has none.

## Checks

```sh
cargo test -p rt3-kit --lib labels      # the maps need RT3_HOME
cargo test -p rt3play --lib landmarks
```
