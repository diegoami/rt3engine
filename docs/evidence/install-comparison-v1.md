# Installation comparison v1 (#449, #451)

What the owner's three installations hold and how they differ, file by file.
**Claim level: file identity and inventory.** Nothing here loads or runs the
game, and nothing here is a playability or fidelity claim.

Producer (metadata only — relative paths, sizes, SHA-256 digests, classes;
no content, no absolute path, no time of this machine):

```sh
python3 tools/install-audit.py --out docs/evidence/install-comparison-v1.json \
    --root "vanilla-105=$RT3_HOME_105" \
    --root "community-106=$RT3_HOME_106" \
    --root "community-106-full=$RT3_HOME_106_FULL"
make evidence-check    # the same command; skips itself without the three variables
```

Artifact: [install-comparison-v1.json](install-comparison-v1.json). The
roots are read, never written. `RT3_HOME` names the vanilla root.

## The three roots (2026-12-24)

| | `vanilla-105` (`RT3_HOME_105`, also `RT3_HOME`) | `community-106` (`RT3_HOME_106`) | `community-106-full` (`RT3_HOME_106_FULL`) |
| --- | --- | --- | --- |
| Files / bytes | 1,175 / 2,023,435,173 | 1,191 / 2,026,990,828 | 1,383 / 2,083,048,954 |
| Game data (executable, configuration, map, resource) | 1,093 files | 1,097 files | 1,202 files |
| `RT3.exe` SHA-256 | `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2` | `1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6` | the same as `community-106` |
| `RT3.exe` size | 2,330,624 | 2,330,624 | 2,330,624 |
| Numeric version resource | product `0.5.0.1`, file `1.0.0.1` | product `0.6.0.1`, file `1.0.0.1` | the same |
| Manifest digest (game data) | `ce6d8f80a4593e10…` | `4e3cca23f98ccb17…` | `a4249f36a66fe7c2…` |
| Shipped maps | 41 | 41, identical | 41, identical |
| Saves in `Saved Games` | none | none | none |

