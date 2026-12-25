# The catalogues of the three profiles, version 1 (#453)

What each installation's cargoes, buildings, recipes and vehicles are to this
engine, where 1.05 was taken for granted, and where the original takes its
resources from. The contract is
[compatibility-profiles.md](../compatibility-profiles.md).

**Claim level:** counts and references are **measured** on the owner's three
roots. The order of resources, and what a map offers, are **read from both
executables**, 1.05 `accb099b…` and 1.06 `1993c46d…`. **No original game was
run**, and nothing here says that a profile plays.

The executables were read as disassembly (`objdump -d -M intel` on each root's
`RT3.exe`), both at the same addresses. For what 1.06 changed, the patch's own
sources in the full root's `Patches/src` (`building.asm`, `cargo.asm`) named the
places to look at; each was then read in the installed image.

```sh
cargo run --release -p rt3-kit --example profile_catalogues > docs/evidence/profile-catalogues-v1.json
cargo test -p rt3-kit --test catalogue      # made-up roots; the real ones where set
cargo test -p engine --test catalogues      # the real roots where set
```

Artifact: [profile-catalogues-v1.json](profile-catalogues-v1.json), names and
counts only. It needs the three roots' variables.

## What differs

| | `vanilla-105` | `community-106` | `community-106-full` |
| --- | ---: | ---: | ---: |
| Cargoes, of 52 there is room for | 41 | 41 | 51 |
| Behaviours / building types | 67 / 190 | 67 / 190 | 77 / 200 |
| Rules, of them hidden | 99, 0 | 99, 0 | 159, 25 |
| Locomotives / vehicles | 66 / 145 | 66 / 145 | 85 / 178 |
| References that lead nowhere | 0 | 0 | 0 |

**The minimal root's typed data is vanilla's**, record for record. The full
one adds 10 cargoes, 10 behaviours and 19 locomotives, and changes 30
behaviours; it removes none. Two locomotives also got another title
(*USA 103* is *AMD-103 Genesis*, *NA-90D* is *SD-90MAC*).

- **Demand.** 25 rules are the tenth of a load of machinery a year that most
  works now ask for. Retail, cinemas, radio stations, stadiums, breweries and
  houses ask for other new cargoes.
- **Skins** are drawn, not simulated. A skin adds no record here.

## Where 1.05 was taken for granted

| Where | What was assumed | On the full root | Now |
| --- | --- | --- | --- |
| `freight::load`, a standing building | One type has a marker's name | 7 types stand as `Warehouse`, 2 as `FarmCotton`; the first by file name was taken | The label tells which; if it does not, the building is reported and left out |
| `freight::load`, opening prices | A cell has a place for every cargo | 51 of 52 places used; a 53rd cargo would have stopped the program | Refused, with the numbers |
| `recipes::Rule` | Any number at `+0x28` means "until the upgrade" | 25 rules have a 2 | `hidden`, below |
| `industry`, a type's label | It is what people read | `~4426Concrete Plant` | The words alone; the name stays the identity |
| `site::Extents`, a footprint | One type has a marker's name | `Warehouse` and `FarmCotton` lost their measured footprint to the declared table's | Kept where all types of the name agree on it, as both do |

**What the label is** (measured). Every one of the 622 buildings on the 40
shipped maps of version 9701, and every one in the four private saves, has as
its label the first name of its `.bty` record (`Farm Cotton`, where the marker
says `FarmCotton`), or for a port and a warehouse the behaviour and a slot
(`Warehouse03`; 20 on the maps). So the label settles every case at hand. For a
label that names none of the types, which one the original takes is **open**;
the building is listed in `Loaded::missing`, by its marker, its label and the
types it could be. All 622 are the same with vanilla's catalogue and the full
one.

**Vanilla cannot move** by the first and the last row: none of its 190 types
share a marker's name, which a test holds against the real root.

What needed no change:

- **A map's cargo numbers.** A map keeps prices by the place of a cargo in
  the order of the file names. The new names begin with `~`, which sorts after
  every letter, so the 41 old places hold.
- **Names of either case.** The full patch writes many files again in small
  letters. Locomotives are matched to their bodies without regard to case.
- **The table of how many of a type a town takes** is the same in both
  executables, byte for byte.

## The hidden rules

The full patch's word at a rule's `+0x28` is 2 on 25 rules. What reads it:

| At | 1.05 | 1.06 |
| --- | --- | --- |
| `0x00412599`, whether a rule applies | the word `+0x24`: only after the upgrade; the word `+0x28`: only before it | the bytes `+0x24` and `+0x25` for the same two; `+0x28` is not read |
| `0x0040fb92`, the same for a building that stands | the answer alone | the answer with the bits of `+0x28` turned round |
| `0x004b4057` and `0x004b46f1`, the only two callers of the last, in the building's window | any answer | the bit 2 of it |

