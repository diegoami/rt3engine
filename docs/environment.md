# Environment

Reference machine: the owner's Linux box (Ubuntu 24.04) with the GOG
installation reachable through the Windows mount.

## Original installation

Files that are not in git (the installation, the save fixtures, the Ghidra
project, the oracle's Wine prefix) are on the owner's Drive; a cloud session
or a new machine restores them into `.cache/` as
[artifacts.md](artifacts.md) says (`bash tools/cloud-setup.sh` for the
vanilla root and saves; `bash tools/cloud-setup.sh profiles` for all three
roots; `all` for every part).

- `RT3_HOME` names the Railroad Tycoon 3 root. Default on this machine:
  the GOG install at `/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3`
  (referenced only through `RT3_HOME`; always treated read-only).
- `RT3_SAVE` optionally names one owner-supplied original `.gmc` save fixture;
  `RT3_CONTROL_SAVE` optionally names the first independently generated `.gms`
  control fixture; `RT3_CONTROL_SAVE_2` optionally names the second for the
  differential producer; `RT3_TRACK_SAVE` optionally names a save from a run
  with built track and at least one train, used by the rail-section check and
  by the save-entry producer and run; `RT3_MISMATCH_SAVE` optionally names a
  save whose consist differs from the declared one (the owner's five-car
  `1.gms`, private, on Drive only), used by the boot check that the save's own
  consist runs by default. All are read-only inputs to their
  inventory/diff/boot producers and tests, normally in the gitignored working
  area. Save bytes
  never enter Git. CI self-skips them when unset, just as install-backed
  checks self-skip without `RT3_HOME`.
- Verified content (2026-11-21): `RT3.exe` (PE32, 2.3 MB), `Data/` with
  `2D/3D/Sound` PK4 archives, typed directories (`BuildingTypes`,
  `CargoTypes`, `EngineTypes`, `TreeTypes`), `Configuration/*.cfg` (binary),
  `Language/RT3.lng` (INI-like text), `GrayscaleMaps/*.TGA`, `maps/*.gmp`,
  mp3 music/voice, no user saves yet. Aggregate inventory:
  [evidence v1](evidence/install-inventory-v1.json) — 1,175 files, ~2.02 GB
  (counted anew on 2026-12-24: what the game ships, with saves, logs and this
  project's own programs beside it left out, #460).
- Executable identity and patch level (2026-11-25): `RT3.exe` is PE32,
  2,330,624 bytes, SHA-256
  `accb099b0d8ebac8b50c539a5cc91a863bc9ae399ae70da382ff1c22301e38a2`;
  `d8tx.dll` is 73,728 bytes, SHA-256
  `2b48ca33982fe78729fec134596d062ed1595019c77d80e729569f79d4fdcc5b`.
  Patch level is recorded as **1.05 by inference**, not from an independent
  executable-build check: the bundled `History.rtf` ends at "Version 1.05
  Changes", and the 40 current maps carry the version word 9701 (`0x25E5`),
  the community-documented 1.05 map mark (1.06 maps use 9901, `0x26AD`; the
  three legacy maps carry 9609/9610). The PE version resource is not diagnostic
  (FileVersion `1`, ProductVersion `0, 2, 0, 1`), and no independent build
  identifier has been matched to the hashes above, so a 1.06 executable cannot
  be excluded from this evidence alone. Version-9901 originals are rejected by
  the current parser; that is a statement about parser scope, not about which
  patch built this executable. (2026-12-24) The image's own markers: link
  stamp 2004-09-08 14:27:02 UTC, numeric version resource `0.5.0.1`, file
  version word 9701 — all consistent with 1.05; what that establishes about
  the external reference's image, and what it does not, is in
  [executable-identity-v1.md](evidence/executable-identity-v1.md).

### Research installations (2026-12-24, #449)

Three roots, named by `RT3_HOME_105`, `RT3_HOME_106` and `RT3_HOME_106_FULL`;
`RT3_HOME` names the first of them. All three are read-only, and no tool of
this repository writes into any of them.

| Root | What it is | `RT3.exe` |
| --- | --- | --- |
| vanilla-105 | The GOG installation. The default, and the fidelity target | `accb099b…`, as above |
| community-106 | The unofficial community 1.06 patch, core components only | `1993c46deaac37f568535214ed4016bb9372d050fdee95a2f8a87164b8a7f1b6`, same length and same header as vanilla |
| community-106-full | The same patch with its building and locomotive components | the same as community-106 |

Both patched roots keep the vanilla image beside the patched one, as
`RT3.exe.105`. The patched image keeps every header field, the link time
stamp included: it is known by its digest alone. What each root holds and how
they differ is in
[install-comparison-v1.md](evidence/install-comparison-v1.md); none of the
three holds a save. The inventory of `RT3_HOME` does not move with what is
put beside the game: `rt3ctl inventory` leaves a user's files and this
project's programs out and lists them with `--excluded`
([#460](https://github.com/diegoami/rt3engine/issues/460)).

How the product chooses between the three, and what each profile is, is in
[compatibility-profiles.md](compatibility-profiles.md) (#451); how a player names
them is in [playing-1.06.md](playing-1.06.md). It reads
`RT3_HOME` for vanilla; `RT3_HOME_105` is the research tools' alone.
`bash tools/cloud-setup.sh profiles` restores all three from Drive into
`.cache/profiles/<profile>/` and exports their variables;
[`cloud-continuation.md`](cloud-continuation.md) is the current handover.

## Toolchain

| Tool | Location / note |
| --- | --- |
| Rust | 1.99.1 (`cargo`/`rustc` on PATH); workspace gates: `make test fmt clippy` |
| GNU make | 4.4.1 at `~/tools/bin/make` (extracted Ubuntu package; no system make on this box). Put `~/tools/bin` on `PATH` |
| Ghidra | 12.2 at `~/tools/ghidra_12.2_PUBLIC`; run headless via the wrapper `~/tools/bin/ghidra-headless` (sets `JAVA_HOME`) |
| Ghidra, cloud session | the zip is on Drive (`ghidra_12.2_PUBLIC_20261016.zip`, sha256 recorded in `artifacts.json`); `bash tools/cloud-setup.sh ghidra` pulls/unpacks it and the projects, or unpack into `.cache/` and `python3 tools/artifacts.py pull ghidra/rt3engine`; JDK 25 from apt (`openjdk-25-jdk-headless`); then `sh tools/ghidra/headless.sh Decomp.java <address>` prints the decompiled function (works on a copy of the project; see the script for two quirks). Community image project: `.cache/ghidra/rt3-106c` (`RT3-106c.exe`) |
| JDK | Ghidra 12.2 requires JDK **25**: `~/tools/jdk-25.0.5.1+2` (wrapper sets it; JDK 21 at `~/tools/jdk-21.0.13.1+2` is spare) |
| Wine | 9.0 (`wine-9.0`, Ubuntu package). The oracle runs on a copy of the installation at `C:\RT3` in the prefix `~/tools/wine-rt3`; the GOG install stays untouched. Launcher `tools/oracle/launch.sh` (binkw32 disabled, Wine virtual desktop, GLX-capable Xvfb under a renamed binary). It asks for a native d3d8 and d3d9; the prefix kept on Drive was thought to have DXVK's and has Wine's own, byte for byte those of Ubuntu's Wine 9.0 (2026-12-27). Take the capture lock below before any oracle boot. On the WSL host (2026-12-24) Wine 10 in WoW64 mode boots all three roots with no DLL override (`RT3_DLL_OVERRIDES=`) on Wine's own D3D8 over llvmpipe; each profile is staged with its own prefix by `tools/oracle/profiles.py`. Cloud restore: `bash tools/cloud-setup.sh wine` restores the prefix files; Wine and the display packages are added by hand (*The original in a cloud container*, below) |
| Python | 3.12.3 (helper scripts only; stdlib) |

Installations live in `~/tools` (user-space; `sudo apt` requires the owner).
Recommended shell setup:

```sh
export PATH="$HOME/tools/bin:$PATH"
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
```

### The second host: Windows with WSL2 (2026-12-17)

The owner's other machine ([0004](decisions/0004-windows-companion.md),
`m9-windows-run.md` in the evidence) has the same tools in different places,
and two things do not work as above:

- In its WSL2 (Ubuntu), Ghidra 12.2 is `~/tools/ghidra_12.2_PUBLIC` and JDK
  25 is `~/tools/jdk-25.0.5.1+2` (or the system JDK 25); there is no
  `~/tools/bin`, and `make` is `/usr/bin/make`. If WSL's rclone has no
  `rt3drive` remote, the Drive is reached with the Windows rclone
  (`%LOCALAPPDATA%\Programs\rclone`), which has it — otherwise
  `bash tools/cloud-setup.sh` restores the parts directly. Each installation
  root can be restored from Drive (`profiles` selector) instead of relying on
  a host folder.
- That checkout has `core.autocrlf=true`, so every shell script in the
  working tree has CRLF line endings and `tools/ghidra/headless.sh` fails
  under WSL (`set: Illegal option -`). Run what it does by hand there: copy
  the project out of the repository (Ghidra refuses a path with a directory
  starting with `.`), `export JAVA_TOOL_OPTIONS=-Duser.name=diego`, and

  ```sh
  "$HOME/tools/ghidra_12.2_PUBLIC/support/analyzeHeadless" ~/ghidra-rt3-project rt3 \
    -process RT3.exe -noanalysis -readOnly \
    -scriptPath /mnt/c/<checkout>/tools/ghidra -postScript <Script.java> <args>
  ```

  The project copy is made with
  `cp -r .cache/ghidra/rt3engine ~/ghidra-rt3-project` from the checkout.
  A Linux checkout, as in a cloud session, runs the script as it is.
- Measured on that host (2026-12-24): Ghidra 12.2 runs on the system JDK 25, so
   no JDK under `~/tools` is needed; Wine 10.0's packages are present in WoW64
   mode (no `wine` loader) and the game runs there: all three installations
   booted to the main menu under Wine's own Direct3D 8 with no DLL override,
   each from a prefix of its own
   ([research-runs-v1.md](evidence/research-runs-v1.md)). Save fixtures and
   the three roots are restored from Drive with `bash tools/cloud-setup.sh
   profiles`; without a restore the save-backed checks self-skip. A Ghidra
   project is made there by importing a copy of the executable into a folder
   of the session's working area, never the installation itself.

## Cloud sessions

A cloud session clones this repository and runs:

```sh
bash tools/cloud-setup.sh            # vanilla root + saves
bash tools/cloud-setup.sh profiles   # all three roots + saves
bash tools/cloud-setup.sh all        # every part in artifacts.json + pinned OpenRT3
. .cache/env.sh                      # in every command of a tool's shell
python3 tools/artifacts.py verify
make test
```

Selectors and the full layout are in [artifacts.md](artifacts.md); the
current state and open work are in
[cloud-continuation.md](cloud-continuation.md). `env.sh` exports only what
is present: `RT3_HOME`, `RT3_HOME_105`, `RT3_HOME_106`,
`RT3_HOME_106_FULL`, the save variables (including `RT3_MISMATCH_SAVE`),
`OPENRT3_REFERENCE` when the research selector restored them. The script
never falls back from an explicitly requested community profile to vanilla:
a missing/corrupt/wrong archive is an error.

**A test program that dies without a word.** On some cloud machines (seen
2027-01-02) the software graphics driver makes an instruction the processor
does not have, and the programs that draw with the card (`gpu3d`'s `card`,
`rt3play`'s `session_host_3d` and `window_on_card`) die of SIGILL. There is no
line with `FAILED` then: look for `signal:` and `error: test failed` too, and
see that every program has a result. `GALLIUM_OVERRIDE_CPU_CAPS=avx` in front
of the command limits what the driver makes, and the three pass.

### The original in a cloud container

Measured on 2026-12-24 in the container of the project's cloud environment
(Ubuntu 24.04, four cores, no GPU). It has Xvfb and starts without Wine.
These packages were added, all from the Ubuntu archive:

```sh
dpkg --add-architecture i386 && apt-get update
apt-get install -y --no-install-recommends wine wine64 wine32:i386 \
  libgl1-mesa-dri:i386 libgl1:i386 libglx-mesa0:i386 \
  mesa-vulkan-drivers:i386 libvulkan1:i386 xdotool x11-apps x11-utils imagemagick
```

- With them, vanilla-105 **booted to its main menu** (Version 1.05) through
  the research launcher, on Wine's own Direct3D 8, the
  menu still after 174 s; and `tools/oracle/save_start.sh` then **made and
  saved a British Isles start** there, on the same prefix. The installation
  read unchanged after each run. The owner's prefix from Drive is not needed.
- **A plain call works:** the driver takes out the two variables of a cloud
  session that stop Wine or the game (`TMPDIR`,
  `NoDefaultCurrentDirectoryInExePath`), and a run with `--profile` needs no
  `RT3_DLL_OVERRIDES`. A Wine called by hand needs
  `env -u TMPDIR -u NoDefaultCurrentDirectoryInExePath`. Measured in
  [research-runs-v1.md](evidence/research-runs-v1.md), *What the cloud
  container needed*.

- **The ground of the 3D view is white** unless the word at byte 196 of the staged copy's `Data/Configuration/engine.cfg` is
  set from 1 to 0 before the start: with 1 the program goes without its shaders. Bytes 4 and 8 are the picture's width and
  height. Both in the staged copy only, never in the installation
  ([picture-differences-v1.md](evidence/picture-differences-v1.md)).

A boot is claimed from its run log and frame, never from files alone.
Native Windows play is still verified on the owner's host.

## Conventions

- **Capture-lock coordination (2026-11-23):** before booting the
  emulator/display pipeline (any oracle run or its reproduction,
  including by reviewers), take the exclusive advisory lock per
  `tools/oracle/capture_lock.py`
  (`~/projects/onenil-archaeology/.cache/capture.lock` where that project's `.cache` exists, else `.cache/capture.lock` in this repository, as in a cloud session; `RT3_CAPTURE_LOCK` overrides; held for the whole
  capture, auto-released on exit; never delete it to force entry). Plain
  gates without emulator boot (cargo test/fmt/clippy, evidence checks)
  need no lock. Review prompts for oracle-touching changes must state
  this.
- Never write into `RT3_HOME`; oracle saves and captures go to a working
  directory outside it (e.g. `review-tmp/`, gitignored).
- Evidence regeneration: `make evidence-regen` / `make evidence-check`
  (self-skip without `RT3_HOME`).

## Native Windows companion

Native AutoHotkey, controlled-save and Windows-capture work belongs to
[rt3engine-windows](https://github.com/diegoami/rt3engine-windows), created by
owner decision [0004](decisions/0004-windows-companion.md). Use a disposable
RT3 copy there; export only read-only save fixtures and derived evidence to
this repository when a private transfer is possible. Pure Windows sessions
use `RT3_PRIVATE_OUT` and no WSL/shared-filesystem assumption. A DirectX 8.1
warning may be dismissible; record it, click OK and verify the playable game
window rather than treating the warning alone as fatal.
