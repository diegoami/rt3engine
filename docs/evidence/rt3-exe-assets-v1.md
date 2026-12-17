# What the original does with its models (Ghidra, #280)

Status: static reading of `RT3.exe` on 2026-12-17, with the project's Ghidra
project (`docs/artifacts.md`: `ghidra/rt3engine`, pulled to this checkout's
`.cache/`), run headless from WSL (Ghidra 12.2 and JDK 25 under `~/tools`;
`tools/ghidra/headless.sh`'s steps, done by hand because a Windows checkout
gives that script CRLF line endings). The executable is the one
[environment.md](../environment.md) records (SHA-256 `accb099b…`). Addresses
are the image's (base `0x00400000`). The client's use of what is read here is
in [m10-assets-v1.md](m10-assets-v1.md); nothing here changes the engine.

The method throughout: find the string that names a thing, list the
instructions that reference it (`tools/ghidra/StringRefs.java`), decompile
and disassemble the function around each reference. The decompiler loses
the arguments of this executable's calling convention, so every rule below
was taken from the instructions, not from the C.

## Names are hashed, lower-cased

`0x0053b5c0` copies a resource name and hashes it, each character first put
in one case (`0x0051d660`, which the tree loader `0x00454f40` uses to turn a
class letter into `A` to `Z`): a resource is found by a case-insensitive hash
of its name. So the template `%1Body.3dp` finds the archive's
`planetl_body.3dp`, and nothing in a name's case matters.

## A model is geometry by name plus a texture chain

- `0x0052edf0(model, name, family)`: the geometry is looked up by name
  (`0x0053d0f0` → `0x0053c070`, a cache keyed by the hash; loaded by
  `0x00567500` → `0x00567400`), and the texture is
  `0x0053c1c0(family, 0, 8)` when a family is given, none otherwise.
- `0x00455b70(model, name, family, …)` is what every part goes through; when
  no family is given the model's own name is the family (`param_4 = param_2`
  when `param_4` is 0). It also holds a table of 33 track-cap and bridge
  models (`0x005f0720`), each with a float, by which the first vertex's height
  is clamped: a special case, not read further.
- **The texture chain, `0x0053c1c0(family, first, count)`:** a name with a
  dot in it is one file; otherwise `<family>_A.dds`, `_B`, …, letters from
  `'A' + first`, at most to `_H` (eight levels): `.dds` for every letter, and
  when the *first* letter's `.dds` is missing the whole chain as `.jpg`, then
  as `.tga`. The chain stops at the first letter the archive lacks.
  `0x0053de60` chooses the letter to start from by a detail setting and the
  texture's size on the screen.

## The file reader changes every vertex

`0x00567400` reads `3DPF`, a word (4) and a count, then `0x00567190` per
block: `3DMD`, a count, and — for a version of 3 or more — three floats, the
**origin**. Each `INST` is read by `0x00566b80`: the vertex count and the face
count, the positions, and then, for each position:

```text
y' = z;  z' = y;      x = x − origin.x;  y = y − origin.y;  z = z − origin.z
```

So in memory **y is up** (the file's `z`) and `z` runs along (the file's
`y`), and **every vertex is relative to the model's origin**: the origin is
where the object is placed and what a part turns about. Each face's three
normals are swapped the same way and scaled to unit length (by the float at
`0x005c85b4` over the length when that is at least the float at
`0x005c8678`, else by that float alone); the six texture coordinates and
the last word are read **unchanged** — no flip of `v` anywhere in the reader.

## A vehicle type is a `.car` record

The train object's constructor `0x0041cd60` calls the model assembler
`0x0045d4b0(this, id, short, width, length, flag)` (`0x0041ce0b`–`0x0041ce2f`):
the two strings are two fields of the type record, 31 bytes apart (`+0x82`,
`+0xa1`) — by the `.car` layout, `id` and `short`, the only adjacent pair of
name fields. The two sizes come from two globals (`0x00455800`, `0x00455810`),
the same for every type, and are multiplied by the float at `0x005c8700`:
**92.0**, the terrain cell.

In `0x0045d4b0`:

1. **The texture family** (`0x0045d4f3`–`0x0045d61b`; `0x0053c930` is "can the
   file `name` + `suffix` be opened"): `short` when a resource of that name
   opens (or `id`, when the record has no short); else `id` when one of that
   name opens; else `id` when `<id>_C.tga` opens; else `id` with an `l`
   added, when `<id>l_C.tga` opens; else `id` once more when `<id>_C.tga`
   opens; else `short`.
2. **The prefix** `X = id + "_"` (`"%1_"` at `0x005cb588`, `0x0045d8df`).
3. **Two models that are not shapes** (`0x0045d67c`–`0x0045d7e9`):
   `<id>_LengthPoint.3dp` and `<id>_TrackPoint.3dp` are each loaded, and the
   along-axis coordinate of the first mesh's first vertex is kept on the
   vehicle (`+0x23e`, `+0x242`); a whole number taken from the structure
   after it (`+0x23a`, `+0x246`) is not interpreted here.
4. **Trucks** `<X>Truck<N>.3dp`, `N` from 1 to 254 while the file opens
   (`0x0045d7e9`–): the count, never less than one, is the number of parts
   the body is drawn with.
5. For the first part: `<X>Body.3dp` with the family (`0x0045d903`);
   `<X>ServicePoint.3dp`, whose origin is kept (`0x0045d959`–); up to 32
   `<X>_CargoIcon<N>.3dp` and 32 `<X>_CargoModel<NN>.3dp` (two digits,
   `"%02d"` at `0x005c9aec`); for the rest, `<X>Truck<N>.3dp`.
6. **Wheel sets** (`0x0045dca6`–`0x0045dd50`): `<X>Bogie<N>.3dp`, or for a
   number that does not open the misspelt `<X>Boggie<N>.3dp` (`0x005cb730`),
   `N` from 1 while either opens.
7. Per powered axle a set of four linked parts with angles from their
   pivots — the templates `%1Drivewheel%2`, `%1Piston%2`, `%1Connectingrod%2`
   and `%1Couplingbar%2` — and then the lights (`0x553ac0` objects).

The other templates in the executable belong to other things: `%1_Body.3dp`
to the trees (`0x00454f40` reads `TreeTypes.txt`) and to a tank
(`0x00485760`, with `tnk_turret.wav`: an earlier game's class, left in).

## How a vehicle is placed on the track

`0x0041ce80` walks a vehicle along the track by `(own + neighbour) / 2.0`
(`0x005c878c` is 2.0), `own` and `neighbour` being a float of each type
record (`+0x10d`) — so vehicles follow one another **coupled, with no gap** —
or by half its own when it is the first. Where that float comes from was not
located; the `LengthPoint`'s two points are the only per-type length the
installation holds.

## Buildings

No template in the executable names a building's body. The rule is in the
data: a `.bty` record's `names[2]` is the type's own name, and every one of
the 190 types has `<names[2]>_body.3dp`; `names[4]` is a texture family, and
every one has `<names[4]>_A.dds` ([m10-assets-v1.md](m10-assets-v1.md)). The
executable holds the station types as a table at `0x005ee03c` of a name and a
number, read by `0x004159e0`: `ClpbrdStationSml` 6, `Med` 6, `Lrg` 5;
`KyotoStationSml` 5, `Med` 0, `Lrg` 4; `Persian…` 5, 6, 5; `SoWest…` 6, 6, 4;
`Tudor…` 6, 4, 5; `Victorian…` 5, 5, 6; then `ServiceTower` 5,
`Maintenance` 1, `Hotel` 1, `Post Office` 0, `Restaurant` 0, `Saloon` 0.43.
What the number is was not read.

## Not read

- Where the type record's length (`+0x10d`) and the two whole numbers
  (`+0x23a`, `+0x246`) come from, and what the `TrackPoint` is used for
  (its two points coincide with wheel-set origins for 29 of the 53 types
  that have wheel sets).
- The draw path: whether a transform scales a model. None was found in the
  loader, and the sizes the assembler takes are the same for every type; a
  model unit is a world unit to within about a tenth
  ([m10-assets-v1.md](m10-assets-v1.md)).
- The building loader's call that takes `names[2]` and `names[4]`.
- How the original's renderer treats the texture coordinates beyond the
  reader: `v` is used there as stored (the wheel quad's proof,
  [m10-assets-v1.md](m10-assets-v1.md)), as Direct3D's convention has it.
- The steam locomotive's rods and drive wheels, the lights and the smoke:
  their loading was not located.

## Reproduce

With the project pulled (`python3 tools/artifacts.py pull ghidra/rt3engine`;
from a Windows checkout, `rclone copy rt3drive:rt3engine/ghidra/rt3engine
.cache/ghidra/rt3engine`), and the scripts under `tools/ghidra/`:

```sh
sh tools/ghidra/headless.sh StringRefs.java "%1_Body.3dp" "%1Bogie%2.3dp" "%s_%c.dds" "%1_Truck%2.3dp" "ClpbrdStationSml"
sh tools/ghidra/headless.sh Decomp.java 0x0045d4b0 0x00454f40 0x00485760
sh tools/ghidra/headless.sh Decomp.java 0x00518de0 0x00456100 0x00455b70 0x0052edf0 0x0053c1c0
sh tools/ghidra/headless.sh Decomp.java 0x00567400 0x00567190 0x00566b80 0x0053c930 0x0053b5c0
sh tools/ghidra/headless.sh Decomp.java 0x0041cd60 0x0041ce80 0x0041d340
sh tools/ghidra/headless.sh Disasm.java 0x0045d4b0 110      # the family, the prefix, the points
sh tools/ghidra/headless.sh Disasm.java 0x0045d7e9 200      # trucks, the body, wheel sets
sh tools/ghidra/headless.sh Disasm.java 0x0041cdd0 34       # the call with id and short
sh tools/ghidra/headless.sh ReadStr.java 0x005cb588 +0 0x005cb7a4 +0 0x005cb7e8 +0 0x005c9aec +0
sh tools/ghidra/headless.sh ReadStr.java 0x005ee03c +72     # the station types
sh tools/ghidra/headless.sh ReadConst.java 0x005c8700 0x005c878c
sh tools/ghidra/headless.sh Callers.java 0x0045d4b0
sh tools/ghidra/headless.sh Functions.java 0x0045cf00 0x0045f900
```

— Implementer (zai-coding-plan/glm-5.4)
