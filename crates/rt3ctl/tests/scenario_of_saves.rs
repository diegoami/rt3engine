//! A session begun from a save goes on with the save's scenario (#605,
//! `docs/evidence/events-in-saves-v1.md`): what was done stays done, what stood stands, and
//! what the events do next is what they did in the original.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::{named, Outcome, Session, SessionOrder};
use rt3_kit::catalogue::Catalogue;
use rt3_kit::events::progress::{self, stands, Progress};
use rt3_kit::events::{self, kind::Action};
use rt3_kit::save;
use rt3ctl::session_cmd::new_imported_save_session;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn folder(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os(name).filter(|one| !one.is_empty())?;
    Some(root().join(path)).filter(|path| path.is_dir())
}

/// The installation and a folder of kept saves.
fn saves(of: &str) -> Option<(PathBuf, PathBuf)> {
    let runs = folder("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| root().join(".cache/research/original-rivals-2026-12-25/saves"));
    let runs = runs.join(of);
    let home = folder("RT3_HOME").filter(|_| runs.is_dir());
    if home.is_none() {
        eprintln!("the installation or {of} is not there; skipping");
    }
    Some((home?, runs))
}

fn session(home: &Path, save: &Path) -> Session {
    new_imported_save_session(home, save, 60, 0).expect("a session")
}

/// A session from a changed copy of a save.
fn changed(home: &Path, save: &Path, change: impl FnOnce(&mut Vec<u8>)) -> Session {
    begun(home, save, change).expect("a session")
}

/// The same, or why there is none.
fn begun(home: &Path, save: &Path, change: impl FnOnce(&mut Vec<u8>)) -> Result<Session, String> {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let mut bytes = fs::read(save).expect("the save");
    change(&mut bytes);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let name = format!("rt3ctl-scenario-{made}-{}.gms", std::process::id());
    let path = std::env::temp_dir().join(name);
    fs::write(&path, bytes).expect("written");
    let session = new_imported_save_session(home, &path, 60, 0);
    fs::remove_file(&path).expect("removed");
    session
}

fn progress_of(save: &Path) -> Progress {
    progress::read(&fs::read(save).expect("the save")).expect("it reads")
}

/// The events that are done, as the session's digest has them.
fn done(session: &Session) -> Vec<usize> {
    let text = session.rules_state().canonical();
    let line = text.lines().find_map(|line| line.strip_prefix("done "));
    let ids = line.unwrap_or_default().split_whitespace();
    ids.map(|id| id.parse().expect("an id")).collect()
}

/// Goes on to a month, and gives every question its first answer.
fn play_to(session: &mut Session, year: u32, month: u8) {
    while session
        .date()
        .is_some_and(|date| (date.year, date.month) < (year, month))
    {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(answer).expect("an answer");
        }
        session.step_ticks(1);
    }
    // One that is asked as the last month ends.
    while let Some(event) = session.asked().map(|asked| asked.event.id) {
        let answer = SessionOrder::AnswerChoice { event, answer: 1 };
        session.apply(answer).expect("an answer");
    }
}

/// The sums that stand, by whose they are and what they are called.
fn sums(session: &Session) -> BTreeMap<((u8, i32), String), i32> {
    let all = session.standing_sums().into_iter();
    all.filter(|(_, _, sum)| *sum != 0)
        .map(|(key, place, sum)| ((place, key), sum))
        .collect()
}

