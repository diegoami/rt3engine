# Evidence

Every format/mechanics claim in this repository needs a retained artifact
here that re-derives it from `RT3_HOME`. Artifacts are **small, derived
metadata only** (JSON summaries, counts, renders we made) — never original
bytes, sprites, maps, saves or sounds.

## Regeneration

```sh
export RT3_HOME="/mnt/c/Program Files/GOG Galaxy/Games/Railroad Tycoon 3"
make evidence-check   # verify committed artifacts against the installation
make evidence-regen   # regenerate after an intentional change; audit the diff
```

Checks self-skip without `RT3_HOME` (CI).

## Artifacts

| Artifact | Claim | Producer |
| --- | --- | --- |
| `install-inventory-v1.json` | Aggregate installation inventory: 1,175 files, ~2.02 GB; per-top-level-entry and per-extension counts/sizes of what the game ships (metadata only). The user's saves, screenshots and logs, and this project's own programs beside the game, are left out of it ([#460](https://github.com/diegoami/rt3engine/issues/460)): `rt3ctl inventory --excluded` lists them, and the artifact names none. Two rows are the installer's own records of where and when it ran — the shortcut and `unins000.dat` — and differ for an installation at another path (#463) | `rt3ctl inventory --json` |
| `install-comparison-v1.json` | Three installations side by side — vanilla-105, community-106, community-106-full: files by class, each executable's digest and header fields, the numeric version resource, and every pairwise difference as path, size and digest (metadata only); optional `RT3_HOME_105`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `python3 tools/install-audit.py --root …`, as `tools/evidence.sh` runs it |
| `community-106-exe-diff-v1.json` | Where the community 1.06 executable differs from the vanilla one: 8,689 bytes in 866 ranges, each by address, with both digests and header fields; the header is equal (metadata only); optional `RT3_HOME_105`, `RT3_HOME_106` | `python3 tools/exe-diff.py`, as `tools/evidence.sh` runs it |
| `address-survey-v1.json` | The addresses our evidence cites against the external reference's function catalogue: 60 files, 478 addresses, 352 of 368 aligned ones are entries; the manifest, the rules and every address (the catalogue's names are leads); optional `OPENRT3_REFERENCE` | `python3 tools/address-survey.py`, as `tools/evidence.sh` runs it |
| `community-106-exe-functions-v1.json` | Which 118 functions of the vanilla image hold the 235 changed code ranges, and the 28 ranges no function holds | `tools/exe-diff.py --contains`, after `tools/ghidra/Contains.java` on a private copy |
| `function-entries-v1.json` | 5,506 of the reference's 5,509 function entries are function starts in our vanilla image | `tools/address-survey.py --function-list`, after `tools/ghidra/Functions.java` |
| `community-106-cited-patch-v1.json` | The 76 cited addresses that lie in functions the community patch changes | `tools/address-survey.py --patched` |
| `profile-baseline-105-v1.json` | The 1.05 behaviour every profile change is held against (#451): maps and versions admitted, catalogue counts, two games with orders at three month ends, resume, replay and a game kept by v0.11.0; three save-backed cases are held by other checks, named in the record ([record](profile-baseline-105-v1.md)) | `tools/profile-baseline.py`; `make baseline-check`; `--begun-by <older rt3ctl>` shows that kept games play on as they were |
| `original-baseline-105-v1.json` | What two runs of the original 1.05 from one save differ in by themselves (#437), over two month boundaries: the money alike to the last bit, the buildings and the freight grid not ([page](original-baseline-v1.md)); metadata only; optional `RT3_CONTROL_SAVE_105` and `RT3_BASELINE_RUNS`, the runs' private saves | `python3 tools/oracle/baseline.py`, after `tools/oracle/replay_save.py` twice |
| `town-change-v1.md` | How towns gain and lose buildings by the month and the year in the original (#494), read from the program and held against longer runs, and the engine's step beside them; needs `RT3_BASELINE_RUNS` | `cargo run --release -p engine --example town_change_against_saves -- "$RT3_HOME" [--engine] <run>... [--density <save>...]` |
| `rivals-building-v1.md`, `town-change-v1.md` | Three more readings held against saves (#494, #523): the ground a building keeps and the places a founder has (`--founder`), the towns' sizes over a year's beginning and what trains count for a town, and how many trains the other companies have over 32 games; each needs `RT3_HOME` | `building_ground_against_saves` and `town_turn_against_saves` (examples of `engine`), `rivals_spread` (of `rt3ctl`) |
| `town-change-observed-105-v1.json` | How often buildings came and went in eleven runs of the original, 1.05 (#494) ([record](town-change-observed-v1.md)); optional `RT3_TOWN_RUNS` | `python3 tools/town-change.py` |
| `town-change-long-runs-105-v1.txt` | The output of `town_change_against_saves` on those runs, with the SHA-256 of every save, as Track C made it at `0cece03`; kept as it was, no command here makes it again | see `town-change-observed-v1.md` |
| `cargo-trip-105-v1.json` | One train's cargo in the original 1.05, from its purchase to the month after its delivery, held against rules declared before (#440) ([record](cargo-trip-v1.md)); optional `RT3_TRIP_RUNS` | `python3 tools/cargo-trip.py` |
| `fidelity-first-difference-105-v1.json` | The engine beside three runs of the original from one save, over two month boundaries (#438): the first difference is at the start, the idle company's money agrees ([record](fidelity-first-difference-v1.md)); optional `RT3_CONTROL_SAVE_105`, `RT3_BASELINE_RUNS` | `python3 tools/fidelity-compare.py` |
| `clock-and-order-105-v1.json` | When the original does what: its clock, its order at a month's turn and its draws, watched in four runs, and the engine beside them (#439) ([record](clock-and-order-v1.md)); optional `RT3_ORDER_RUNS`, `RT3_CONTROL_SAVE_105`, `RT3_TRACK_SAVE` | `python3 tools/clock-compare.py` |
| `fidelity-scoreboard-v1.json` | What of the original's simulation is built and what of it is proven (#436): implementation apart from evidence, and what was compared on the same input ([page](fidelity-scoreboard-v1.md)) | edited by hand; `python3 tools/fidelity-scoreboard.py --check` |
| `profile-resolver-v1.md` | How a root is recognised as one of the three profiles (#452): the recorded counts and digests of each, by part, and what the check was shown to catch; optional `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `cargo test -p rt3-kit --test profile`; `cargo run -p rt3-kit --example resolve_profile` |
| `profile-catalogues-v1.md`, `profile-catalogues-v1.json` | What each profile's catalogue holds, where 1.05 was assumed, the order the original takes resources in, and what each map offers (#453); needs `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `cargo run --release -p rt3-kit --example profile_catalogues`; `cargo test -p rt3-kit --test catalogue`; `cargo test -p engine --test catalogues` |
| `save-formats-v1.md` | Which versions of maps and saves are read, by which rules and how far, and what 1.06 writes differently (#454); private saves | `cargo test -p rt3-kit --test formats`; `cargo test -p rt3ctl --test save_formats` |
| `original-railway-files-v1.md` | The original's own saves of version 9901 and 9801 with a small railway, its editor's 9901 map, and how they are made (#454); the files are private | `python3 tools/oracle/play_stage.py` with `tools/oracle/stages/`; `python3 tools/oracle-stages-test.py` |
| `session-identity-v1.md` | How a kept game carries its profile and data, and in which order one is refused (#456); optional `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL`, `RT3_TRACK_SAVE` | `cargo test -p rt3ctl --test session_identity` |
| `profile-commands-v1.md` | Which `rt3ctl` command does what under each `--profile`, and that a run without it prints what it printed (#457); optional `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `cargo test -p rt3ctl --test profile_option --test observe --test session_identity` |
| `play-profiles-v1.md` | How the play window chooses a profile, what it keeps apart, what of the full patch it draws, and what a person still has to try (#458); optional `RT3_HOME`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `cargo test -p rt3play --test profiles --test launcher` |
| `profile-qualification-v1.md` | What is tested of the three profiles side by side, by which test, and what is not (#459) | `python3 tools/profile-matrix.py`, `--installed` for the cells of the real installations |
| `profile-isolation-v1.json` | The 1.05 baseline before and after games of each 1.06 profile, with every file of the installations hashed (#459) ([record](profile-qualification-v1.md)); needs the three roots, about two minutes | `python3 tools/profile-isolation.py` |
| `controlled-save-inventory-106-v1.json`, `controlled-save-inventory-106-full-v1.json` | The two version-9901 starts, listed (#454); optional `RT3_CONTROL_SAVE_106`, `RT3_CONTROL_SAVE_106_FULL` | `rt3ctl save inspect --path <save> --json` |
| `open-time-v1.md` | How long a kept game of over 1,000 orders takes to open and an order to keep, before and after #391, and what the time goes on; needs `RT3_HOME` | `cargo run --release -p rt3play --example play_scenarios -- Germantown --seed 7,8,9 --save <dir>`; `cargo run --release -p rt3ctl --example open_time -- <checkpoint> <log> [--parts]` |
| `ui-roster-v1.md` | Finding and sorting trains in the window's list (#485): what can be chosen, what each figure is exactly, what is left out and why | `cargo test -p client-core roster`; `cargo test -p rt3play --test window_roster` |
| `version-differences-v1.json` | Version differences register (#447): 11 topic entries with separated observation/claim/reference/engine/unresolved records, sensitivity vs cause, the both-build data-pack facts, static checks and a prioritized partition of the 76 affected addresses; optional `RT3_HOME_105`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `python3 tools/version-register.py`, as `tools/evidence.sh` runs it |
| `rules-106-v1.md` | What 1.06 does differently, read in both programs (#455, step 1): all 118 changed functions placed, seven changed rules with their boundary tests and the runs that could refute them; read, not run; it also says which of the rules the engine has | read by hand with Ghidra 12.2 and `objdump`; see *How it was read* there |
| `rival-industry-v1.md` | How a rival buys industry in 1.05, read from the program, with the tests at its boundaries and the run that could refute it (#455, rule E); static, nothing of it is built | read by hand with Ghidra 12.2 |
| `event-case-105-106-v1.json` | Two event rules that 1.06 changes (C and G), played in both programs from one authored save and held against rows declared before (#455) ([record](event-case-v1.md)); optional `RT3_EVENT_RUNS` | `python3 tools/event-case.py` |
| `event-property-105-v1.json`, `event-everything-105-v1.json` | What an earthquake, a confiscation and a destruction by event change in the original, each month's turn before and after, two runs (#585, #588, #575) ([record](event-property-v1.md)); private saves, not on Drive yet | `python3 tools/event-property.py` |
| `events-in-saves-105-v1.json` | What 61 saves know of their scenario's events: which are done, how often each was looked at, the sums they left (#605) ([record](events-in-saves-v1.md)); optional `RT3_RIVALS_RUNS` with `RT3_TRIP_RUNS` | `python3 tools/events-in-saves.py` |
| `short-starts-v1.md`, `rivals-express-v1.md`, `water-track-played-v1.md` | Short runs of the original, written down without an artifact: a sandbox's file, a save without a company, a medal's minute, an old save opened by 1.06 (#603, #605); what rivals earn from passengers and mail on one railway, there and here (#538); laying track over rivers and lakes, with prices and words (#613). The saves are private, not on Drive yet | played by `tools/oracle/play_stage.py`; `express_of_rivals` for the second |
| `new-game-openings-v1.md` | A new game of the original is drawn from one number, 100 to 5,000; from it the sizes of all towns follow (#616). No artifact: the saves are private | `cargo run --release -p rt3ctl --example opening_number -- MAP SAVE` |
| `station-sizes-v1.md` | The three sizes of station: price, reach, what the original gives a town, and what the script wins with them. No artifact | `cargo test --release -p rt3ctl --test station_sizes` |
| `named-maps-v1.md` | What the original corrects of its own maps, and whom a medal goes to (#604, #529). No artifact | `cargo test --release -p rt3ctl --test named_maps` |
| `service-buildings-v1.md` | Service towers and maintenance sheds: what trains take there, where they may stand, and the stops of a year held against the original's books. No artifact: the saves are private | `cargo test --release -p rt3ctl --test services_start` |
| `income-of-a-line-v1.md` | What a line and an industry earn in the original, and what the same line earns in the engine: lines between towns, a line from farms to their buyer, industry that is bought. No artifact: the saves are private | `cargo test --release -p rt3ctl --test towers_and_travellers`; `cargo run --release -p rt3ctl --example line_income` |
| `bot-trains-v1.md`, `bot-trains-v1-seeds-51-58.tsv`, `bot-trains-v1-seeds-51-58-without.tsv` | What the scripted player's trains bring by the engine's own account, the two rules that came of it, and the 256 pairs of games that they were last judged by | `rt3ctl experiment batch --all --seed 51,…,58 --controller objective`, with the programs the page names |
| `fair-play-v1.md` | Everything the bot asks of a game, and what a person sees of it in this window and in the original (#556) | `cargo test --release -p rt3ctl --test fair_play` fails when the bot asks for something that has no row |
| `bot-blinkers-v1.md`, `bot-rules-again-v1.md`, `bot-trials/` | What the bot's wins owe to what no person sees, the bot that knows no more, its rules measured again, and every trial game by game | `rt3ctl experiment batch --all --seed 7,8,9,10 --controller objective`, with the programs the pages name |
| `bot-date-v1.md` | The year the bot plays to where the best medal names none, and money put by for a goal used while there is time (#554). No artifact: the games are on the Drive | `cargo test --release -p rt3ctl --test goal_dates` |
| `picture-differences-v1.md` | The 3D picture beside the original's at twelve places, and what differs, the worst first (#677). No artifact: the pictures are private | `cargo run --release -p rt3play --example look` takes ours |
| `ground-picture-v1.md` | The painted ground at the end of every map, and how it is lit and drawn with its water | `cargo test --release -p rt3-kit ground`; `cargo test --release -p raster3d --test ground` |
| `woods-v1.md` | Which tree the original plants where, by kind and age, and how it is drawn | `cargo test --release -p rt3-kit woods` |
| `cargo-map-v1.md` | The map of a cargo: price by colour, loads, makers and takers, by the original's own scale (#684) | `cargo test --release -p rt3play --test window_cargomap`; `cargo test --release -p engine --test express` |
| `gpu3d-v1.md` | The 3D view on the graphics card (decision 0010): camera, what is drawn, checks, times; worn earth measured in a save of the original, smoke by its own list (`Data/Other/emitters.dat`) | `cargo test --release -p gpu3d`; `cargo test --release -p rt3play --test window_on_card`; both skip aloud without a card or Mesa's software |
| `daylight-v1.md` | The light, the sun and the sky by the time a game has run, measured month by month over two years of the running original 1.05 (#677) | looked at by hand; the pictures are private; ours: `cargo test --release -p gpu3d daylight` |
| `city-bonus-v1.md` | What cities offer to the first railroad that connects them (`city_bonus` 1, #717), read in the program and held against saves and a run of the original 1.05 | `cargo test --release -p engine city_bonus`; the saves are private |
| `weather-v1.md` | When it storms, how strongly and whom it slows (`weather` 1, #442), read in the program and held against 1,647 saves | `cargo test --release -p engine weather`; the saves are private |
| `seven-maps-v1.md` | The seven maps that the start screen did not offer: what keeps each away, and how three of them were tried by mouse (#374) | `cargo test --release -p rt3play --test window_more_maps` |
| `bot-rights-v1.md` | What a map offers for a line, taken up by the bot (version 6): three forms that missed their conditions and the one that held (#554) | the page names the commits, the lists and the tables |
| `bot-bonus-v1.md` | The bot under the new rules, and version 7, which takes a city's bonus off a line's cost: its condition was missed, so it is not in (#554) | the page names the commits, the lists and the tables |
| `bot-renewal-v1.md` | Renewing locomotives, dining cars and cabooses for the bot: thoughts in writing, nothing tried | the page names the commits, the lists and the tables |
| `bot-first-line-v1.md` | What it would cost the bot to have a train in its first year: counted from games that were played, nothing tried | the page names the commits, the lists and the tables |
| `bot-look-v1.md` | Version 9 of the bot looks round again each quarter while it has no train: its condition, written before its games; built, not judged (#554) | `tools/bot-versions.sh` and `tools/bot-judge.py`, with what the page names |
| `bot-stations-v1.md` | Version 10 of the bot takes the stations of a line back with it: its condition, written before its games, and 136 pairs judged by it (2026-12-29) | `tools/bot-versions.sh` and `tools/bot-judge.py`, with what the page names |
| `bot-branch-v1.md` | Version 11 of the bot leaves its own track where that is cheaper than a second line beside it: its condition, two rounds of 136 pairs, the first missed and the second held (2026-12-30) | `tools/bot-versions.sh` and `tools/bot-judge.py`, with what the page names |
| `bot-works-v1.md` | What industries bring the bot's railway, counted over all maps before anything was built for it (2026-12-30) | the counting examples that the page names |
| `bot-stops-v1.md` | Version 12 of the bot, stations at industry by its own track: its condition, written before its games, and 136 pairs judged by it: it holds, narrowly | as its condition says |
| `bot-yield-v1.md` | What industry gives a train, version 13 of the bot that reckons with it (missed) and version 14 that also reckons that a load gains half from the second year on (holds, in use): conditions written before their games, 136 pairs each (#554) | `tools/bot-versions.sh` and `tools/bot-judge.py`, with the lists in `bot-trials/`; `works_yield` and `price_gap` in `crates/rt3ctl/examples/` |
| `bot-mirrored-v1.md` | The bot in a mirrored game: its condition and its games (2026-12-28) | the page names the commits, the lists and the tables |
| `bot-houses-v1.md` | The bot takes houses down for a line: its condition and its games (2026-12-28) | the page names the commits, the lists and the tables |
| `mirror-ten-years-v1.md` | Our bot plays ten years of the original 1.05 by itself, through saves and orders: what stands there, and what one month of ours foretells (#737) | the page names the commands; saves are private |
| `bot-wire-v1.md` | The bot's version 8 hangs a wire where electric locomotives are worth it: when, how it was judged, and what 158 pairs of games showed (#554) | `tools/bot-versions.sh` with the two commits and the list that the page names |
| `first-line-v1.md` | What a new player's first line brings in three years, by the size of its stations, against a factory and against doing nothing, on the maps of the start screen; measured in this engine | the page names it; the runs are private |
| `campaign-v1.md` | The original's campaign as it was seen running, and the page that has it here: 16 maps in four rooms, three levels, medals and black ribbons (#529) | `cargo test --release -p rt3play --test launcher` |
| `bot-against-lab-v1.md` | How our claims for the bot are tested in the original and in OpenRT3_Lab, written before any game of it was played, and where each claim was checked so far (#737) | the page names the commands |
| `ledger-v1.md` | The ledger's pages of balance, shares, industry, cargo and players, from the books that the engine keeps; what of the original's is not in them (#653) | `cargo test --release -p rt3play --test window_express` |
| `overviews-v1.md` | Grade, traffic, holdings and profit as views of the map: formulas and colours read in the program of 1.05 (not looked at in the running game) | `cargo test --release -p rt3play` |
| `hotels-v1.md` | Hotels, taverns, restaurants and post offices: price, upkeep, who leaves how much and how far they reach, read in the program and held against the running original 1.05 in *Germantown* (#399) | `cargo test --release -p engine`; the save is private |
| `sound-v1.md` | The original's music: which piece when, how loud, how it fades; held against recordings of the running original, 2026-12-28 (#731) | `cargo test -p sound`; `cargo test -p rt3play --lib sounds`; the recordings are private |
| `camera-motion-v1.md` | How the original turns, raises and zooms its camera, measured, and how the window follows it | by hand: the page names its measurements; `cargo test -p rt3play --test window_camera` |
| `caboose-v1.md` | The two cars that carry nothing: what the caboose and the dining car do, whose place they take and when they are put on, read in the program and seen in the running original 1.05 (#440) | `cargo test --release -p engine --test pull --test express --test standing`; `cargo test --release -p rt3play --test window_express` |
| `electric-track-v1.md` | Electric track, laid new or put over old: its date, prices, upkeep and who uses it, read in the program and seen in the running original 1.05 (#427) | `cargo test --release -p engine --test structures`; the save is private |
| `manual-against-engine-v1.md` | What the original's manual offers and this engine has not, chapter by chapter, with its weight for a player: the list to work from | read by hand |
| `map-names-v1.md` | The names of rivers, seas and mountains on a map: where the `.gmp` has them, and how the window writes them (#677) | `cargo test -p rt3-kit --lib labels`; `cargo test -p rt3play --lib landmarks` |
| `town-stars-v1.md` | What the stars under a town's name count in the original 1.05, and how they are cut (#677) | looked at by hand; the save and the pictures are private; ours: `cargo test --release -p rt3play --test window_on_card` with `RT3_HOME` |
| `original-lists-v1.md` | What the lists of trains, stations, companies and cargoes show in the running original 1.05, part by part, with the words of the pointer (#693) | looked at by hand in Britain, January and February 1851; the pictures are private |
| `original-buttons-v1.md` | How the original draws its buttons, their states and letters, and which of ours have no counterpart there | `cargo test --release -p rt3play`; the pictures are private |
| `window-looked-at-v1.md` | Every state of the window looked at as a picture, by game and size: what was found, what is known and left, what was not looked at (2026-12-30) | `cargo run --release -p rt3play --example window`; the pictures are private |
| [`../windows-play.md`](../windows-play.md) | One command that plays *Go West!* in the real window on Windows with the system's pointer, at three sizes, and where it has run | `tools/windows-play.ps1`; the pictures are private |
| `same-on-every-machine-v1.md` | Why a recording parted on Windows: the platform's sines in their last digit; the engine's own angles and powers, exactly rounded (`angles` 1, #757) | `cargo test --release -p engine --test same_everywhere` |
| `scenario-starts-v1.md`, `.tsv` | How each of the 41 scenarios starts with costs: date, cash, level, goals, medals and the year of the loss; eight held against saves of the original | `cargo test --release -p rt3play --test other_scenarios` |
| `goals-in-full-v1.md` | What the 41 maps ask for and how they are lost, beside the year without a medal: six were told too shortly, eight are lost without a company (#754) | `cargo test -p rt3ctl --test goal_in_full` with `RT3_HOME`; read from the maps' events, one seen in the original |
| `famous-trains-v1.md` | When a train becomes famous in the original, and here (`trains` 11) | `cargo test -p rt3ctl --test state_of_saves`, `cargo test -p rt3play --test window_new`; read from 405 saves, as the page says |
| `send-a-train-v1.md` | A running train sent to another of its stops at once, measured in the original | `cargo test -p engine --test train_priority` |
| `found-a-company-v1.md` | Founding one's company: what may be put in, and what comes of it | `cargo test -p rt3ctl --test founding` |
| `without-a-company-v1.md` | Who has lost their company plays on (`money` 6) | `cargo test -p engine --test mergers`, `cargo test -p engine --test chair` |
| `start-of-a-game-v1.md` | The start year of a scenario, and how the original starts a sandbox (`sandbox` 1) | `cargo test -p rt3ctl --test start_of_a_game` |
| `new-things-v1.md` | Windows for new locomotives, the first industry of its kind, and other recipes | `cargo test -p rt3play --test window_new` |
| `ledger-at-new-year-v1.md` | The ledger as a year ends | `cargo test -p rt3play --test window_new` |
| `finding-and-views-v1.md` | Finding a town by its letters, and ten kept views | `cargo test -p rt3play --test window_find` |
| `stock-market-v1.md` | The stock market as the original shows it | `cargo test -p rt3play --test window_exchange` |
| `newspaper-v1.md` | The newspaper on the original's sheet | `cargo test -p rt3play --test window_news` |
| `portraits-v1.md` | The portraits of the original's 41 characters | `cargo test -p rt3play --test window_exchange` |
| `speed-record-window-v1.md` | The window of a famous train, and its star | `cargo test -p rt3play --test window_new` |
| `founding-window-v1.md` | The window in which one's company is founded | `cargo test -p rt3play --test window_founding` |
| `green-arrow-v1.md` | The arrows beside a train's stops | `cargo test -p rt3play --test window_new` |
| `alone-page-v1.md` | The page of a player without a company | `cargo test -p rt3play --test window_founding` |
| `together-v1.md` | Playing together with the bot: what it offers, and that its first choices are its own game (#776) | `cargo run --release -p rt3ctl --example along`, as the page names it; `cargo test -p rt3ctl --test fair_play` |
| `plan-of-the-month-design-v1.md` | How a player meets the bot in the window (#776) | `cargo test --release -p rt3play --test window_plan` |
| `together-first-sight-v1.md` | Playing together as somebody new to it: what was not clear, what was mended, what is left (#776) | read from the pictures; the mended things by `cargo test --release -p rt3play --test window_plan` |
| `town-names-v1.md` | The names of the maps' towns, letter by letter, and what the lost letter changed (#780) | `cargo test --release -p rt3ctl --test town_names` |
| `start-screen-year-and-sandbox-v1.md` | The year and the sandbox on the start screen | `cargo test -p rt3play --test window_sandbox` |
| `gaps-against-openrt3-v1.md` | What rt3engine lacked against the original, in the order of weight, 2026-12-31 (#764) | two programs side by side, by hand; pictures on the private Drive |
| `claims-tried-v1.md` | The claims C1, C2, C4 to C7 and C12 of `v0.12.0`, tried by one who built parts of them, to find what is wrong before a reviewer does (2026-12-30) | what the page names for each claim |
| `bot-claims-check-v1.md` | How to check the claims C10 and C11 on the bot, with and without an installation, and how each check can fail | the commands on the page |
| `small-map-v1.md` | What the small map of the running original 1.05 shows, and what ours shows beside it, with the colours (#702) | looked at by hand in War Effort and Germantown; the pictures are private; ours: `cargo test --release -p rt3play --test window_smallmap` |
| `train-priority-v1.md` | Who goes first where trains meet, trains the player stops, and the names of trains and stations, read in the program and seen in the running original 1.05 (#693) | `cargo test --release -p engine --test train_priority`; `cargo test --release -p rt3play --test window_priority` |
| `build-bars-v1.md`, `map-conditions-v1.md` | What a map bars a player from: track apart from one's own on eleven maps, track, stations and trains on two; and every other condition a map can set, by name | `cargo test --release -p rt3ctl --test standing_railways` |
| `least-cars-v1.md` | The least number of cars a train waits for at a stop (`trains` 9), read and held against four games of the original. No artifact: the saves are private | `cargo test --release -p engine` |
| `original-games-v1.md` | The games of the original that were played for this project, and where their saves are. No artifact: the saves are private | a list |
| `bot-joined-v1.md` | The bot where a map binds track together, and what the older bot owed to building in order to look | `cargo test --release -p rt3play --test player` |
| `a-win-in-the-original-v1.md`, `lines-against-original-v1.tsv`, `industries-against-original-v1.tsv` | The first three years of a gold win of the bot's, laid by hand in the original: prices, farms, one line and one train, game by game there and here. No artifact: the saves are private | the page says how each game was begun; the original's side needs its private saves |
| `what-the-original-shows-v1.md` | What the original's own windows tell a player of travellers, goods, locomotives and the rules, before and after a line is laid: what a bot may know if its wins are to count there. No artifact: the screens are private | seen in the running game |
| `mine-before-a-line-trials-v1.tsv` | The 768 games that chose the rule of a mine before a line, by map, seed and rule ([page](../experiments-tried.md#a-mine-before-a-line)) | `rt3ctl experiment batch --all`, with the programs the page names |
| `named-car-105-106-v1.json` | A car told one cargo by name, sent where it is worth less (rules F and B of 1.06), played twice in each program (#455) ([record](named-car-v1.md)); optional `RT3_RULES_RUNS` | `python3 tools/named-car.py` |
| `rival-industry-played-105-106-v1.json` | When a rival looks for industry and buys (rule E), played twice in each program (#455) ([record](rival-industry-played-v1.md)); optional `RT3_RULES_RUNS` | `python3 tools/rival-industry.py` |
| `rival-orders-106-v1.json`, `rival-trains-105-v1.json`, `rival-trains-106-v1.json` | How a rival's train is told to wait for a car (rule D), and prices where its cargo went (rule A, not a clean test) (#455) ([record](rival-orders-v1.md)); private saves | `python3 tools/rival-orders.py`, `tools/rival-trains.py` |
| `rivals-new-games-105-v1.json`, `rivals-germantown-105-v1.json`, `rivals-germantown-years-105-v1.json` | Other companies in new games of the original: who sits at the start, *British Isles* for a year, *Germantown* for ten (#494, #523, #538), with what is declared and not played ([record](rivals-observed-v1.md)); optional `RT3_RIVALS_RUNS` | `python3 tools/rivals-count.py` |
| `rival-money-g1-105-v1.json`, `rival-money-g2-105-v1.json`, `rival-money-k1-105-v1.json`, `rival-trains-g2-105-v1.json`, `rival-trains-k1-105-v1.json`, `rivals-germantown-g2-105-v1.json` | What the other companies of *Germantown* earn, owe and look for, month by month: two first years and the two years after one of them (#538) ([record](rivals-observed-v1.md)). `g1` is checked with `RT3_RIVALS_RUNS`, the others with `RT3_LEVEL_RUNS` beside it | `python3 tools/rival-money.py`, `tools/rival-trains.py`, `tools/rivals-count.py` |
| `price-hold-105-v1.json`, `price-hold-106-v1.json` | Whether a price is held to where the cargo went (rule A), by the station's own marks, in both programs (#532) ([record](rival-orders-v1.md)). 1.06 is checked with `RT3_RIVALS_RUNS`; 1.05 needs `RT3_LEVEL_RUNS` too | `python3 tools/price-hold.py` |
| `line-refused-105-v1.json` | Which test refused a rival each of twelve looks for a second line, and why nobody founds on *British Isles* (#538) ([record](rival-line-refused-v1.md)); needs `RT3_HOME`, `RT3_RIVALS_RUNS` and `RT3_LEVEL_RUNS` | `python3 tools/line-refused.py` |
| `difficulty-v1.md`, `difficulty-second-reading-v1.md`, `level-in-saves-v1.json` | What the four levels of difficulty change: three factors, for a person's company and for a computer's; read twice, one rule (#577). The saves' levels need `RT3_RIVALS_RUNS`, `RT3_LEVEL_RUNS` and `RT3_RULES_RUNS` | read by hand; `python3 tools/level-in-saves.py` |
| `level-trip-105-v1.json`, `level-rivals-105-v1.json`, `level-pay-105-v1.json`, `rival-money-y3-105-v1.json` | *Expert* and *Easy* played in the original and held against those factors (#577) ([record](difficulty-played-v1.md)). `level-rivals` is checked without a private file; the others need `RT3_LEVEL_RUNS`, `level-trip` also `RT3_TRIP_RUNS` | `python3 tools/level-trip.py`, `tools/level-rivals.py`, `tools/level-pay.py`, `tools/rival-money.py` |
| `one-way-105-v1.json` | One train's way timed in the original and here: the original brakes over three pieces of track, the engine did over five and since `trains` 4 does over three (#567) ([record](one-way-timed-v1.md)); optional `RT3_TRIP_RUNS` | `python3 tools/one-way.py` |
| `cargo-trip-engine-105-v1.json` | The same cargo trip played by the engine beside the original's, on its level and with `trains` 4: it is paid $12,211.140 for $12,211.141 (#567, #577) ([record](cargo-trip-engine-v1.md)); optional `RT3_TRIP_RUNS` | `python3 tools/cargo-trip-engine.py` |
| `scenario-plays-trains-3-v1.csv` | How the scripted player ends in 32 scenarios, 47 plays, with `trains` 3; the first screen's notes are taken from it ([record](scenario-plays-v1.md#trains-3-weekly-bills)) | the example `play_scenarios` |
| `campaign-flag-v1.md` | What reads the campaign flag of a map, by address (#529); static | read by hand with `objdump` |
| `version-cases-v1.json` | Controlled checks for the seven reported 1.05/1.06 differences (#448): 26 completed static/data checks, 10 open acceptance procedures with controls/fixtures/criteria and the #451 parser-refusal evidence; no gameplay or profile claim; optional `RT3_HOME_105`, `RT3_HOME_106`, `RT3_HOME_106_FULL` | `python3 tools/version-cases.py`, as `tools/evidence.sh` runs it |
| `pk4-archives-v1.json` | PK4 aggregate: 18 archives, format version 1003, 8,375 entries, ~387 MB raw payload, per-archive totals (metadata only) | `rt3ctl pk4 list --json` |
| `three-dp-corpus-v1.json` | `.3dp` model corpus: every entry of the three `Data/3D` model archives read to its last byte — 3,459 entries, 3,433 models (5,300 meshes, 312,611 vertices, 268,581 faces, 657 lights) and 26 animation entries refused by what they open with; the models milestone 10 draws; the model unit against the world unit — 182 building types' body models against their footprint grids; and the vehicle types by the executable's rules — 145 `.car` records' parts, textures, couplers and tenders (metadata only) | `rt3ctl models corpus --json` |
| `typed-tables-v1.json` | Typed-data aggregate: 41 cargo, 190 building types, 67 behaviors (99 subrecords, 35 scripts), 66 locomotives, 145 car types, 268 tree rows, 3,868 language strings, engine.cfg 800×600 | `rt3ctl typed list --json` |
| `maps-inventory-v1.json` | Map inventory: 43 shipped maps (40 version-9701 current, 3 legacy 9609/9610) with text lengths and tail sizes (metadata only) | `rt3ctl map list --json` |
| `terrain-scan-v1.json` | Terrain and sparse-map collections: all 43 shipped maps verified, with exact offsets, dimensions, height statistics and per-map tile/city/building/company/player/event capacities, counts and company founding years | `rt3ctl map terrain --all --json` |
| `save-inventory-v1.json` | One owner-supplied version-9701 `.gmc` save: identity, source-map basename, framed terrain and tile/city/building/event and rail (stations/cars/trains/track/track-lines) structural inventory; optional `RT3_SAVE` fixture | `rt3ctl save inspect --path "$RT3_SAVE" --json` |
| `controlled-save-inventory-v1.json` | One independently generated and read-back-verified version-9701 `.gms` save at a recorded scenario/company start; optional `RT3_CONTROL_SAVE` fixture | `rt3ctl save inspect --path "$RT3_CONTROL_SAVE" --json` |
| `controlled-save-diff-v1.json` | Structural section/actor comparison of two independently generated British Isles saves; optional `RT3_CONTROL_SAVE` + `RT3_CONTROL_SAVE_2` fixtures | `rt3ctl save diff --path-a "$RT3_CONTROL_SAVE" --path-b "$RT3_CONTROL_SAVE_2" --json` |
| `save-entry-v1.json` | One bounded run booted from the populated British Isles save (`RT3_TRACK_SAVE`): what the save supplied, what the command declared, the known gaps and every monthly digest; optional `RT3_TRACK_SAVE` fixture | `rt3ctl sim boot --save "$RT3_TRACK_SAVE" --months 24 --station 0:Bath --station 1:Gloucester --json` |
| `gmp-building-markers-v1.md` | Placed-building markers (type, position, rotation) for all 2,044 shipped buildings and the 515 of the populated save; rotation meaning not yet corroborated | `rt3ctl map buildings <file> --json`; tests named in the document |

`c1-heading-protocol.md` is the protocol of the editor session that would
corroborate the building heading (M9 C1) and of its check, `rt3ctl map
heading-fit`; it has no artifact until the session is run
(`c1-heading-observations-v1.json`).

Format findings with method and provenance live beside them:
[pk4-format-v1.md](pk4-format-v1.md) (PK4 layout; claim level: parse) and
[typed-formats-v1.md](typed-formats-v1.md) (typed records and text/config),
[industry-recipes-v1.md](industry-recipes-v1.md) (what each building makes and
costs), [freight-movement-v1.md](freight-movement-v1.md) (the original's
production, prices and freight without rail, read from the executable),
[freight-model-v1.md](freight-model-v1.md) (the engine's run of those rules, how a new
game fills a map with buildings, and the comparison with five original saves),
[train-cargo-v1.md](train-cargo-v1.md) (what stations sell, how a train chooses its
load and what a delivery pays, read from the executable and checked on four saves),
[express-v1.md](express-v1.md) (passengers, mail and troops: where they come from and go, what
they pay, which train they take, and the comparison with six saves and two ledgers),
[money-and-shares-v1.md](money-and-shares-v1.md) (bonds, shares, dividends, overhead and the player's own
money: the original's rules against fifteen company-years, and what new games have of them),
[speeds-and-lines-v1.md](speeds-and-lines-v1.md) (a company's average speed, its miles of track and the
territories it joins, against two companies' eight years and the track of all maps),
[train-movement-v1.md](train-movement-v1.md) (what a locomotive pulls, slopes, gathering speed, water, breakdowns,
upkeep by age and fuel: the original's rules against 22 trains in saves and two companies' years),
[several-trains-v1.md](several-trains-v1.md) (who waits where two trains meet, retiring
one, and how trains are drawn between ticks)
and [gmp-format-v1.md](gmp-format-v1.md) (map prelude; claim level: parse).
How the original lays and prices track is in
[track-laying-rules-v1.md](track-laying-rules-v1.md), and how bridges, tunnels,
overpasses and double track are stored in
[track-structures-v1.md](track-structures-v1.md); the bridges the engine builds are in
[bridges-v1.md](bridges-v1.md).
City collection findings live in [gmp-cities-v1.md](gmp-cities-v1.md);
building/event collections are in
[gmp-collections-v1.md](gmp-collections-v1.md), and what the events test and do,
with the medal rules of three scenarios, in
[scenario-events-v1.md](scenario-events-v1.md), and how the engine evaluates them in
[scenario-rules-v1.md](scenario-rules-v1.md) and
[company-accounts-v1.md](company-accounts-v1.md); their news, choices and effects are in
[scenario-effects-v1.md](scenario-effects-v1.md); company/player collections are
in [gmp-actors-v1.md](gmp-actors-v1.md), their money, shares, debt and haulage in
[company-finance-v1.md](company-finance-v1.md), and the territories, their cells
and who may enter them in [territories-v1.md](territories-v1.md); how the engine uses
them for rights and for counting loads is in
[territory-rules-v1.md](territory-rules-v1.md). The railways that maps start with, and how the
player takes one over, are in
[standing-railways-v1.md](standing-railways-v1.md), and how track and stations are taken down,
those and the player's own, in [taking-down-v1.md](taking-down-v1.md). Double track, stone and steel
bridges, tunnels, overpasses and a map's limit to track, and how the player builds them, are in
[building-structures-v1.md](building-structures-v1.md). What an industry earns and costs, and how a
company buys, builds and sells one, is in
[industry-ownership-v1.md](industry-ownership-v1.md).
Original save inventory findings are in
[gmc-save-v1.md](gmc-save-v1.md), with the independent-pair differential in
[controlled-save-diff-v1.md](controlled-save-diff-v1.md). The declared track
graph from the populated fixture is in [rail-v1.md](rail-v1.md), the declared
consist movement model over that graph is in [movement-v1.md](movement-v1.md),
the declared stations/consists/schedules model is in
[schedule-v1.md](schedule-v1.md), the declared headless orders, order log
and checkpoints are in [orders-v1.md](orders-v1.md), the scripted company
cash flow with the competitor v0 is in
[rail-economy-v1.md](rail-economy-v1.md), the browser observer and its
live session are in [observer-v1.md](observer-v1.md), and the declared
original-save entry, its capability/gaps report and its bounded run are in
[save-entry-v1.md](save-entry-v1.md), and what the session snapshot digest
covers is in [session-digest-v1.md](session-digest-v1.md). The client core's declared input, view and track-tool rules (M9 C2)
are in [client-core-v1.md](client-core-v1.md). Track paths as session
orders, the session's track world and the engine's validator (M9 C5, first
slice) are in [track-orders-v1.md](track-orders-v1.md). Dispatch on the
session's chains with `AssignSchedule` (M9 C5, second slice) is in
[dispatch-orders-v1.md](dispatch-orders-v1.md), and undo with
`RemoveLastBuild` (third slice) in [undo-orders-v1.md](undo-orders-v1.md),
and buying a train with `BuyTrain` (fourth slice) in
[buy-orders-v1.md](buy-orders-v1.md). The joined session checkpoint,
its timed order log, the commit order and the named refusals (M9 C3) are in
[session-checkpoint-v1.md](session-checkpoint-v1.md). The scene, the
integer `raster2d` renderer, the synthetic scenario format and the golden
frame hash (M9 C4, first slice) are in [raster2d-v1.md](raster2d-v1.md); the
steps and result slots of the owner's native Windows run of the offscreen
command and of the live window are in [m9-windows-run.md](m9-windows-run.md);
the window host, its input translation and its `minifb` dependency are in
[rt3play-v1.md](rt3play-v1.md). The 3D view — its declared camera tables,
its heightfield ray cast, the declared geometry it draws, its golden frame
hash and the checks behind them (M10 C1) — is in
[raster3d-v1.md](raster3d-v1.md); the native Windows run of the 3D offscreen
command is in [m10-windows-run.md](m10-windows-run.md). The window host in the
3D view — the view switch, the ground the pointer is mapped through, the
turning keys and drag, and the loop proven by pixel input in 3D (M10 C2 and
C8) — is in [rt3play-v1.md](rt3play-v1.md), with the native 3D window runs
in [m10-windows-run.md](m10-windows-run.md). The `.3dp` model container -
its mesh and light records, the method, the corpus and what stays open (M10
C3) - is in [three-dp-v1.md](three-dp-v1.md); what the executable does with
its models - how a resource is found, the texture chain, the reader's change
to every vertex, a vehicle type's parts and texture, placement on the track
(M10 C3, read with the Ghidra project) - is in
[rt3-exe-assets-v1.md](rt3-exe-assets-v1.md); the original's models in the
3D client - by the executable's rules, the model unit against the world
unit, the winding, the texture's orientation, the placement, the textured
triangle and its golden frames (M10 C3) - is in
[m10-assets-v1.md](m10-assets-v1.md).
The map record's year words, the session that starts from a map with no save
and the pair `init --map` writes (M10 C4) are in
[m10-scenario-start-v1.md](m10-scenario-start-v1.md).
The `BuildStation` order, the Station tool, the declared station rules and
the first connection between two built stations (M10 C5) are in
[m10-stations-v1.md](m10-stations-v1.md).

The prices of a game with costs, the sandbox without them, and the basis of each
number: [costs-v1.md](costs-v1.md).
Which locomotives are on sale and when, read from the executable, the original's price of
track in new games, the trees of a map, and the owner's decision for both:
[locomotives-on-sale-v1.md](locomotives-on-sale-v1.md).
Laying track with a drag, and its curves: [ui-track-drag-v1.md](ui-track-drag-v1.md).
Branches, loops and the way trains take: [track-branches-v1.md](track-branches-v1.md).
The removal of the grade refusal, the declared route search and its result
on *Go West!* (M10 C6) are in [m10-grade-v1.md](m10-grade-v1.md).
The scenario's objective read from the map's events, the declared connection
rule, the medals, the loss, the date and the scripted playthrough of *Go West!*
(M10 C7) are in [m10-objective-v1.md](m10-objective-v1.md).
The owner's native Windows playthrough of *Go West!* (M10 C9) is recorded
in [m10-play-acceptance.md](m10-play-acceptance.md).
The GOG manual and original-game observations of menus, construction,
dispatch, inspection, and save/load are indexed in the
[original interface reference](original-ui-reference.md). The
[native UI target and screen catalog](../ui/README.md) connect them to the work.
The window's own controls — the layout that is drawn and hit-tested, the
input contract that keeps a control's clicks and scrolls from the world,
the live clock, and the native Windows input run (#310) — are in
[ui-layout-v1.md](ui-layout-v1.md). The briefing a fresh scenario opens
with, the objective's towns and the overview map — what they show, the
input rules, the checks and the native Windows input run (#311) — are in
[ui-briefing-v1.md](ui-briefing-v1.md). The Station and Track tools'
panel and previews — what they show, the picked-site rule, the checks
and the failure-first pass (#312) — are in
[ui-tools-v1.md](ui-tools-v1.md). The Train tool's panel, station chooser
and roster row — what they show, the rules, the checks and the
failure-first pass (#313) — are in [ui-train-v1.md](ui-train-v1.md). Save,
Reopen and the outcome in the play window — what they show, the rules, the
checks and the failure-first pass (#314) — are in
[ui-session-v1.md](ui-session-v1.md). The launcher that starts or continues
*Go West!* with the mouse — where games are kept, how the installation is
found, what cannot be opened (#337) — is in
[ui-launch-v1.md](ui-launch-v1.md). The *Go West!* journey through the
visible controls — the journey test, the catalog captures and the
native-window run with the real mouse (#315) — is in
[ui-play-proof-v1.md](ui-play-proof-v1.md).
What the shipped placements say about a footprint sample's size (an upper
bound, and a contradiction of the declared extents) is in
[building-extent-bound-v1.md](building-extent-bound-v1.md).
What the original's own track says about the declared grade and turn limits
(the grade limit is contradicted, the turn limit is not) is in
[track-limits-corpus-v1.md](track-limits-corpus-v1.md), produced by
`cargo run -p rt3ctl --example track_limits`.
What the original's `.bty` loader and placement check do with a footprint grid
(four bit planes, a centred origin, four cells to a fine cell; Ghidra) is in
[bty-loader-v1.md](bty-loader-v1.md); the track tool's refusal messages and their absence for grade and curvature: [track-refusals-v1.md](track-refusals-v1.md); the per-cell terrain arrays and the original's water test: [terrain-cell-state-v1.md](terrain-cell-state-v1.md); the 2D interface assets (`.imb`, DDS, `.win` container): [ui-assets-v1.md](ui-assets-v1.md); how a window's control finds its picture and help: [ui-widget-art-v1.md](ui-widget-art-v1.md).
Milestone 3 adds map findings; later milestones add save
findings, each with its producer command and method note (Ghidra address,
oracle session, or both).

What the companies do that a map starts with, which maps have them, and which of the original's rules they go by (#429):
[rivals-v1.md](rivals-v1.md). When a chairman founds a company and with what, where its lines run, what it can
afford, and how the engine's rivals build beside the player (#431): [rivals-building-v1.md](rivals-building-v1.md).
Who may buy shares of whom, how shareholders vote on a merger and what the buyer gets, what is left of a company that
ended, and how the player loses their own (#433): [mergers-v1.md](mergers-v1.md).

What the owner's three installations hold — the vanilla one, the community 1.06
patch with its core components, and the same patch with its building and
locomotive components — which executable is which, and what differs on disk
between them, is in [install-comparison-v1.md](install-comparison-v1.md)
(#449): an inventory, not a playability claim. Which executable our evidence was read
from, how the external reference's image corresponds to it (5,506 of its 5,509
function entries; identity unverified), the address survey, and three functions both
name, are in [executable-identity-v1.md](executable-identity-v1.md) (#446): research
provenance, with the reference's function names as leads and never as authority.
What differs between the three roots in executable rules, data packs and save
format markers, with the 76 affected evidence addresses grouped into
behavioural questions and a validation procedure, is in
[version-differences-v1.md](version-differences-v1.md) (#447). The seven
reported differences are tested with controlled static/data checks and recorded
local procedures for missing original runs in
[version-cases-v1.md](version-cases-v1.md) (#448). How a research run selects
one installation through the resolver, stages a copy of its own and logs its
identity, and the first boots of the three installations to their menus, are in
[research-runs-v1.md](research-runs-v1.md) (#449): reproducibility at boot, no
play.

What a scripted player came to in every offered scenario with costs, the money by year, why
medals were missed, and what the declared numbers do to it:
[scenario-plays-v1.md](scenario-plays-v1.md).
