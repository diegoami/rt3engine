# Four files the original wrote with a railway, a locomotive and its editor (v1)

2026-12-24 · for [#454](https://github.com/diegoami/rt3engine/issues/454), which had no
populated save of version 9901, no save of 9801 and no map of 9901. **Claim level: that the
original wrote these files, by the clicks kept here, and what the screen and the first word of
each say.** What their sections mean is not claimed; that is
[save-formats-v1.md](save-formats-v1.md)'s to find.

## The files

All private, none in Git. Each has a sidecar `<name>.json`: digest, version word, start, stage
file with its digest, installation, and the game's clock at the end.

| File | Written by | Version word | Bytes | SHA-256 | Holds |
| --- | --- | --- | --- | --- | --- |
| `rt3c-bi-line-106-full.gms` | `community-106-full` | **9901** | 10,328,255 | `0d8138bf72ff1113…` | *British Isles*, stopped at 1 Feb 1829, 00:40: a line from Bath to Gloucester, a medium station on each end, one train (Planet 2-2-0) on its way with one car |
| `rt3c-bi-line-105.gms` | `vanilla-105` | 9701 | 10,329,083 | `d5eb7c4e4ad7905f…` | the same railway by the same stage file, stopped at 1 Feb 1829, 00:46, car and all |
| `rt3c-ec-line-105.gms` | `vanilla-105` | **9801** | 15,946,297 | `f55ebac1a0ed9c02…` | *Eastern China*, stopped at 15 Feb 1953: Xinxiang to Puyang, one train with a **Class A1**, no car behind it |
| `rt3c-bi-map-106-full.gmp` | the editor of `community-106-full` | **9901** | 9,468,449 | `158c722a2bd2903b…` | *British Isles*, opened in the editor and saved unchanged; the shipped map is 9701 and has 9,465,437 bytes |

The installation resolved the same after each of these runs.

- **9801 confirmed in a run.** That 1.05 writes it when a train has one of eight locomotives was
  read from its code. The Class A1 is one of them, listed from 1948, and the first the game offers
  on *Eastern China* in January 1953. Both 1.05 runs here are by one executable: the Planet
  2-2-0 left 9701, the Class A1 9801.
- **What our reader says today** (`rt3ctl save inspect`, at `e8f72f8`): the 9701 save is listed, with 2
  stations, 1 train, 3 cars (`PlanetL`, `PlanetT`, `BoxA`), 33 pieces of track in 4 lines and
  the route Bath, Gloucester. The 9901 save is refused for its stations, the 9801 one as not
  a 9701 save, the map (`map markers`) for its version. These were the refusals #454 was to lift: since
  2026-12-25 all three saves are listed, and the map is played by a run of 1.06
  ([save-formats-v1.md](save-formats-v1.md)).

## The pair

One stage file, one start of *British Isles* in January 1829 with $1,100K from each program.
**It is a pair by its clicks, not by its contents:**

- The two starts were made separately, and a new game draws its buildings anew.
- The programs do not stop at the same minute: 1 Feb 1829, 00:46 and 1 Feb 1829, 00:40.

So a difference between the two can come from the version, the start or the minute. Only what
the clicks settle is alike: the two towns, the two medium stations, the engine, its route.

## Making them again

```sh
S=tools/oracle/stages
python3 tools/oracle/play_stage.py community-106-full <start-106.gms> $S/railway-british-isles.txt <name>
python3 tools/oracle/play_stage.py vanilla-105 "$RT3_CONTROL_SAVE_105"  $S/railway-british-isles.txt <name>
python3 tools/oracle/play_stage.py vanilla-105 new                       $S/railway-eastern-china.txt <name>
python3 tools/oracle/play_stage.py community-106-full editor             $S/map-british-isles.txt     <name>
```

The first argument after the profile is the start: a save, `new` for a scenario begun at the main
menu, or `editor` for a map. The file and its sidecar go to `review-tmp/saves/`. A start of
1.06 comes from `sh tools/oracle/save_start.sh community-106-full <name>`. Such a run gives a file
of the same kind, never the same bytes.

New words of a stage file: `hold`, `drag`, `holdkey` and `waitnot`; the head of
`tools/oracle/drive.py` describes them. `speed`, `waitdate` and `observe` now read the clock of
the full 1.06 executable too: its routines at the 1.05 addresses are byte for byte the same.

## What went wrong on the way

- **Stations first, track after, is not reliable.** Two drags between two stations joined on
  `community-106-full` and missed each other by about a pixel on `vanilla-105`. With the line first,
  the stations turn to it by themselves. That way every run of the kept file laid its line.
- **A click that arrives with the pointer is lost** on the map and in some lists. `hold` rests first.
- **A train has a car only while it is loaded.** The first pair stopped on 15 February, when the train
  had just unloaded, and held an engine and a tender. Waiting on for the next load took until 12 March
  on `vanilla-105`; on `community-106-full` none came until the game stood at its yearly ledger. The
  first trip is loaded under both, from the first days of January to about 10 February. So the run stops
  four weeks in and ends as failed if no car is in the pane then. The stage file says 29 January, which
  in the game's months of 28 days is 1 February.
- **The Class A1 stays empty.** Told to wait for a car, its run reached its limit of 240 s, past July
  1953, without one, and kept nothing (exit 3). The kept 9801 save is from the run without that wait.
  **No 9801 save with a loaded train exists.**
- **A run of months leaves an `Autosave.gms`** in the staged copy, and the next `play_stage.py` refuses
  until it is moved away: the start has to be the only save in the list.

## Limits

- One railway of one line and one train for each save; no freight station, no second company with
  track, no event that differs.
- `community-106`, the core patch alone, was not run.
- The map was saved unchanged. What the editor writes after an edit is not seen.
- The colours the stage files wait for were read on this cloud host. One that does not hold elsewhere
  ends its run and says which.
- The 1.06 start used is a local one of this container, `f0271578618ca4b8…`, and not the one on Drive.

## Checks

`python3 tools/oracle-stages-test.py`: every line of every kept stage file, the new words, and
`play_stage.py` against a stand-in driver; no game. Eighteen changes made on purpose to the
tools, each against the tests: all caught.
