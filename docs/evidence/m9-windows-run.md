# M9 C4 on the owner's native Windows host

Claim C4 ([milestones.md](../milestones.md), milestone 9) requires that, on
the owner's native Windows host, the same offscreen command prints a hash
equal to the Linux golden hash, and that a screenshot of the live window is
recorded. **The owner makes this run.** Until the slots below are filled by
the owner, the Windows half of C4 is **not claimed**.

Why the hashes must agree: `raster2d` draws with integer arithmetic only and
the builder uses only IEEE basic operations (*Why the frame is the same on
every platform* in [raster2d-v1.md](raster2d-v1.md)). The test that pins the
Linux side is `the_committed_scenario_has_the_golden_hash`
(`crates/raster2d/tests/c4_synthetic.rs`), and
`render_prints_the_golden_hash_of_the_committed_scenario`
(`crates/rt3ctl/tests/render_c4.rs`) pins the command's output to it.

The committed scenario needs no private file: it is compiled into
`rt3ctl`. Nothing from the installation is read, so `RT3_HOME` is not needed
for this run.

## The steps

Run in a Windows terminal (PowerShell or `cmd`) at the repository root, on
the `main` commit the milestone candidate names (record it below).

1. Note the commit:

   ```
   git rev-parse HEAD
   ```

2. Build (a stable Rust toolchain for the MSVC or GNU Windows target; no
   other tool is needed, the crates have no external dependency apart from
   `serde_json`):

   ```
   cargo build --release -p rt3ctl
   ```

3. Render the committed synthetic scenario offscreen and write its PNG:

   ```
   target\release\rt3ctl.exe render --png c4-windows.png
   ```

   The output has three lines. The one that matters is the last:

   ```
   scenario committed C4 synthetic scenario
   frame 256x192
   frame-hash be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63
   ```

4. **Expected hash (the Linux golden):**
   `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.
   The run passes only if the printed `frame-hash` equals it exactly. The
   PNG is a viewing aid and is not hashed: its bytes need not be compared.

5. Optionally run the test the Linux gate runs, which asserts the same hash
   from the library and from the command:

   ```
   cargo test --release -p raster2d -p rt3ctl --test c4_synthetic --test render_c4
   ```

6. Live window (slice 4, [rt3play-v1.md](rt3play-v1.md)). Build and start
   it:

   ```
   cargo build --release -p rt3play
   target\release\rt3play.exe --screenshot c4-window-frame.png
   ```

   An 800 × 600 window opens over the committed scenario: green terrain with
   a blue water corner at the lower left, a brown and a red track, a house, a
   rotated station and a three-vehicle train. Try the wheel (zoom about the
   pointer), a left or middle drag and the arrow keys (pan), `+` and `-`
   (zoom). Take the screenshot of the window with the operating system's
   tool (`Win` + `Shift` + `S`, or `Alt` + `PrtScn` for the window) while the
   scenario is at its start view or at a zoom you note below, and keep it
   next to this document. `--screenshot` also writes the first frame the
   window was given as a PNG: it is the window's pixels, not a capture of
   the window, so the claim's screenshot is the operating system's.

   Close the window to end the program (it prints `frames <n>`). If it
   cannot open the window it prints the reason and exits 1.

## Slots the owner fills

Nothing below is filled in by the implementer.

### Run 1

- Date and host (Windows version, architecture):
  2026-12-07, the owner's Windows host: Windows 11, version 26H2 (from
  `winver`), Windows PowerShell 5.1 (German locale). The architecture was
  not reported.
- Commit (`git rev-parse HEAD`):
  `9cd48ba667a924f83349eef930ca835a734213df` (`main` after pull request 215,
  a fresh clone).
- Toolchain (`rustc -V`):
  `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- Build output (the tail of `cargo build --release -p rt3ctl -p rt3play`):

  ```
     Compiling engine v0.1.0 (C:\Users\diego\projects\rt3engine\crates\engine)
     Compiling client-core v0.1.0 (C:\Users\diego\projects\rt3engine\crates\client-core)
     Compiling minifb v0.29.0
     Compiling raster2d v0.1.0 (C:\Users\diego\projects\rt3engine\crates\raster2d)
     Compiling rt3ctl v0.1.0 (C:\Users\diego\projects\rt3engine\crates\rt3ctl)
     Compiling rt3play v0.1.0 (C:\Users\diego\projects\rt3engine\crates\rt3play)
      Finished `release` profile [optimized] target(s) in 18.12s
  ```

