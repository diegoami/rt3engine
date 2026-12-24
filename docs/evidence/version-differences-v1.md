# Version differences register (v1, #447, #435, #436)

What the community 1.06 executable and component packs change beside the
owner-confirmed GOG 1.05 fidelity target, kept as one versioned, validated
source. **Claim level: research inventory.** No gameplay is claimed or changed;
the Rust engine reads none of this.

Baseline revisions: this repository `076f56a5`; reference `diegoami/OpenRT3`
`2c8e817e`. Executable identities are the digests of
[executable-identity-v1.md](executable-identity-v1.md): vanilla 1.05
`accb099b…`, community 1.06 `1993c46d…` (the same image in both patched roots).
The reference's executable identity is still unverified (H1 supported, not
established), so its names are external leads, never authority. The register
separates:

- **confirmed observation** — static facts read from both installed builds
  (image bytes, constants, byte ranges, data-pack records);
- **published claim** — what the community release notes/changelog or change
  comments say, paraphrased, not treated as an observation;
- **external reference interpretation** — catalogue names/labels and their
  hypotheses, leads only;
- **existing engine implementation** — this repository's Rust/evidence paths;
- **unresolved difference** — needs original execution, a private fixture, or
  further static work.

`version_sensitivity` is separate from `cause`:

| sensitivity | meaning in this register |
|---|---|
| `shared` | both builds observed behaviourally to agree (requires controlled runs on both; none are claimed here) |
| `likely_shared` | relevant static rules/data agree in both builds; no behavioural run |
| `different` | both builds' static rules or installed data differ; no behavioural run |
| `unresolved` | changed code or insufficient evidence to state even the static rule |

`behavioural_delta_confirmed` is false throughout: **a changed function is not
proof of changed behaviour, and matching addresses/bytes are not proof of
equivalence.** A behavioural delta requires controlled observations on both
builds; `different` here records a both-build static rule/artifact difference,
not an observed play outcome. Causes are `executable`, `data`,
`save_map_format`, `configuration` or `unknown`.

Producer and artifact:

```sh
python3 tools/version-register.py \
    --root vanilla-105="$RT3_HOME_105" \
    --root community-106="$RT3_HOME_106" \
    --root community-106-full="$RT3_HOME_106_FULL" \
    --out docs/evidence/version-differences-v1.json
make evidence-check   # reproduces and validates it when the three roots are set
```

Artifact: [version-differences-v1.json](version-differences-v1.json). A missing
root, an unrecognized executable digest, or a committed #446 comparison
artifact that disagrees with the images makes the result **incomplete** (exit
1), never a pass. The tool reads only derived metadata and never commits image
bytes, maps, saves or captures.

## Executable and data facts it reproduces

