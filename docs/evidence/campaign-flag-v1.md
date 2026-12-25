# The campaign flag of a map (v1)

2026-12-25, for the runs of [#494](https://github.com/diegoami/rt3engine/issues/494) on maps that *New Scenario* does not offer. **Claim level: static**, read in the 1.05 program (`accb099b…`) with `objdump`;
the first row of the table was also observed. No run was made for the rest.

Byte `0x28` of a map file says that the map belongs to the campaign. It is 1 in 16 of the 41 maps of the vanilla installation and 0 in 25. *New Scenario* lists exactly the 25 (observed in the running game, its whole list).
The 16: *Argentina Opens Up*, *Britain*, *California Island*, *Central Pacific*, *Crossing the Alps*, *Dutchlantis*, *Germantown*, *Go West!*, *Greenland Growing*, *Japan Trembles*, *Orient Express*, *Rhodes Unfinished*, *State of Germany*, *Texas Tea*, *Third Republic*, *War Effort*.

**Where it goes.** The file's head is a block behind the tag `0x2ee0`, read from byte 8 on. The whole load puts it at `+0x66be` of the scenario, so the flag is `+0x66de`. The setup copies it to `+0xc5` of the game's settings (`0x0047be50`), and a scenario that is loaded
gets it from there (`0x004440a5`), but where `+0x82` of the settings is set, taken here for the sandbox, it is cleared (`0x0044408b`).

## What reads it

| What | Where | With the flag | Without |
|---|---|---|---|
| The list of maps | `0x00433354` | left out of *New Scenario* | offered |
| **Seats** | `0x004374ba` | a seat the setup left empty is filled all the same | it stays empty: an *optional* seat ([rivals-building-v1.md](rivals-building-v1.md)) |
| | `0x0043753d` | with the character of the map's own seat | |
| | `0x004375b6` | one more argument for the name; not followed | |
| **Towns' sizes** as a new game begins | `0x0043814f`, in `0x00438080`, called once from `0x00444b67` | moved by chance in a span that starts from **9.9** | from **22** |
| **Corrections of named maps** after loading | `0x00442c30` | see below | see below |
| Level and year on loading a saved game | `0x00443f9d`, `0x004370e3` | | |
| Folders of saves, the kind of game in lists | `0x00445bc5`, `0x00445cc9`, `0x00445ef8`, `0x00445fe9` | | |
| The end of a game, windows and texts of the campaign | `0x004363b1`, `0x00436502`, `0x00483131`, `0x004dc725`, `0x004dc9dc`, `0x004e1ba3`, `0x00517894`, `0x00517b95` | | |
| The map editor | `0x004461a0`, `0x004ca8ca`, `0x004cb51e` | shown and switched there | |

The span of the towns' sizes is then multiplied by factors that go by the town's size (`0x00438180` to `0x0043821b`), at least 3. They were not worked out here.

**The corrections** find a map by its name and an event by its name and shape:

| Only with the flag | Only without it | Whatever it is |
|---|---|---|
| *Go West!*, *Orient Express*, *Central Pacific*, *State of Germany*, *Dutchlantis* (the gold), *Germantown* (one of two), *Britain* (three) | *Germany*, *Chicago to New York*, *France*, *South East Australia* | *Germantown* (the other), *New Beginnings*, *Tex-Mex* |

In *Germantown* the event *Labor* is evaluated as each month begins in place of each year, and its effect of kind `0x3d` goes from −15 to −20 (`0x004435d4` to `0x0044360b`). ***Third Republic* is not among them.**

## A campaign map as a single scenario

A copy with this one byte cleared is offered by *New Scenario*. The game that is begun so is not the campaign's: optional seats stay empty, the towns' sizes spread more than twice as wide, corrections that ask for the flag are not made,
and the level is the setup's. It is a single scenario on that map, and a result from it has to say so. Only a staged copy is ever changed, never the installation.

## Do it again

`objdump -d -M intel --start-address=0x442c30 --stop-address=0x443a50 RT3.exe` and the like, over a private copy of the program. The byte in the maps:

```sh
for map in "$RT3_HOME"/maps/*.gmp; do printf '%s ' "$(od -An -tu1 -j40 -N1 "$map")"; basename "$map"; done
```