- Offscreen command output:

  ```
  scenario committed C4 synthetic scenario
  frame 256x192
  frame-hash be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63
  ```

- Printed hash equals the Linux golden (yes / no):
  **yes**, character for character.
- Live-window command, and what it did with the wheel, a drag and the
  arrow keys (works / does not, and how):
  `target\release\rt3play.exe --screenshot c4-window-frame.png` printed
  `screenshot c4-window-frame.png`. The window opened. The wheel (zoom) and
  the arrow keys (pan) work, and so do the drag and the `+` and `-` keys (the
  owner's report, 2026-12-07).
- Live-window screenshot (file name committed beside this document, or a
  link), the zoom it shows, and what it shows:
  [`c4-windows-window.png`](c4-windows-window.png), the operating system's
  screenshot of the window (802 × 632 with its title bar, titled `rt3play —
  rt3engine 2D view`). It shows the committed scenario: green terrain with a
  blue water corner at the lower left, a brown track with ties at the upper
  left running into a red track, a house (lower left), a rotated station
  (upper right) and a three-vehicle train (two yellow, one blue). The view
  is the one after the owner tried the zoom and the pan, so it is not the
  start view; the zoom was not noted. The screenshot holds only the
  synthetic scenario: no original game byte.

### Verdict on the Windows half of C4

**Matches.** The printed hash equals the Linux golden on native Windows
(Windows 11 26H2), and the live window opens, draws the committed scenario
and answers the wheel, the drag, the arrow keys and `+`/`-`. The screenshot
is recorded above. This is the Windows half of C4 as milestone 9 states it
(`docs/milestones.md`), on the owner's report of 2026-12-07.

# M9 C6: the owner's play session

Claim C6 is the owner's: on the native Windows client the owner lays track,
runs a train, saves, quits and resumes, and records it here. It is human
acceptance and is **not claimed** until the slots below are filled by the
owner. What exists to play with is `rt3play` over a session pair
([rt3play-v1.md](rt3play-v1.md), *Playing a session*).

## The steps

This needs the installation (`RT3_HOME` or `--path`) and a save of the
fixture kind (the track fixture `b1.gms` is the one the tests use). Run in a
Windows terminal at the repository root.

1. Build both programs:

   ```
   cargo build --release -p rt3ctl -p rt3play
   ```

2. Make a session pair outside the installation directory (the commands
   refuse a pair inside it). A long horizon, so the clock does not stop the
   run: one month is 30 ticks, and the window runs one tick per 500 ms by
   default:

   ```
   New-Item -ItemType Directory -Force .cache\m9-c6 | Out-Null
   target\release\rt3ctl.exe sim session init --checkpoint .cache\m9-c6\session.json --log .cache\m9-c6\orders.jsonl --save <the save> --months 120 --seed 7 --path <install root>
   ```

   A save whose train does not have the declared four cars (the owner's `1.gms` has five) runs its own consist, as `--saved-consist` does ([#225](https://github.com/diegoami/rt3engine/issues/225)); it is refused only if that consist cannot be loaded, with the reason.

3. Play. The pair is locked while the window is open:

   ```
   target\release\rt3play.exe --checkpoint .cache\m9-c6\session.json --log .cache\m9-c6\orders.jsonl --path <install root>
   ```

   `F2` selects the Track tool. Click points to lay a path; clicking a track
   end or double clicking finishes it; Enter finishes and Esc cancels; the
   title bar shows the refusal when the engine refuses a path (a slope, the
   water, a turn that is too sharp). `Ctrl+Z` undoes the last path. `F3`
   selects the Train tool: `B` buys a train like yours and picks it; `1`–`9`
   choose its stops from the offered stations and `D` dispatches it. `S` saves; `P` pauses
   the clock; the wheel, drags, arrows, `+` and `-` move the view. The
   existing train runs along the saved track.

4. Quit by closing the window (it saves). Reopen with the `rt3play` command
   from step 3 and record what the owner sees of the restored track and
   train. Close the window again to release the pair's lock, then check the
   pair from the command line:

   ```
   target\release\rt3ctl.exe sim session resume --checkpoint .cache\m9-c6\session.json --log .cache\m9-c6\orders.jsonl --path <install root> --json
   ```

   The `tick`, `orders` and `state_sha256` it prints are the ones the window
   closed with.

5. After closing the client, archive and verify the checkpoint and order log
   together using the [native play evidence procedure](../artifacts.md#native-play-evidence).
   Record the private Drive folder and the session details with the result.

Known limits for this run (the C5 follow-up
[#206](https://github.com/diegoami/rt3engine/issues/206)): a session booted
from a save has declared building footprints (the save's markers, extents
from the declared table, every one tagged `declared`;
[track-orders-v1](track-orders-v1.md)), so laid track is refused for crossing
a house or an industry, and the scene draws them; there are no labels. A
station building is drawn (a marker at the Region zoom). Its footprint blocks
new track as of #253. The stations the save attaches to its track are known to the session
(on the fixture save: Bath, Gloucester and Bath Service Tower), so the Train
tool offers them as stops once a train is picked (`B` buys one and picks it);
the train that runs at the start is the one the save's route gives.

## Slots the owner fills

Filled 2026-12-13 from the owner's play session as reported to the
implementer: the owner's words are quoted verbatim, and the mechanical facts
(the orders log and the resume output) come from the session pair.

### Session 1

- Date and host:
  2026-12-13, the owner's Windows host: Windows build `10.0.26300.9974`
  (`cmd /c ver`), AMD64, German locale (system messages in German).
- Commit (`git rev-parse HEAD`):
  `1c220092a5829053c01dbe4f0651cc13a7da01c4` (`main` after pull request 224,
  a fresh clone). Built with the stable windows-gnu toolchain (rustc 1.100.1)
  after the host's rustup, frozen at 1.68.2 without MSVC Build Tools, could
  not read the lock file.
- Laid track (how many paths, any refusals seen and their text):
  One path (log order seq 7, tick 856, joined to the save's existing chain).
  The owner: *"It is always too steep — Grade is over 0.05 so it will not
  work. On 2D it would be unplayable, because you cannot see it."* Asked
  whether the drawn path showed the grade colours: *"no, it was still red,
  no green at all."* Verified afterwards in the code and filed as
  [#227](https://github.com/diegoami/rt3engine/issues/227): the renderer
  never draws the grade bands — `grade_band` has no caller, the draft and
  the laid track draw in one fixed player style.
- Ran a train (which, for how many ticks, what it did):
  The owner: *"well that work, I could dispatch a train … yeah it went end
  to end."* The log holds eight `buy-train` orders (locomotive `PlanetL`,
  cars `242 A1`, `242 A1`, `2-D-2`, `E-88`; ticks 391–561, 1810 and 1879 —
  the repeats from the keys phase below) and one `assign-schedule` (seq 10,
  tick 1898: train 8, stops 1 and 2, dwell 5); that train ran the laid path
  end to end. The window closed at tick 2211, after 64324 frames.
- Saved, quit and resumed: the `rt3ctl sim session resume --json` output:

  ```json
  {"finished":false,"horizon_months":120,"month":73,"orders":10,"state_sha256":"a99d0795dbf2d123bac557425e1a3eb5023f16603ae292285fa65ab7b7c5d575","tick":2211}
  ```

  The window closed printing `frames 64324 tick 2211 orders 10`; the resume
  prints tick 2211 and orders 10 — the ones the window closed with.

- Anything that did not work:
  - The owner: *"I see the train, I do not see the stations."* (Verified
    afterwards: the scene draws no station buildings; the save's stations
    are known only as stops.)
  - The owner: *"those keys do not seem to work or the UI is very
    unexplaining"* — after clicking into the window, the keys worked.
  - The owner: *"laying track is suspicious, it does not seem that the
    routine translates well how the game lays tracks on different heights,
    2D modelling is too limiting."*
  - The owner's own save `1.gms` refused to boot before the session:
    `rt3ctl: BootFailed: 1.gms: the save carries 5 car and 1 train records;
    the declared consist is 4 cars on one train` (reproduced on both hosts, before the saved consist became the default for a save whose counts differ;
    [#225](https://github.com/diegoami/rt3engine/issues/225)). The session
    was seeded with the track fixture `b1.gms` instead, on the owner's
    decision in conversation. The installation was never written to (its
    `Saved Games` folder is unchanged).

### Session 2

- Date and client: 2026-12-15, native Windows, session version 4. The client
  code is from [#256](https://github.com/diegoami/rt3engine/pull/256), merge
  `89b7bdba6f4ef2919ef9632a1b0eb6852cad51db`. The play checkout
  `123982aab400e35ec3afe78b824b50df038f373b` adds the backup procedure.
- The owner laid one track path, joined to the saved chain, at tick 290.
  The order log records a purchase of a `PlanetL` consist at tick 312.
  The owner saved and closed the client. The checkpoint has tick 332, month
  11, and two orders. CLI resume reproduced this exact digest:

  ```text
  20d928b0102abbcc0890bc4f1951fc37ff689d9c520a9b07f090df3b1b8af26d
  ```

- Native reopen: launched `rt3play` with the same version 4 checkpoint and
  order log, using `--tick-ms 600000` to leave time to inspect the saved
  state. The owner confirmed: “ok tracks are there and trains too”. This
  records the native-client reopen requested in [#254](https://github.com/diegoami/rt3engine/issues/254).
  Session 1 above records the owner's end-to-end train dispatch.
- Private artifacts: `saves/acceptance/m9-c6-2026-12-15-01/` contains the
  checkpoint and order log from the close at tick 332. The input fixture is
  `saves/b1.gms`, SHA-256
  `2a8f6e723fffcdd7cf9d82fbcc5e9f5b309918108687f8ae985093803830a27a`.
- Play feedback: “the track slope needs more work” and “2D shows all its
  limits or I do not know why it is so hard”. Grade rules and terrain feedback
  are tracked in [#142](https://github.com/diegoami/rt3engine/issues/142).

#### Continuation and final reopen

- The owner continued Session 2 in `rt3play` at normal speed. The checkpoint
  kept the same session ID and input save, and its log preserved the two
  earlier orders, including the track laid at tick 290.
- The log adds the purchase of train 2 at tick 1010 and its dispatch at
  tick 1034 to station slots 1 and 2, with five ticks of dwell. The owner
  confirmed movement in the live window: “saved, I see the train move”.
- The owner saved and the window closed normally. CLI resume read tick
  1146, month 38, and four orders. The native window then reopened the
  same pair and showed tick 1146 and four orders. The owner reported seeing
  one train after reopening. The live client supports one player train.
  The CLI reported this `state_sha256`.

  ```text
  1c871b51f443718d68494fdaa0d3e485929b8e865bef9616ab4831e1840d2662
  ```

- The final checkpoint and order log are in the private Drive folder
  `saves/acceptance/m9-c6-2026-12-15-02/`, with the same `saves/b1.gms` input
  and version 4 client as the initial part of Session 2. This records the
  complete sequence in one session for [#259](https://github.com/diegoami/rt3engine/issues/259).