- **Executable diff.** 8,689 differing bytes in 866 merged ranges; the header
  is byte-identical. 235 changed `.text` ranges lie in 118 functions; 28 text
  ranges lie in no function (from #446). Community-106 and community-106-full
  hold the same executable.
- **Address join.** 76 of 478 evidence-cited addresses lie inside 47 of those
  118 changed functions; only two cited addresses (`0x412f3b`, `0x4e51f0`)
  lie in changed bytes themselves. The other 74 are in changed functions but
  not changed ranges.
- **Minimal 1.06 data is vanilla data.** Cargo, building, locomotive, map,
  configuration and language files in `community-106` are byte-for-byte those
  of `vanilla-105`; the core patch adds 4 `Data/PopTopExtraContent` files and
  the executable change. All 43 maps (40 version-9701, two 9609, one 9610) are
  identical across roots; no 9801 or 9901 map exists.
- **Full 1.06 adds components, not 1.05 rules.** It adds 10 cargo files,
  changes 30 and adds 10 `.bca` files (99 → 159 rules), 25 rules carry value 2
  at rule offset 40 (file `+0x28`), changes 19 and adds 19 locomotive sets
  (`.lco` 66 → 85, `.car` 145 → 178), adds 49 language ids, and adds 23 extra
  `Data/PopTopExtraContent` files. None of that enters the 1.05 baseline.
- **Controls checked separately.** `0x4a7c10` (speed) and `0x48abf0` (track
  price) are not in the changed-function set; their first 16 bytes match and
  maps/configuration/trees are unchanged. `0x47f910` (cargo selection) is in
  the changed set in its selection tail; the `$1,500` threshold site/constant
  reference at `0x47fa54` is identical, while 1.06 adds a branch after the
  comparison (the `$1,500` threshold is not the changed instruction).

## Register entries

| Entry | Sensitivity | Cause | Key both-build observation |
|---|---|---|---|
| `save-map-version-markers` | different | save/map format, executable | 1.05 save writer calls `0x442a40` and writes 9701/9801; 1.06 writes 9901 unconditionally; 1.05 helper scans 8 fixed names; maps unchanged |
| `industry-timing-rival-purchase` | different | executable | 1.05 month branch (disp `0x2d`) + cooldown `241,920` (`0x3b100`) at `0x4019e0`; 1.06 both become zero; single purchase call site `0x401bf9` unchanged |
| `empty-train-dispatch` | unresolved | executable, unknown | 0x408380 has 4 changed ranges, including a flag store `+0x22` changed from unconditional zero to conditional setcc; behaviour not run |
| `locomotive-effect-limit-and-lookup` | different | executable, data | limit compare at `0x4623f5`: `100` in 1.05, `129` in 1.06; `0x442a40` fixed-name scan replaced by effect helpers; minimal data identical, full locomotive catalogue changed |
| `hidden-production-recipes` | different | data, executable | 0 hidden rules in 1.05/minimal (99 rules); 25 offset-40=2 rules in full (159 rules); predicate changes from 32-bit `+0x24/+0x28` to byte `+0x24/+0x25` and active check tests `+0x28` |
| `track-removal-crash-fixes` | unresolved | executable, unknown | 12 selected track/route/train functions changed; 1.05 lacks leading input test at `0x48e140`, 1.06 adds it and helper calls; connectivity outcome not run |
| `scenario-extensions-news-status-player` | unresolved | executable, configuration, unknown | player/news/report/dialog functions changed; 0x4e51f0 cited address is itself in a changed range; shipped maps identical, no 9901 scenario |
| `control-train-speed` | likely_shared | executable | `0x4a7c10` not in changed functions, entry 16 bytes match; #446 notes changed callees `0x4ae250`, `0x518140`; reference label contradicted |
| `control-track-price` | likely_shared | executable, data | `0x48abf0` not in changed functions, entry bytes match; maps/trees/config unchanged; callee flag-only change noted |
| `control-cargo-selection` | different | executable | `0x47f910` changed range `0x47fce9..0x47fd0c`; `$1,500` site same; 1.06 adds post-comparison flag branch (custom-consist ship-at-loss claim) |
| `component-data-packs` | different | data, configuration | minimal 1.06 typed/language/map data identical to 1.05; full component packs add/change cargos, buildings, recipes, locomotives, language and resources |

The two cited addresses in changed ranges and all 76 affected addresses are
recorded with their function, differing-itself flag, catalogue label (external
lead), citing evidence files and register entry in the artifact.

## Prioritized 76-address investigation backlog

The 76 addresses are partitioned once, without duplicate or unassigned
entries, in `address_backlog.groups`. Priority is `1` (baseline/save framing
and rival decisions), `2` (data/recipes/cargo/locomotives/track), `3`
(events/companies), `4` (frame/misc).

| Priority | Group | Addresses | Functions | Behavioural question | Entry |
|---:|---|---:|---:|---|---|
| 1 | `save-map-framing` | 13 | 2 | How do saves/maps identify 9701/9801/9901 and does the fixed-name scan select the word? | `save-map-version-markers` |
| 1 | `rival-timing-dispatch` | 2 | 2 | Do removed November/cooldown gates and the cargo-wait branch alter rival purchases/empty dispatch? | `industry-timing-rival-purchase` |
| 2 | `building-city-catalogue` | 14 | 3 | Does the 1.06 production predicate/catalogue alter city growth, building load, ports/warehouses? | `hidden-production-recipes` |
| 2 | `freight-cargo-market` | 7 | 7 | Do cargo availability, station stock, `$1,500` selection and ship-at-loss branch change trade? | `control-cargo-selection` |
| 2 | `locomotive-catalogue-effects` | 3 | 3 | Does the 100→129 effect limit/lookup/catalogue change what can run or be bought? | `locomotive-effect-limit-and-lookup` |
| 2 | `production-recipes-timing` | 10 | 4 | Do hidden production flags and recipe eligibility change what buildings make? | `hidden-production-recipes` |
| 2 | `track-removal-connectivity` | 6 | 6 | Do added track-graph/train cleanup guards change remaining connectivity or only crashes? | `track-removal-crash-fixes` |
| 3 | `company-rivals-territories` | 3 | 3 | Do company setup/player metadata/track counting alter company rules? | `scenario-extensions-news-status-player` |
| 3 | `events-rules-effects` | 16 | 15 | Do event storage, effect dispatch, variable lookup, dialogs/report pages change scenario execution? | `scenario-extensions-news-status-player` |
| 4 | `engine-frame-misc` | 2 | 2 | Does the main frame/misc helper affect simulation or only presentation/tools? | `scenario-extensions-news-status-player` |

Recommended investigation order: (1) save/map markers and industry timing,
which can invalidate comparisons if misread; (2) hidden recipe flags and
locomotive effect limit, which are component/executable interactions; (3)
track removal and scenario extensions by controlled disposable fixtures; (4)
confirm the three controls and frame/UI points. Cross-links: #440 (cargo
delivery/selection), #441 (track quotes), #442 (train movement/controls), #443
(rival dispatch/timing), #444 (finance), #445 (scenario extensions).

