# Version differences cases (v1, #448, #435, #434)

Controlled investigation of the seven reported 1.05/1.06 differences, using
the three isolated installations and the versioned register
[version-differences-v1.md](version-differences-v1.md) (#447). **Claim level:
research inventory.** Nothing here changes gameplay, the parser, profile
selection or the launcher.

The available authorized inputs on this machine are both executable images,
the three read-only installation roots, the committed #446 comparison
artifacts and the #451 1.05 baseline refusal run. **No original game was run,
and no private save fixtures are present.** All checks supportable from the
available inputs are completed below; every case that needs an original run or
a missing private fixture has an exact local procedure and open acceptance
criteria.

## Result counts

| Measure | Count |
|---|---:|
| Cases specified by #448 | 7 |
| Static/data checks completed from available inputs | 26 |
| Open acceptance checks (local procedures recorded) | 10 |
| Cases with open acceptance | 7 |
| Parser refusal checks read from #451 baseline | 4 (9801/9901 saves and maps) |
| Original/1.06 behavioral runs completed | 0 |
| Private fixtures available | 0 |
| Behavioural deltas confirmed | 0 |

The producer validates its output before writing it:

```sh
python3 tools/version-cases.py \
    --root vanilla-105="$RT3_HOME_105" \
    --root community-106="$RT3_HOME_106" \
    --root community-106-full="$RT3_HOME_106_FULL" \
    --out docs/evidence/version-cases-v1.json
make evidence-check   # reproduces it when all three roots are set
```

Artifact: [version-cases-v1.json](version-cases-v1.json). Missing roots,
unrecognized executable digests, missing profile-baseline refusals or invalid
case records produce an explicit incomplete result (exit 1). No image bytes,
saves or captures are written.

Profiles: vanilla 1.05 `accb099b…`; community 1.06 core and full
`1993c46d…` (same image). The core 1.06 typed data is byte-identical to 1.05;
component additions are isolated in the full root.

## The seven cases

| Case | Register entry | Completed checks | Open criteria | Result at this stage |
|---|---|---:|---:|---|
| `F0c-industry-timing` | `industry-timing-rival-purchase` | 3 | 1 | 1.05 gates 0x4019e0 with month displacement `0x2d` and cooldown `241,920`; 1.06 sets both to zero; single purchase caller unchanged |
| `F0c-empty-trains` | `empty-train-dispatch` | 3 | 1 | 0x408380 changed in 4 ranges; 1.05 zero flag store becomes conditional setcc in 1.06; cargo threshold site unchanged; effect unrun |
| `F0c-save-map-framing` | `save-map-version-markers` | 5 | 2 | 1.05 writes 9701/9801 via 0x442a40 scan of 8 fixed names; 1.06 writes 9901 unconditionally; 43 maps all 9701/legacy and unchanged; 9801/9901 refused by profile baseline; fixed-name save fixture open |
| `F0c-locomotive-effects` | `locomotive-effect-limit-and-lookup` | 5 | 1 | Limit compare 100 → 129; 0x442a40 helper repurposed; 1.05/minimal data 66 `.lco`/145 `.car` identical; full 85/178 with 19 replacements; no >100 fixture |
| `F0c-hidden-recipes` | `hidden-production-recipes` | 4 | 1 | 0 offset-40=2 rules in 1.05/minimal (99 rules); 25 in full (159 rules) across 25 files, all demand-only 0.1 machinery; predicate bytes +0x24/+0x25 and active check +0x28 differ |
| `F0c-track-removal` | `track-removal-crash-fixes` | 3 | 1 | All 12 selected track/route/train helper functions changed; 1.05 lacks leading input test at 0x48e140; restart/connectivity outcome unrun |
| `F0c-scenario-extensions` | `scenario-extensions-news-status-player` | 3 | 3 | 43 maps unchanged (no 9901); player/news/report/dialog/rules functions changed; no authored event fixture/run |

### F0c-industry-timing (#443, #444)

Completed checks: the changed month branch at `0x401bdf` and cooldown immediate
at `0x401bef` are `0x2d` / `241,920` in 1.05 and `0` / `0` in 1.06. Only one
call site to the purchase routine `0x4014b0` exists in both images
(`0x401bf9`), and `0x4014b0` is not in the changed-function list. Minimal 1.06
data is identical to 1.05, so this rule difference is executable-only.

Controls: rival-enabled scenario/seed, rival cash, station count/positions,
cooldown state, candidate industry availability/rights and calendar month
(read from the save, not host date); separate industry purchase from second
track and ordinary orders.

Open acceptance: **rival-industry-outside-november**. Create/clone matched 1.05
saves before November and in November/December with an eligible rival (cash
above $300k, two stations, no recent purchase); record hashes and month field.
Run 1.05 and 1.06 on both saves under the capture lock. Pass requires the
1.05 pre-November control not to purchase and the matched November/December
case to purchase when otherwise eligible; 1.06 is then recorded on the same
pair. Any difference must match eligibility/cooldown and exclude alternate
purchase paths before attribution. Missing: the original save pair.

### F0c-empty-trains (#443)

Completed checks: 0x408380 has four changed ranges (`0x4084ff..0x408510`,
`0x408d04`, `0x408d3f..0x408dcd`, `0x408de4..0x408deb`). In 1.05 the order
record stores zero into field `+0x22`; in 1.06 there are two conditional
setcc stores to `+0x22` instead. The ordinary `$1,500` station cargo threshold
site (`0x47fa54`, constant reference `0x5c8628`) is identical, though the
selection tail of `0x47f910` has the separate ship-at-loss change. Minimal
1.06 cargo/map data is identical.

Controls: same rival company/seed, route choices, station cargo, consist,
date and ordinary `$1,500` threshold; separate empty dispatch from route
selection and cargo loading.

Open acceptance: **empty-dispatch-controlled**. Prepare matched original saves
with one rival train, one route with no cargo and one above the `$1,500`
threshold; run 1.05 and 1.06, record empty departure/wait/selected route, then
swap route/cargo to separate route selection. Pass requires a matched
observation of both builds; otherwise unresolved. Missing: original rival
save pair.

### F0c-save-map-framing (#8, #62)

Completed checks: 1.05 `0x444dd0` calls `0x442a40` and writes 9701 or 9801
(immediate `9701`, branch adds `0x64`); the helper scans 8 fixed-name strings.
Community 1.06 replaces the call with NOPs and writes constant 9901
(`0x26ad`), and `0x442a40` is repurposed (changed range `0x442a40..0x442b9a`).
All 43 shipped maps are 40 version-9701, two 9609 and one 9610; no 9801/9901
map exists; #449 records all shipped maps byte-identical across roots. The
#451 profile baseline records `rt3ctl save inspect` and `sim inspect` refusing
synthetic 9801 and 9901 files (exit 1, named unsupported versions). PE headers
are equal across the images; only SHA-256 separates them, so a header or map
word never establishes the executable build.

Open acceptance: **fixed-name-save-word-and-load** and
**map-framing-without-header-inference**. On an isolated 1.05 copy, create a
matched save pair (one active train matching a fixed name from the private
1.05 image, one with no match), record the first 4 bytes and SHA-256, reopen
both in 1.05; do the same on 1.06 and record first 4 bytes and load outcomes
for 9701/9801/9901 copies. Leave the parser rejecting unsupported 9801/9901
formats. Missing: original fixed-name save pair and 1.06 generated saves; no
map edit is required for refusal, and any original 9901/9801 map is optional.

### F0c-locomotive-effects (#440, #442)

Completed checks: `0x4623f5` compares against 100 in vanilla and 129 in
community (16-bit vs 32-bit immediate compare). The 1.05 `0x442a40` fixed-name
save helper is replaced in community by effect-id helpers with bounds
`0xf1`, `0x160`, `0x1c9`, `0x1db` (changed range `0x442a40..0x442b9a`).
Actual 1.05 and minimal-1.06 data have identical 66 `.lco` and 145 `.car`
records; full has 85 `.lco` and 178 `.car`, with 19 `.lco` and 19 `.car`
removed, 38 `.lco` and 52 `.car` added, including 19 case/name replacements.
Case-sensitive filename-sorted order differs at 63 positions (metadata only;
the engine's own lookup key is not yet proven). All 99 actual 1.05 building
rules have offset-40 flag 0; full has 25 rules with value 2.

Controls: same map/year/on-sale permissions; separate the executable's
100/129 effect-slot handling from installed `.lco` component records; keep
hidden production flags for the recipe case; test the minimal 1.06 root before
installing full components.

Open acceptance: **loco-effect-limit-and-order**. Read the actual 1.05
catalogue, then exercise a disposable full/custom fixture with 101–129
locomotive effect entries and record which survive; load a 1.05 save before
and after replacing locomotive components in a disposable root and record type
changes/list rows/continue behavior. Pass only when both the effect-limit and
save-disruption observations are recorded against matched controls. Missing:
catalogue >100 fixture, original 1.06 full run and reusable 1.05 save.

### F0c-hidden-recipes (#440, #393)

Completed checks: parsing every `.bca` shows 0 rules with offset-40 value 2 in
1.05 and minimal 1.06 (99 rules each), versus 25 such rules across 25 files in
full (159 rules). All 25 are demand-only `{Demand Only}` rules taking 0.1 load
of `~4493Machinery` per year. Full changes 30 `.bca` files and adds 10; 29
changed files have new rules. Vanilla rule predicate `0x412560` reads 32-bit
flags at `+0x24`/`+0x28`; community reads bytes at `+0x24`/`+0x25` and the
active-record check at `0x40fb70` tests `+0x28` (changed range
`0x40fb92..0x40fb9f`).

Controls: same building/year/inputs/stock; compare 1.05 vanilla data with
minimal and full 1.06; use a disposable synthetic `.bca` differing only at
offset 40 (0 vs 2); separate UI visibility from demand and production; keep
1.06-only data out of the 1.05 baseline.

Open acceptance: **hidden-recipe-behaviour**. Pick a full-only building with
offset 40=2 and a matched vanilla building, record menu/status visibility,
monthly demand and output over two months at fixed inputs/prices/year on 1.05,
minimal 1.06, full 1.06 and the synthetic pair. Pass requires recording the
concrete visibility/demand/output effect of value 2; otherwise open. Missing:
original run and UI/menu observation (no save fixture).

### F0c-track-removal (#142, #353, #425)

Completed checks: all 12 selected track/route/train helper functions in the
#446 diff have changed ranges (`0x48e140`, `0x48e160`, `0x48e180`, `0x48e1a0`,
`0x494fb0`, `0x4950f0`, `0x4a45f0`, `0x4a4ce0`, `0x4a5280`, `0x4a5fc0`,
`0x4ae250`, `0x4b2580`). Vanilla `0x48e140` begins without an input test and
reads field `0x206`; community begins with a test and early return; community
adds a helper call at `0x494fcb`; train-stop and resolve-clash ranges differ.
Maps are unchanged across roots.

Controls: one disposable populated track save with junction, bridge/tunnel/
ramp, station and trains both near/far; identical coordinates and removal
sequence on both builds; record crash/survival, remaining pieces/components,
station connectivity, train stops/cargo and ledger cost/loss.

Open acceptance: **track-removal-connectivity**. Copy a populated track save
(fixture such as `b1.gms` or an owner save; none currently on this machine) to
`review-tmp/`, inspect and hash it. Remove the same piece, stretch and whole
line on 1.05 and 1.06; include a bridge/tunnel/ramp, a station-adjacent piece,
a cut train route and a track-limit map. Publish derived connectivity/cargo/
ledger/crash differences and compare with the Rust take-down check on the same
fixture. Missing: private populated track save and original execution.

### F0c-scenario-extensions (#445)

Completed checks: all 43 shipped maps are unchanged and only 9701/legacy;
none is 9801/9901. Player setup (`0x437220`, `0x476140`), news (`0x473ce0`),
report/dialog (`0x4e51f0`, `0x4c98a0`, `0x4d8d50`, `0x4d8ea0`) and newspaper
(`0x4f2ea0`) functions have changed ranges; the cited address `0x4e51f0`
itself lies inside a changed byte range. Minimal 1.06 language/data equals
1.05; full adds 49 language ids and component data only. The published claims
(newspaper overrides, six status pages, player metadata, extended effects/
weather/economy) are recorded as claims, not observations.

Controls: one authored disposable fixture per extension, same map/date/seed
and starting state on 1.05/1.06; separate event execution (conditions,
effects, variables, ledger/objective) from presentation (news, report pages,
dialogs, player metadata); record displayed fields, saved fields and state
side effects separately.

Open acceptance: **player-metadata-extension** (name/portrait/description at
start, in-game, save reload), **report-and-newspaper-overrides** (tertiary
headline/name/price/date, status pages 2–6, queued history, event order), and
**extended-effects-weather-economy** (variables/operators, temporary duration,
economy/weather values, condition/effect timing). Each remains open until both
builds are run and the fields recorded; unsupported or unrun effects stay
named, never counted as passed. Missing: authored disposable scenario/event
fixture and original execution for both builds.

## Controls and cross-links

- **Train speed (`0x4a7c10`)**: not in changed functions; first 16 bytes match
  across images; existing 1.05 evidence reads the pull/age formula and #446
  notes changed callees `0x4ae250`/`0x518140`, so treat as `likely_shared`, not
  proven equivalence. External reference label `Cargo_DeliveryPayment` is
  contradicted by 1.05 evidence. Cross-link #442.
- **Track price (`0x48abf0`)**: not in changed functions; first 16 bytes and
  shipped maps/trees/configuration unchanged; callee `0x518140` changed flags
  only per #446; treat as `likely_shared`. Cross-link #441.
- **Cargo selection (`0x47f910`)**: changed range `0x47fce9..0x47fd0c`; the
  `$1,500` comparison site at `0x47fa54` is identical, but the selection tail
  and an added post-comparison flag branch differ (ship-at-loss for custom
  consists claim). Behavioural scope is unresolved. Cross-link #440 and #442.

## Unresolved questions

1. What exact fixed-name condition produces 9801 in 1.05, and does 1.06 load
   9701/9801/9901 saves? Does any 9801/9901 map exist from 1.06?
2. What is the game-time length of `0x3b100` clock units, and are there
   alternate AI industry purchase paths in original play?
3. What do order fields `+0x22`/`+0x23` mean in 1.05/1.06, and when does the
   cargo-wait branch prevent empty dispatch vs merely alter route selection?
4. Which catalogue key (filename, internal ID or display name) sets locomotive
   lookup order, do the 19 replacement records change stats, and what happens
   with 101–129 effect entries?
5. What is the observable meaning of hidden production offset 40=2 (UI hide,
   demand, production or upgrade eligibility)?
6. Do the track/route/train guard changes alter cleanup/connectivity or only
   prevent 1.05 crashes?
7. Which scenario extensions affect simulation vs presentation only, and do
   any shipped maps use the new fields?
8. Does the changed cargo-selection tail affect ordinary default consists, or
   only custom-consist ship-at-loss/game variants?

## Proposed priorities for #455 (apply verified 1.06 differences)

1. **Do not apply any 1.06 gameplay difference before the profile and baseline
   contracts are in place (#451/#452/#454).** The default remains vanilla 1.05
   with its frozen baseline; profile data must be selected explicitly and
   saves/markers kept separate from executable identity.
2. **Cheap executable-rule items with strong static evidence, behind an
   explicit 1.06 profile only:** rival industry timing (after the matched
   pre-November/November run) and hidden production flags (only with the full
   component data; define value 2 semantics first).
3. **Validate before changing cargo/train economics:** empty dispatch and
   cargo-selection ship-at-loss branch need controlled runs; they interact
   with #440/#442/#443. Keep the `$1,500` control fixed and do not extrapolate
   from changed code.
4. **Low priority for shipped 1.06 unless custom sets are supported:**
   locomotive 100→129 effect limit (full has 85 `.lco` records, below 100), and
   save-marker/9801/9901 handling belongs to the format/profile contract (#454)
   rather than shared gameplay; preserve parser refusal of unverified formats.
5. **Track-removal guards are likely crash fixes, not new rules.** Confirm on a
   disposable fixture before porting any cleanup/connectivity behavior; do not
   adopt a guard as a gameplay change without a differing observation.
6. **Scenario extensions last:** apply only after #445/#454 fixtures establish
   player metadata, newspaper/report and extended-effect semantics; keep them
   profile/version gated and never treat 1.06-only support as a 1.05
   regression.
7. **Controls stay regression checks:** train speed and track price should be
   reverified on the same fixture before any 1.06 claim; if they differ,
   attribute to changed callees/data rather than the matching functions.

## Validation

`python3 tools/version-cases-test.py` (in `make research-tools-test`) validates
the committed artifact and synthetic failures: duplicate/missing cases,
unsupported or mislabeled profiles, missing register links/provenance,
open criteria marked passed without both-build runs, run-level equivalence
wording without runs, summary count drift and absence of the control checks.
`make evidence-check` regenerates and compares the artifact when the three
roots are present; missing roots are explicit skips, never passes.