/// The numbers of cargoes and locomotives stand for what the maps' own events call them, in
/// every map of the installation that has both.
#[test]
fn the_numbers_of_a_table_are_those_of_the_installation() {
    let Some(home) = folder("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let catalogue = Catalogue::read(&home).expect("a catalogue");
    let (mut found, mut kinds) = (0, std::collections::BTreeSet::new());
    for map in fs::read_dir(home.join("maps")).expect("maps") {
        let path = map.expect("a map").path();
        let Some(scenario) = events::read_scenario(&fs::read(&path).expect("read")) else {
            continue;
        };
        let lists = scenario.events.iter().flat_map(|event| &event.effects);
        for effect in lists.flat_map(|list| &list.effects) {
            let (Some(number), Some(name)) = (named(effect.action, &catalogue), &effect.name)
            else {
                continue;
            };
            let number = number.map(|name| String::from_utf8_lossy(name).to_lowercase());
            let name = String::from_utf8_lossy(name).to_lowercase();
            assert_eq!(number, Some(name), "{} {}", path.display(), effect.kind);
            found += 1;
            kinds.insert(effect.kind);
        }
    }
    // Every effect of the maps that names a cargo or a locomotive.
    assert_eq!((found, kinds.len()), (254, 76));
}

/// Two years on from the original's own save, the engine's events come to where the
/// original's came: the save of a year later says so.
#[test]
fn the_events_go_on_as_in_the_original() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let mut session = session(&home, &runs.join("month-24.gms"));
    let before = progress_of(&runs.join("month-24.gms"));
    assert_eq!(done(&session), before.done);
    assert!(session.news().is_empty(), "nothing is told again");
    assert_eq!(session.outcome(), Outcome::Pending);
    // The question of December 1852, which was given its first answer there too.
    play_to(&mut session, 1853, 1);
    let after = progress_of(&runs.join("month-36.gms"));
    assert_eq!(
        (before.done, after.done.clone()),
        (vec![6, 10], vec![6, 10, 11])
    );
    assert_eq!(done(&session), after.done);
    let catalogue = Catalogue::read(&home).expect("a catalogue");
    let theirs: BTreeMap<_, _> = after
        .sums
        .iter()
        .map(|sum| {
            let action = Action::from_kind(sum.kind);
            assert!(stands(action));
            let key = match (action, named(action, &catalogue)) {
                (Action::Modifier(what), _) => what.to_string(),
                (_, Some(Some(name))) => {
                    format!("available {}", String::from_utf8_lossy(name).to_lowercase())
                }
                other => panic!("{other:?}"),
            };
            ((sum.holder, key), sum.value)
        })
        .collect();
    assert_eq!(theirs.len(), 3);
    assert_eq!(sums(&session), theirs);
    // The game begins again where the save has it.
    session.reset();
    assert_eq!(done(&session), [6, 10]);
    assert_eq!(sums(&session).len(), 1);
}

/// The war of 1861 lasts four years, and what it did is over then.
#[test]
fn an_event_that_was_still_to_come_comes() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let mut session = session(&home, &runs.join("month-120.gms"));
    let began = sums(&session);
    play_to(&mut session, 1861, 3);
    assert!(!done(&session).contains(&8));
    play_to(&mut session, 1861, 5);
    assert!(done(&session).contains(&8), "the war");
    assert_eq!(sums(&session).len(), began.len() + 2);
}

/// Every save at hand reads, with the events its page names done.
#[test]
fn all_saves_say_how_far_they_came() {
    let Some((_, seats)) = saves("seats") else {
        return;
    };
    let mut read = 0;
    for one in fs::read_dir(seats).expect("the starts") {
        let path = one.expect("a start").path();
        let progress = progress_of(&path);
        assert!(progress.made.is_empty() && progress.outcome.is_none());
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let found: Vec<_> = progress
            .sums
            .iter()
            .map(|s| (s.holder, s.kind, s.value))
            .collect();
        match name.as_str() {
            "seat-alternate-a-start" | "seat-alternate-b-start" => {
                let lands = [6, 8, 11, 13].map(|land| ((3, land), 52, 1));
                assert_eq!(found, lands);
            }
            "seat-east-start" => assert_eq!(found, [((0, 0), 60, -25)]),
            _ => assert!(found.is_empty(), "{name}: {found:?}"),
        }
        read += 1;
    }
    assert_eq!(read, 7);
}

const SCENARIO: usize = 974;

/// An outcome and a limit to track, written into a copy: no save has them.
#[test]
fn what_no_save_has_is_read_where_the_original_keeps_it() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let save = runs.join("month-120.gms");
    let set = |bytes: &mut Vec<u8>, at: usize, value: i32| {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    };
    let mut won = changed(&home, &save, |bytes| {
        set(bytes, SCENARIO + 0x4a73, 4);
        // The last minute of 1859.
        set(bytes, SCENARIO + 0x4c88, 1860 * 12 * 28 * 1440 - 1);
    });
    assert_eq!(won.outcome().describe(), "gold in December 1859");
    play_to(&mut won, 1861, 7);
    assert_eq!(done(&won), [6, 10, 11], "nothing comes after the medal");
    let limited = changed(&home, &save, |bytes| {
        let record = rt3_kit::companies::read(bytes).expect("companies").records;
        let first = record[0].data.clone();
        let mut all = bytes.windows(first.len());
        let at = all.position(|one| one == first).expect("the record");
        set(bytes, at + 0x7680, 30);
    });
    assert_eq!(limited.track_left(), Some(30));
}