The owner's working roots at audit time also held six files of this
project's own (`rt3ctl.exe`, `rt3play.exe`, `play.cmd` at the root and once
more in a download folder) and the vendor's log `goglog.ini`. They are not
game data and the clean archives restored from Drive leave them out, as the
inventory [install-inventory-v1.json](install-inventory-v1.json) already
does ([#460](https://github.com/diegoami/rt3engine/issues/460)); the counts
above are the installation only. The inventory's two installer files, the
shortcut and `unins000.dat`, encode where the game was installed, so they
differ from an installation at another path (#463).

The string fields of the version resource (`FileVersion` `1`,
`ProductVersion` `0, 2, 0, 1`) are the same in all three and say nothing; the
numeric record is what differs. No executable holds a patch-version string.

## Executable identity

- **Vanilla.** The digest reproduces [environment.md](../environment.md)
  (`accb099b…`). PE32, i386, linker 7.0, entry point `0x1A313B`, image base
  `0x400000`, `SizeOfImage` `0x9C9000`, link stamp `1094653622`
  (2004-09-08 14:27:02 UTC), checksum 0, five sections (`.text`, `.rdata`,
  `.data`, `.data1`, `.rsrc`).
- **Community.** `1993c46d…`: the same length, and **every header byte is the
  same**, stamp, entry point, `SizeOfImage` and section table included. It is
  an in-place patch of the vanilla image, not a build of its own. Both 1.06
  roots hold it, and hold the vanilla image beside it as `RT3.exe.105` with
  the vanilla digest.
- `d8tx.dll`, `binkw32.dll`, `Mss32.dll` and the vendor libraries are the
  same in all three roots.

So no PE header field, and no time stamp, tells vanilla from community 1.06;
only a digest does. The tool reports a digest outside its table as
`unrecognized`, never as a build.

## What differs

**A. Vanilla → community-106 (the core patch).**

| Change | Files |
| --- | --- |
| Changed in place | `RT3.exe` |
| Added game data | `Data/PopTopExtraContent/DefaultDialog.win` (2,310 bytes), `EventEffects.win` (10,394), `editorDetail.win` (62,667), `rt3_whistle_twotone.wav` (90,492) |
| Added installer leftovers | `Patches/` (installer, its script, release notes in English and German, changelog, licence, banner, two readmes), `backup/RT3.lng`, `RT3.exe.105`, `uninst106.exe` |

**The minimal installation is not executable-only.** It adds three window
layouts and a sound. Typed data, configuration, maps and all other resources
are byte-for-byte those of vanilla.

**B. Community-106 → community-106-full.**

| Change | Count | Files |
| --- | --- | --- |
| Changed | 31 | 30 `Data/BuildingTypes/*.bca` (29 of them, not `DepartmentStore.bca`, copied first to `backup/Bldg/`); `Data/Language/RT3.lng` |
| Removed | 38 | 19 locomotives' records in `Data/EngineTypes/` (`.car` and `.lco`), copied first to `backup/Loco/` |
| Added game data | 143 | 10 cargoes (`Data/CargoTypes/~44…~45*.cty`), 20 building files (10 new `.bca`, each with a 41,827-byte `.bty`), 90 `Data/EngineTypes/` files, 23 `Data/PopTopExtraContent/` files (19 `.pk4` archives, two profile pictures with their `.imb`) |
| Added installer leftovers | 87 | `Patches/src/` (the patch's own assembly and C sources, 16 files), four locomotive documents, `backup/Bldg/` and `backup/Loco/` |

`DepartmentStore.bca` was replaced **without** a copy in `backup/`: its
vanilla bytes exist only in a vanilla root.

**C. Vanilla → community-106-full** is A plus B: one changed executable, one
changed language file, 30 changed building files, 38 removed and 147 added
game-data files.

## Installer components

Read from the installer's own script (`Patches/rt3patch.nsi`, identical in
both 1.06 roots), by the names it shows in English. The installer's numeric
version reads `1.6.3.02`; its release notes are dated 2007 and are signed
"milo".

| Component | On disk in | Evidence |
| --- | --- | --- |
| Boilerplate (required); *Railroad Tycoon 3 patch 1.06* | both | A |
| Install source code for patch | full only | `Patches/src/` |
| Install new cargo types | full | 10 `.cty`, `Cargo106.PK4` |
| Install new buildings | full | 10 `.bca` with `.bty`, `Building106.pk4` |
| Add new cargo chains to existing buildings | full | 29 changed `.bca` with copies in `backup/Bldg/` |
| Make Fertilizer Factory buildable; Set historical growth for Department Store | full | `Fertilizer Factory.bca`, `DepartmentStore.bca` among the 30 changed |
| New Locomotives: European (13 packs), American (6 packs) | full | 19 `.pk4` under `Data/PopTopExtraContent/`, 19 new locomotive records under `Data/EngineTypes/` |
| Patches to Existing Locomotives (19) | full | the 38 files removed, 38 with other names added |

The 90 added files of `Data/EngineTypes/` are those 19 new records, the 19
replacements and their tenders.
| Locomotive Readme, Locomotive Chart; documentation | full; both | four PDFs in `Patches/`; two in the minimal root |
| Add Documentation to Menu | not observable | it would write outside the roots |

**Coast to Coast is not a component of the patch** (settled 2026-12-24 for
[#451](https://github.com/diegoami/rt3engine/issues/451); it was recorded here
as pending). It is PopTop's own expansion: the vanilla root's `History.rtf` has
a section on it, and that root holds `Data/2D/RT3_CoastToCoast.PK4` and
`maps/Coast to Coast.gmp`. The script names no such component, and the patch's
release notes only mention the expansion's locomotives. The component set of
each profile stands as *observed on the owner's roots*;
[compatibility-profiles.md](../compatibility-profiles.md) cites it as such.

## The engine's own readers

`rt3ctl typed list --path <root> --json` on each root:

| | vanilla-105 | community-106 | community-106-full |
| --- | --- | --- | --- |
| Cargo types | 41 | 41 | 51 |
| Building types | 190 | 190 | 200 |
| Building behaviours (subrecords, scripts) | 67 (99, 35) | 67 (99, 35) | 77 (159, 75) |
| Locomotives | 66 | 66 | 85 |
| Car types | 145 | 145 | 178 |
| Language strings | 3,868 | 3,868 | 3,917 |

The minimal root reads as vanilla through the typed-data loaders. The full
root parses to the end with the current readers; whether every reference of
its new records resolves (models and textures inside the new archives) is
[CP2](https://github.com/diegoami/rt3engine/issues/453)'s question and is not
claimed here.

## What follows, and what does not

- No shipped map differs between the roots: a map or save with the version
  word 9901 can come only from what the patched game writes.
- The release notes say installing or uninstalling locomotives disrupts
  existing saves, engines changing type. That is a published claim, not an
  observation; the changed locomotive list above is where it would show.
- **Not established here:** that either patched root starts, plays or saves;
  what the added windows and sound are used for; whether the game reads the
  archives in `Data/PopTopExtraContent/` ahead of, behind, or beside the
  others. Each needs the original running or the executable read.

## Limits

- No root holds a save, so no root is a save fixture.
- A file the rules do not place is reported `unclassified`; on these roots
  there is none.
- The audit reads the installations through the filesystem mount and does
  not compare time stamps: a file is what its bytes are.
- Tests of the tool on synthetic roots: `python3 tools/install-audit-test.py`
  (`make research-tools-test`).