So under 1.06 such a rule runs like any other and the window leaves it out,
which is what the release notes say of it. 1.05 would take the 2 for "until the
upgrade". `Rule::hidden` keeps it apart. The freight model used neither
condition, so no result moves. A rule that has 1.06's byte at `+0x25` is in no
root and is not read.

## What a map offers

- **An industry** is offered if the scenario's list has it (`0x00434ea0`,
  asked for each type at `0x00412c10`). **No shipped map lists one of the added
  industries**, so on those maps the full patch changes what the old works
  take, and towns may build the two added municipal types, *Construction Firm*
  and *Hospital*. *Texas Tea* offers 32 industries under every profile.
- **Correction (2026-12-24, #454).** This page said that a building that is no
  industry is offered always, and that both executables agree. That holds for
  1.05 alone. At `0x00412c10` 1.05 asks the list only for an industry that is no
  port or warehouse; 1.06 asks it for every type, and fills the list for older
  files (`0x00437737`). Where a new game draws its towns both ask it for
  industries only (`0x00423b66`), so nothing this engine does changes. What the
  other entries permit is
  [#455](https://github.com/diegoami/rt3engine/issues/455)'s; the patch's
  changelog speaks of ports, warehouses and other buildings a player may build.
- **A locomotive** is offered if the map's list has its title, or if the map
  allows its whole region (`0x00461e00`). So added ones do appear: *Germantown*
  allows 32 types under vanilla and 42 with the full patch, *Ireland* 38 and
  53. The two with a new title are lost where only the map's list has them:
  *Tex-Mex*, which names both, goes from 30 to 28.

The artifact has the two counts for all 40 maps. What events then change is
not in them.

## Where the original takes a resource from

Read at `0x0053c820` (loose files), `0x0053ccf0` (archives) and `0x0053b390`
(the search). The order is the same in both executables.

1. **Folders in turn:** `2D`, `3D`, `GrayscaleMaps`, `Sound`, `BuildingTypes`,
   `CargoTypes`, `EngineTypes`, `Other`, `PopTopExtraContent`,
   `UserExtraContent`, then the maps, the saves and the tutorial.
2. **A loose file wins over every archive**, and of two loose ones the later
   folder's.
3. **Of the archives the first wins**, taken by folder and then by name.

| | Minimal | Full |
| --- | ---: | ---: |
| Archives in `PopTopExtraContent`, their entries | 0 | 19, 935 |
| Entries of theirs that an earlier folder's archive has, so never seen | 0 | 0 |
| Loose files used in place of a packed one | 3 windows | the same 3 |

**No typed record is in any archive**, and the game reads those from their own
folders by a directory search (`0x0041ede0`, `0x00412fca`, `0x004196ea`,
`0x0041d7e8`, `0x00461f38`). So neither extra folder reaches the simulation.

## Limits of the original

The patch's own notes give 52 cargoes, 110 building types with the 12 ports
and 12 warehouses, and 129 locomotives that events can change (100 in 1.05).
This engine shares only the first, which is the map format's.

## What was checked

- **Made-up installations, in CI:** a record found by name whatever its place;
  files written in another order, and renamed so that the order turns; each
  kind of broken reference named, and refused for a community profile without
  a path in the message; an edited vanilla root tolerated; 52 cargoes taken
  and 53 refused; a moved copy with an equal catalogue and identity, an edited
  one with neither; types of one marker told apart, or left open; footprints
  of one name that agree, differ, or are missing.
- **The real roots:** the counts above. *Germantown* makes lumber from logs on
  all three, and its state after three years is the same to the bit on vanilla
  and the minimal root.
- **A chain of the full patch:** ore to ingots and rock to ceramics. Since no
  shipped map lists it, the test writes a copy of *Germantown* to a temporary
  folder with three names in its lists replaced. On the other two roots the
  same map has no such cargo or industry, and the three names are reported as
  missing.
- **An added locomotive:** the *Mogul* is in the full catalogue alone, is
  allowed by *Germantown* and *Go West!* and not by *Ireland*, and has its speed.

## Not done

- **No store of catalogues.** Nothing reads one twice yet, so nothing is
  kept. Whoever does ([#456](https://github.com/diegoami/rt3engine/issues/456),
  [#457](https://github.com/diegoami/rt3engine/issues/457)) keys it by the
  installation's `Identity`, which has the content's fingerprint.
- **By name in the window.** `rt3play` hands over a folder and chooses no profile
  ([#458](https://github.com/diegoami/rt3engine/issues/458)); `rt3ctl` does since
  [#457](https://github.com/diegoami/rt3engine/issues/457). The window prints a new
  cargo as `~4467Concrete`; `typed::plain_name` gives its words, and
  `typed::numbered_name` the number of its text in `RT3.lng`.
- **Rules of 1.06** ([#455](https://github.com/diegoami/rt3engine/issues/455)).
  Its events number 129 locomotives in another way than
  `rt3_kit::events::kind` reads 101.
- **Maps and saves of version 9901**
  ([#454](https://github.com/diegoami/rt3engine/issues/454)).