## Validation and review procedure

`python3 tools/version-register-test.py` (part of `make research-tools-test`)
checks the committed artifact and the synthetic failure cases:

- duplicate entry ids and duplicate/missing address allocations;
- missing provenance (records, source, input, Rust path, next test);
- unsupported profile references and unrecognized/mislabeled executable
  digests;
- false equivalence or `shared` sensitivity without behavioural runs on both
  builds; `behavioural_delta_confirmed` without both-build runs; `different`
  without observations of both builds;
- parser behavior for `.bca` offset-40 flags and changed-file sets.

For review, run `make evidence-check` with the three roots set; a missing root
or drifted artifact is an explicit failure, never a pass. If reviewing a new
entry, check that (a) both builds are observed for any sensitivity claim,
(b) published claims and reference labels are separate from observations,
(c) 1.06-only features are not labelled 1.05 regressions, and (d) the address
partition still totals 76 with no duplicate.

## Recorded #448 cases

Each controlled case is recorded against an entry above and in
[version-cases-v1.md](version-cases-v1.md). No case promotes an unverified
finding.

| #448 case | Register entry | Fixture / control status | Current outcome |
|---|---|---|---|
| `F0c-industry-timing` | `industry-timing-rival-purchase` | matched 1.05 save pair before and in November/December, cooldown/cash/stations fixed; fixture missing | static rule delta complete; original run open |
| `F0c-empty-trains` | `empty-train-dispatch` | rival train route with/without station cargo, $1,500 threshold fixed; fixture missing | static branch delta complete; original run open |
| `F0c-save-map-framing` | `save-map-version-markers` | fixed-name matched/unmatched save pair; 9801/9901 parser refusal already checked in #451 | fixed-name and load behavior open |
| `F0c-locomotive-effects` | `locomotive-effect-limit-and-lookup` | actual 1.05 66/145 records checked; >100 effect fixture and component save reuse missing | static/data checks complete; run open |
| `F0c-hidden-recipes` | `hidden-production-recipes` | actual 1.05 0/99 rules checked; full 25/159 (`~4493Machinery` demand-only); controlled building/UI run missing | static/data checks complete; meaning open |
| `F0c-track-removal` | `track-removal-crash-fixes` | disposable populated track save with junction/bridge/tunnel/station/trains; fixture missing | static guards complete; connectivity/cleanup open |
| `F0c-scenario-extensions` | `scenario-extensions-news-status-player` | authored player/news/status/effect fixtures; fixtures and original runs missing | static ranges/maps complete; execution/presentation open |

## Limits and hand-off

- No original game was run. Save/map compatibility, rival behaviour, cargo
  trade, track removal and scenario extensions remain unconfirmed
  behaviourally; controlled local procedures and acceptance gaps are in
  [version-cases-v1.md](version-cases-v1.md) (#448).
- No profile selection, parser relaxation, engine gameplay change or launcher
  change is made here; #450–#458 own profile architecture.
- The external reference remains a read-only lead with no licence file; its
  function names and 0x4a7c10 label are not authority. No external code is
  copied or translated.
