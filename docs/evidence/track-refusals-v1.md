# Track-laying refusals in `RT3.exe` (G8, #142) — v1

**Claim level:** static RE (Ghidra 12.2 on the owner's `RT3.exe`) plus the
`RT3.lng` string table. Nothing here was run in the original (the Wine oracle
does not start in the cloud container), so it says what the original *tells
the player*, not what its placement code does silently.

## What was done

`tools/ghidra/ImmUses.java` lists the instructions that use an immediate.
The string ids of the track-laying messages (`RT3.lng` 734–748, 2904, 2905)
are loaded as `MOV ECX,<id>` before the string lookup `FUN_005193f0`, so the
immediates find every site that can show them:

| ids (`RT3.lng`) | loaded in |
|---|---|
| 734–748 (`0x2de`–`0x2ec`) | `FUN_0049b180` only |
| 2904, 2905, 2906 (`0xb58`, `0xb59`, `0xb5a`) and 2903 (`0xb57`) | `FUN_004197e0` only (station and building placement) |

`FUN_0049b180` is the track tool's cursor status: it asks the map under the
mouse (`FUN_00448ac0`), then picks one message and draws it in red
(`0xffff5f5f`).

## The messages of the track tool

| id | text (short) | selected when (as far as read) |
|---|---|---|
| 734 | Invalid Position — Over Water | the cursor cell is water (`FUN_00449980`) |
| 735, 736 | (Suspension Bridges Unavailable); can't cross open water until suspension bridges are available | on water, when the game year (`[0x006cec78 + 0xd]`) is below `0x767` (1895) |
| 737 | can't begin or end track in a body of water | on water, from 1895 on (the jump at `0x0049b230` goes to the 737 load) |
| 738 / 739 | no rights in `%1` | the territory owner is not the player (`FUN_00434870`, `FUN_00424010`) |
| 740 / 741 | Blocked — a building or other object | an object on the position |
| 742 / 743 | Off Map / cursor not over ground | no map cell (`FUN_00448ac0` is 0) |
| 744, 745 | Connected, Cost = `%1` | the valid case |
| 746–748 | Overpass not possible: generic, tracks cross at too steep an *angle*, not enough room for the ramps | the crossing case |

## Finding

**Later evidence (2026-12-23, #142):** the track does stop, without a message, where the
ground is steeper than 0.8 rad (103 %), and the colours are a continuous ramp
([track-laying-rules-v1.md](track-laying-rules-v1.md#grade)).

**No message of the track tool refuses for ground grade or for a sharp turn.**
`RT3.lng` has no "too steep" text for track (the only steep refusal, 2906,
is for *buildings*; the only "steep" in the overpass text is the crossing
angle), and `FUN_0049b180` loads none. What the string table says about
grade is that track *has* one, shown in three bands (2857: green flat, yellow
medium, red steep), that trains slow on it (2172), and that "track in hilly
or mountainous areas may often have grades of 6% or higher" (3775).

That agrees with the corpus finding
([track-limits-corpus-v1.md](track-limits-corpus-v1.md)): the original's own
track follows ground steeper than the 5 % limit that `engine::track::MAX_GRADE`
refused (renamed `RED_GRADE`, the red band's lower bound, when the refusal was
removed on 2026-12-17). The reading best supported by both is that **the original does not
refuse steep track; it colours it red, charges for it and runs trains slower
on it.** The engine's 5 % refusal is our own invention, and it is what the
owner met as "blind refusal-chasing" (#227).

Track laid *in play* agrees: `b1.gms` reaches 26.7 % over one piece and the
owner's save 17.4 %, so the player-laid original track the engine would
refuse is in ordinary saves.

What this does not establish: that the original never refuses silently, and
the original's cost model for grade (the cost is shown by 745 but its formula
is in code not read here). A silent refusal would need the oracle or the
placement function behind `FUN_0049b180`'s caller to rule out.

## Owner decision

Whether to drop `MAX_GRADE` as a refusal and keep only the bands (and, later,
the grade's effect on cost and speed) is the owner's call. **2026-12-17:**
milestone 10 claim C6 applies the recommended default, pending the owner:
`Refusal::TooSteep` is gone, a draft is never refused for its grade, and the
grade is still measured, shown as a percentage and banded
([m10-grade-v1.md](m10-grade-v1.md)).

## Reproduce

```
sh tools/ghidra/headless.sh ImmUses.java 734 735 736 737 746 747 748 2904 2905
sh tools/ghidra/headless.sh Decomp.java 0x0049b180
```