/// The event that takes an effect back, as the original makes it (`0x00430b50`), written over
/// an event of the map that is not needed: in February 1861 the 20 per cent on what stations
/// cost to keep are over. It comes even after a medal, and once.
#[test]
fn an_effect_for_a_time_ends_as_the_save_says() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let save = runs.join("month-120.gms");
    let end = |bytes: &mut Vec<u8>| {
        let records = events::read(bytes).expect("events").records;
        let bronze = records.iter().find(|one| one.slot == 3).expect("the event");
        let find = |bytes: &[u8], what: &[u8]| {
            let mut all = bytes.windows(what.len());
            all.position(|one| one == what).expect("its place")
        };
        let at = find(bytes, &bronze.data);
        bytes[at + 0x7ef] = 2;
        (bytes[at + 0x7f9], bytes[at + 0x7fa], bytes[at + 0x82b]) = (99, 0, 1);
        bytes[at + 0x82c..at + 0x830].copy_from_slice(&1i32.to_le_bytes());
        // Its three conditions of 22 bytes, the tag behind them, and one effect.
        let mut lists = 3i32.to_le_bytes().to_vec();
        lists.extend(863i32.to_le_bytes());
        let at = find(bytes, &lists) + 4;
        for (index, (kind, value)) in [(7i32, 1861i32), (8, 2), (7, 1861)].into_iter().enumerate() {
            let one = at + 22 * index;
            bytes[one..one + 4].copy_from_slice(&kind.to_le_bytes());
            bytes[one + 4] = 4;
            bytes[one + 5..one + 9].fill(0);
            bytes[one + 9..one + 13].copy_from_slice(&value.to_le_bytes());
        }
        let effect = at + 3 * 22 + 8;
        assert_eq!(bytes[effect - 4..effect + 4], [1, 0, 0, 0, 4, 0, 0, 0]);
        bytes[effect..effect + 4].copy_from_slice(&67i32.to_le_bytes());
        bytes[effect + 4..effect + 8].copy_from_slice(&(-20i32).to_le_bytes());
        bytes[effect + 8] = 2;
    };
    let kept = |session: &Session| {
        let key = ((1, 1), "station-maintenance".to_string());
        sums(session).get(&key).copied()
    };
    for won in [false, true] {
        let mut session = changed(&home, &save, |bytes| {
            end(bytes);
            if won {
                bytes[SCENARIO + 0x4a73] = 4;
                let minute = 1860i32 * 12 * 28 * 1440 - 1;
                bytes[SCENARIO + 0x4c88..SCENARIO + 0x4c8c].copy_from_slice(&minute.to_le_bytes());
            }
            let ends = progress::read(bytes).expect("it reads").ends;
            assert_eq!(ends.len(), 1);
            assert_eq!(
                (ends[0].year, ends[0].month, ends[0].at_end),
                (1861, 2, false)
            );
            assert_eq!((ends[0].company, ends[0].player), (Some(1), None));
        });
        assert!(session.event(3).is_none(), "it is no event of the map");
        assert_eq!(kept(&session), Some(20));
        play_to(&mut session, 1861, 1);
        assert_eq!(kept(&session), Some(20));
        play_to(&mut session, 1861, 3);
        assert_eq!(kept(&session), None, "{won}");
        play_to(&mut session, 1862, 3);
        assert_eq!(kept(&session), None);
    }
}

/// What the game is not made for is said as it is to begin, and no company is made up.
#[test]
fn a_save_that_cannot_be_played_on_is_refused() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let save = runs.join("month-120.gms");
    let refused = |save: &Path, change: fn(&mut Vec<u8>), why: &str| {
        let said = begun(&home, save, change).err().expect("a refusal");
        assert!(said.contains(why), "{said}");
    };
    let sandbox = |bytes: &mut Vec<u8>| {
        let tag = 0x3714u32.to_le_bytes();
        let at = bytes.windows(4).position(|one| one == tag);
        bytes[at.expect("the settings") + 4 + 0x82] = 1;
        assert_eq!(save::sandbox(bytes), Some(true));
    };
    refused(&save, sandbox, "a sandbox game");
    let second = |bytes: &mut Vec<u8>| {
        let players = rt3_kit::players::read(bytes).expect("players").records;
        let is_one = |one: &&_| rt3_kit::players::is_a_person(one);
        assert_eq!(players.iter().filter(is_one).count(), 1);
        let second = players.iter().find(|one| !is_one(one)).expect("another");
        let mut all = bytes.windows(second.data.len());
        let at = all.position(|one| one == second.data).expect("the record");
        bytes[at + 0x1e1] = 1;
    };
    refused(&save, second, "several persons");
    let seats = runs.join("../../seats");
    let mut without = 0;
    for one in fs::read_dir(seats).expect("the starts") {
        refused(&one.expect("a start").path(), |_| {}, "you have no company");
        without += 1;
    }
    assert_eq!(without, 7);
}
