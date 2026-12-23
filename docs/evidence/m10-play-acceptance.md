# Milestone 10 C9 — Go West! play record

**Since 2026-12-23 C9 rests on an [automated proof](#automated-proof-2026-12-23)**, by the
owner's decision of that day. The owner's sessions of 2026-12-17 below are the only play by a
person and the only runs on Windows; neither reached a medal, and there is no owner acceptance.

Windows play session on 2026-12-17 for [claim C9](../milestones.md) and
[#286](https://github.com/diegoami/rt3engine/issues/286). Setup followed the
[Go West! recipe](m10-windows-run.md#how-to-play-go-west-from-its-start-claims-c4-to-c7).

## Build and start

- Built `b8ef77d2724b47cef814c7dcc84a00d55ffd4fbb` from `main` with
  `cargo build --release -p rt3ctl -p rt3play`. Wall time was 13.185 s.
- Windows 11 Pro 26H2 (build `26300.10251`), Intel Core i9-13900H,
  rustc 1.99.1 (`58cf8f9c3`, `x86_64-pc-windows-msvc`).
- Initialized *Go West!* from the installation map with a 324-month
  horizon in engine session version 5 (checkpoint and order log format 1).
  The initializer reported January 1840, outcome `pending`, and
  zero orders. Initial state SHA-256 was
  `eb85e6c3787bfedc131f56370ddda1cad0811d58dd036664c6abef193436b2ff`.

## Play record

1. Opened the pair in `rt3play`. The first observed title showed February
   1840 in the 3D view at yaw 45° and pitch 30° (tick 32). The owner
   reported, “I saw the map”.
2. The clock advanced while the window was open. The title still showed
   zero orders and outcome `pending` in August 1865 (tick 9235).
3. The owner reported “ssaved built 4”. The order log records four station
   builds, in sequence, all at tick 9720. All four were clustered on the
   east side of the map. The owner saved and quit.

## First launch outcome and resume

`rt3ctl sim session resume --json` verified the closed pair at tick 9720.
It reported January 1867, `lost in January 1867`, four orders, and state
SHA-256 `fcd1830c88b9d23a70d0224fbdf132cae51c120723ab9ee134a2813b5a0a9791`.

The private Drive copy is under `rt3drive:rt3engine/saves/acceptance/m10-c9-2026-12-17-01/`.
`rclone check --one-way` reported two matching files and zero differences.

| File | SHA-256 |
| --- | --- |
| `session.json` | `f20de7348122ea530e282010a9fcd411416e6e979ac35ed3883c6fce6ef2baaf` |
| `orders.jsonl` | `a74dff9a573ebedd8f312806ba0ff0b846b36864ab83ce1544bfa3f870574aea` |
| Installation input `maps/Go West!.gmp` | `e57bfa7a6c412761f5ec09c6456afcca7387a4e4257fe8293510e6fa3acb4f70` |

## Second launch

1. Opened a fresh pair. The title showed January 1840, `pending`, and zero
   orders in 3D at tick 7.
2. The owner reported, “well but I have no way to find those towns on the
   map”. The next observed title showed July 1840, `pending`, and zero
   orders in 3D at tick 197. No refusal name was reported for this finding.
   Filed [#299](https://github.com/diegoami/rt3engine/issues/299).
3. After the window closed, `rt3ctl sim session resume --json` reported
   December 1858, `pending`, zero orders, and tick 6832. State SHA-256 was
   `2f3e3b550ab2e392ea38dfd23061553be01eaa9decc89289caa1156623600088`.

The second private Drive copy is under
`rt3drive:rt3engine/saves/acceptance/m10-c9-2026-12-17-02/`, with the same
installation map as the first launch. `rclone check --one-way` reported two
matching files and zero differences.

| File | SHA-256 |
| --- | --- |
| `session.json` | `7f033816397a1ca25ce35f8ab18df695d31e9f36e3f4fb23476493ee5e7bd729` |
| `orders.jsonl` | `0c10976be22e7afee4d374230f8429ed166acbcc272d37dd65cf9c208e73a931` |

## Automated 3D playthrough

On the Windows host above, `cargo test --release -p rt3play --test map_start_3d -- --nocapture`
passed both tests in 2.59 seconds with `RT3_HOME` set. The new playthrough
used a separate temporary pair. It selected both town locations from the
scenario records, placed the stations through 3D pixel input, saved and
reopened, and laid the 125-vertex route with `rt3ctl sim session route`.
It dispatched from the 3D client host and verified gold in January 1840,
train movement, and identical state and frame after another save and reopen
in February 1840. The resumed state SHA-256 was
`d8760fdb3754a9788b594f10c4a738766a0857ca0782df6efb38f2551aeb11ce`.

The automated run used the window host without a desktop window.

To check that the new test catches a missed stop, a temporary test change
added only the first stop. Dispatch then failed with
`Dispatch(TooFewStops { count: 1 })`. Restoring both stops restored the pass.

## Owner verdict

On 2026-12-17 the owner said, “well if the automated test works let us
continue but we are far from playability”. The hands-on C9 check remains
open. The missing town labels are tracked in #299.

The owner then deferred further hands-on acceptance until the game has an
interface comparable to the original. The interface work is tracked in
[#306](https://github.com/diegoami/rt3engine/issues/306).

## Automated proof, 2026-12-23

**Decision.** The owner, asked what should take the place of their playthrough: "Automated
proof only". Their reason: "I am not playing end to end toget a medal, that is too time
intensive". A five-minute check on Windows was offered and not chosen.

**What was run.** Commit `6a1b1277d754314811a14fb90e8e89778667a6a4`, session version 5. A
script moves the system's pointer over the real program's window, from the launcher to the
medal. It uses no key and no order of its own. The game is closed with three orders and no
medal, opened by a second process, which buys, dispatches and wins, and opened again by a
third ([how it works](ui-rehearsal-v1.md)).

| Program | Game | Checks | Orders | Medal | State SHA-256 at the end |
| --- | --- | ---: | ---: | --- | --- |
| Linux | sandbox, 1280 × 960 | 41 of 41 | 5 | gold in January 1840 | `5c4c3de33371c9369424c74c7f51e11fba75492bcae252302f2d62a943ffb169` |
| Linux | with costs, 800 × 600 | 51 of 51 | 8 | gold in August 1847 | `bcad3ac7442171ccbcc9bd5ed83606c4ae0631275cfcc67c0c96eef9662bc842` |
| `rt3play.exe`, Wine 9 | sandbox, 1280 × 960 | 41 of 41 | 5 | gold in January 1840 | `63ab53b593dc08ac12c6d113807b9da7290a55d5b5a4c07d46bc3cc139292a9e` |
| `rt3play.exe`, Wine 9 | with costs, 800 × 600 | 51 of 51 | 8 | gold in August 1847 | `7f691caacdcabefc5dc795e4f678183c9f0e3094afb24642d69f61c76d8b6053` |

The states differ between programs because the clock runs in real time and an order falls on
another tick. `rt3ctl sim session resume` replays each game to the state its window closed
with. Until the clock runs, no pixel differs from the picture the in-process test expects.

A first run of the Linux sandbox stopped when the disk was full; it was run again whole.

`rt3play.exe` has SHA-256 `92617560f4468e12be48535875208669ed417f0760f5614a065f72ae2d4450dc`.
The games, order logs, plans, pictures and logs are private, in
`rt3drive:rt3engine/saves/acceptance/m10-c9-automated-2026-12-23-01/`, whose `SHA256SUMS.txt`
has SHA-256 `699744f5e650042622ae0078399efccdf2dd2aa7237ccf09d4f5b8a642f3e5a8`.

**What it does not show.** Wine is not Windows: nothing here says that the program starts,
draws or answers well on a real Windows machine. A script does not get lost, tired or bored:
nothing here says that a person finds the game playable. The owner's last word on that is of
2026-12-17, about an earlier interface: "we are far from playability".

### Run again with stricter checks, 2026-12-23

The milestone review of v0.11.0, round 2, found that the script could pass a record without a
medal or without the last start ([#405](https://github.com/diegoami/rt3engine/issues/405)), and
that its comparison of pictures could overlook a small difference of colour
([#406](https://github.com/diegoami/rt3engine/issues/406)). The runs above had both starts and the
medal, as their table says, but the script's word alone did not show it. Now, whatever the plan
asks for, a record passes only with three processes, a medal before the last, and the same game
and medal in the last, by the window's word and by `rt3ctl`'s; and one step in one channel of one
pixel counts (`tools/journey_proof.py`, tested by `make journey-proof-test`). `windows-smoke.ps1`
holds a record to the same.

Commit `48c058dd08dddb68b5d4b8fb6403968feeb64744`, the same four games. Until the clock runs, no
pixel differs from the test's picture.

| Program | Game | Checks | Orders | Medal | State SHA-256 at the end |
| --- | --- | ---: | ---: | --- | --- |
| Linux | sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `fb655b85314407082d3ee4a80976f48910f21677beb6aa3a0074cfbc29bab3ae` |
| Linux | with costs, 800 × 600 | 53 of 53 | 8 | gold in August 1847 | `926ecf379a05e8f55aac0be8beb5f25debc9d3b316ee06f28481c634388643db` |
| `rt3play.exe`, Wine 9 | sandbox, 1280 × 960 | 43 of 43 | 5 | gold in January 1840 | `b09ba2f642ed3be7b349bc3a244feb8ed288e7a351e1b078cf5dcee4a02fa541` |
| `rt3play.exe`, Wine 9 | with costs, 800 × 600 | 53 of 53 | 8 | gold in August 1847 | `f66dffa1fae2fa939b050c79f1190be0bf3360f29345fc30876eb7f518b66924` |

`rt3play.exe` has SHA-256 `f34b11888fd911ad62d28736b00b811de1f3112ee1bef0e021e2301a3d7776e1`.
Games, order logs, plans, pictures, logs and programs are private, in
`rt3drive:rt3engine/saves/acceptance/m10-c9-automated-2026-12-23-02/`, whose `SHA256SUMS.txt` has
SHA-256 `9e058c2689ad1131f47893dba25369366991552edb76801f1f714fbcebb91283`. What the first runs do
not show, these do not show either.
