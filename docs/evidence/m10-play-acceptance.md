# Milestone 10 C9 — Go West! owner play acceptance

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
