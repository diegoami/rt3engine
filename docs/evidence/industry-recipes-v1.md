# Industry recipes: the `.bca` record (v1)

Claim level: **read from the executable, checked over all 67 files**.
Established 2026-12-23 for
[#363](https://github.com/diegoami/rt3engine/issues/363). Implemented in
`rt3-kit::recipes` (`crates/rt3-kit/src/recipes.rs`). It closes the `.bca`
field map that [typed formats](typed-formats-v1.md) left open. What the game
does with the loads a building makes is in
[freight movement](freight-movement-v1.md).

Addresses are the image's (base `0x00400000`). Each statement below is one of:
**read** (the executable's code or constants), **measured** (over the shipped
files), **stated** (the manual or `RT3.lng`), or **inferred**.

## The layout

The parser `0x004120b0` reads the fields one after another into a building
type object, so the length of each read and its destination give the layout.
All values are little-endian. A record is `55 + 188 × rules + 169` bytes,
version 1010.

### Header, 55 bytes (file offset = object offset)

| Offset | Type | Field | Shipped values |
|---|---|---|---|
| `+0x00` | i32 | version | 1010 |
| `+0x04` | char[30] | name, which a `.bty` refers to | |
| `+0x22` | u32 | base cost, dollars | 0 to 5,000,000 |
| `+0x26` | i16 | first year offered (`0x00412510`) | 0 (always) to 2005 |
| `+0x28` | i16 | not used by the functions read | `0xCCCC` fill |
| `+0x2a` | f32 | **capacity**: loads a year made by the rules with inputs | 0 to 10 |
| `+0x2e` | u32 | not used by the functions read | `0xCCCCCCCC` fill |
| `+0x32` | u8 | class: 0 house, 1 railroad, 2 industry, 3 municipal, 4 station support, 5 dummy | |
| `+0x33` | u32 | number of rules | 0 to 22 |

### Rule, 188 bytes

The parser copies a rule to memory as it stands and fills in the cargo
indices.

| Offset | Type | Field |
|---|---|---|
| `+0x00` | u32 | kind: 0 makes a cargo, 1 only consumes |
| `+0x04` | f32 | loads made by one run |
| `+0x08` | char[20] | cargo made; for kind 1 the placeholder `{Demand Only}` |
| `+0x1c` | i32 | cargo index, filled at load |
| `+0x20` | i16 | first year. At load raised to the latest [availability cutoff](typed-formats-v1.md#cargo-availability-cutoff) among the rule's cargoes |
| `+0x22` | i16 | last year, inclusive |
| `+0x24` | u32 | applies only once upgraded (0 in all 99 rules) |
| `+0x28` | u32 | applies only until upgraded (0 in all 99 rules) |
| `+0x2c` | i32 | number of inputs, at most 5 by the space |
| `+0x30` | 5 × 28 | inputs: char[20] cargo, i32 index filled at load, f32 loads a run |

`0x00412560` decides whether a rule applies: the year is within the rule's
years, the two upgrade conditions hold, and the cargo made is one the scenario
offers. With one scenario flag clear, every input must be offered too.

**The `{...}` texts are not scripts.** `{Demand Only}` is the only one, in 35
rules, exactly the 35 of kind 1 (measured). The executable tests the kind word
and never the text.

### Trailer, 169 bytes

| Trailer offset | Object | Type | Field |
|---|---|---|---|
| `0` | `+0x3b` | u32 | a company can build it (inferred: 1 for factories, stations and support buildings, 0 for mines, farms and town buildings; tested by the building list `0x00509d80`) |
| `4` | `+0x3f` | u32 | a company can buy a standing one (inferred: also 1 for mines and farms; tested at `0x004b6fe0` and `0x0040fcc0`) |
| `8` | `+0x43` | u32 | upgrade cost, **replaced at load** |
| `12` | `+0x47` | f32 | increase from the upgrade, **replaced at load by 1.0**, which is +100 % |
| `16` | `+0x4b` | u32 | has an upgrade |
| `20` | `+0x4f` | char[61] | long name (`Cattle Ranch`) |
| `81` | `+0x8c` | u8 | railroad kind: 0 to 2 small, medium, large station, 3 service tower, 4 maintenance |
| `82` | `+0x8d` | 5 × i32 | weights when a town adds a municipal building (`0x00412ca0`), one per range of a figure of the town with the bounds 62.5, 87.5, 117.5 and 155 (`0x00421490`) |
| `102` | `+0xa1`, `+0xad` | 3 × (f32, f32) | passengers, mail, troops: the weight as a destination, then as an origin |
| `126` | `+0xb9` | u8 | station support kind: 1 hotel, 2 tavern, 3 post office, 4 customs house |
| `127` | `+0xba` | u8 | is a port |
| `128` | `+0xbb` | u8 | is a warehouse |
| `129` | `+0xc0` | 36 bytes | zero in every file |
| `165` | not read | 4 bytes | zero in every file |

**Ports and warehouses carry no rules in their files.** `0x00412d70` makes 12
variants of each, `Port00` and so on, and fills them from the scenario record:
blocks of `0x4e1` bytes from `+0x1024`, each a rule count, up to five rules in
the layout above and the capacity at `+0x3b0` of the block. So what a port
buys or sells is a property of the map.

## What a rule means

Rates are loads a year, spread over 12 monthly runs of `0x004101e0`. A `.bty`
multiplies them by its size word (the u32 after its 30-byte name: 4 for large
houses, 2 and 3 for some shops, otherwise 1; measured) and an upgrade doubles
them.

- **Makes, without inputs** (mines, wells, camps, farms): the loads are the
  yearly rate.
- **Makes, with inputs** (factories): the header's capacity is the yearly
  output. `capacity / loads made` is the number of runs, so a steel mill
  (capacity 10, 2 steel a run) takes 5 iron and 5 coal. When several such
  rules apply they share the capacity.
- **Only consumes**: the input loads are wanted a year.

A farm has one rule of each making kind. It grows its free crop and, given
fertilizer or corn, up to its capacity more.

These are nominal rates. Prices and stocks move them, as
[freight movement](freight-movement-v1.md#production) sets out.

## The chains

From `industry_recipes` (measured). Costs are the build cost defined below,
and the years include the cargo cutoffs.

| Industry | From | Build cost | Upgrade | One run | Loads a year |
|---|---|---:|---:|---|---:|
| Sheep Farm | 1800 | $200K | none | wool | 2 |
| | | | | 1 corn → 1 wool | 1.5 more |
| Cotton Farm | 1800 | $200K | none | cotton | 2 |
| | 1905 | | | 0.2 fertilizer → 1 cotton | 2 more |
| Textile Mill | 1800 | $1,200K | $715K | 1 cotton → 1 clothing | 4 |
| | | | | 1 wool → 1 clothing | |
| Logging Camp | 1800 | $200K | none | logs | 2 |
| | | | | pulpwood | 1 |
| Lumber Mill | 1800 | $1,500K | $845K | 1 logs → 1 lumber | 5 |
| Coal Mine | 1800 | $300K | none | coal | 3 |
| Iron Mine | 1800 | $200K | none | iron | 2 |
| Steel Mill | 1856 | $2,700K | $1,560K | 1 iron + 1 coal → 2 steel | 10 |
| Oil Well | 1860 | $400K | none | oil | 3 |
| Oil Refinery | 1890 | $2,700K | $1,560K | 1 oil → 1 diesel | 8 |
| Plastics Factory | 1945 | $2,300K | $1,300K | 1 oil → 1 plastic | 8 |
| Electric Plant | 1890 | $1,400K | $780K | wants 3 oil, 3 coal | none |
| Tool and Die | 1800 | $1,600K | $910K | 1 iron (to 1876), steel, aluminum or plastic → 1 goods | 3 |

Houses want 20 cargoes at 0.01 to 0.05 loads a year each, and two of them,
coal and oil, end in 1910.

## Costs

- **Building** (`0x005084a0`). From executable version 1.03 a factory costs
  its base plus about an eighth: above $1,000,000,
  `trunc((base / 8 + 50,000) / 100,000) × 100,000`; otherwise the same with
  25,000 and 50,000. A *factory* (`+0x78c`, `0x00411ce0`) is an industry whose
  rules all take inputs, so mines and farms pay the base.
- **Upgrade** (`0x004123e5`): `trunc(base × 0.65 / 5,000) × 5,000`, at least
  5,000. The manual states that it doubles capacity (chapter 6).

Scenario, company and territory adjustments multiply both and are 1 by
default (`0x00436590`).

## Against the original on screen

From the GermanTown guide (`docs/ui/germantown.md`, on the branch
`docs/germantown-economy-guide` when this was written):

| Seen | From the data | |
|---|---|---|
| Textile Mill turns cotton or wool into clothing | its two rules | agrees |
| at most 4 loads a year | capacity 4 | agrees |
| costs $1,200K | base 1,100,000 + surcharge 100,000 | agrees |
| Tool and Die, at most 3 a year | capacity 3 | agrees |
| its upgrade offers twice the capacity for $910K | 65 % of 1,400,000 | agrees |

The $1,200K and $910K appear in no file. They are the check on the two cost
formulas.

## Open

- The town figure behind the five municipal weights.
- The names of the two build and buy words rest on the corpus and on where
  they are tested; #393 read both places ([industry-ownership-v1.md](industry-ownership-v1.md)).
- The class names are ours.
- Closed 2026-12-23 (#379): `BuildingType::size` is the `.bty` size word.

## Reproduce

```sh
export RT3_HOME=...   # the installation
cargo test -p rt3-kit recipes
cargo run -q -p rt3-kit --example industry_recipes        # every type
cargo run -q -p rt3-kit --example industry_recipes mill   # by name
```

The corpus test pins the 99 rules, the 35 that only consume, the chains and
the costs above, and skips without `RT3_HOME`. The addresses were read in a
decompilation of the whole executable (Ghidra) and, wherever a constant or an
order of operands matters, in its disassembly. No original bytes are committed.
