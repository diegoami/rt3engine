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
use rt3ctl::session_cmd::{new_imported_save_session, new_map_session};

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

/// What the game is not made for is said as it is to begin.
#[test]
fn a_save_that_cannot_be_played_on_is_refused() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let save = runs.join("month-120.gms");
    let refused = |save: &Path, change: fn(&mut Vec<u8>), why: &str| {
        let said = begun(&home, save, change).expect_err("a refusal");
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
    // One without a company is played on from the game's first minute alone.
    let start = runs.join("../../seats/seat-coast-start.gms");
    let later = |bytes: &mut Vec<u8>| {
        // The calendar's day, its place in the week and the minute counter.
        let read = rt3_kit::calendar::read(bytes).expect("a calendar");
        let packed = [2u8, 0, 0];
        let at = SCENARIO + 0x11;
        assert_eq!(bytes[at], 1);
        bytes[at] = packed[0];
        let minutes = read.minutes + 1440;
        bytes[SCENARIO + 0x15..SCENARIO + 0x19].copy_from_slice(&minutes.to_le_bytes());
    };
    refused(&start, later, "you have no company");
}

/// A save from the game's first minute, before a company is founded: it is founded as a new
/// game of the same map does it, and the two games are one from then on.
#[test]
fn a_company_is_founded_where_the_save_has_none() {
    let Some((home, seats)) = saves("seats") else {
        return;
    };
    let mut played = 0;
    for (start, map) in [
        ("seat-alternate-a-start", "Alternate USA"),
        ("seat-coast-start", "Coast to Coast"),
        ("seat-east-start", "East Coast, USA"),
        ("seat-france-start", "France"),
        ("seat-louisiana-start", "Louisiana"),
        ("seat-mississippi-start", "Mississippi Valley"),
    ] {
        let mut ours = session(&home, &seats.join(format!("{start}.gms")));
        let mut new = new_map_session(&home, map, 60, 0, true).expect("a new game");
        let told = |session: &Session| {
            let books = session.books().expect("books");
            (
                (books.id, books.active, books.shares, books.cash()),
                session.purse().map(|purse| (purse.cash, purse.shares)),
                session.date(),
                session.track_left(),
            )
        };
        assert_eq!(told(&ours), told(&new), "{map}");
        // The save of *France* was made over the question the scenario begins with. It is not
        // asked again, in the original neither.
        let asked = |session: &Session| session.asked().map(|asked| asked.event.id);
        let lost = (map == "France").then_some(12);
        assert_eq!(
            asked(&new).filter(|event| Some(*event) != lost),
            asked(&ours)
        );
        assert!(ours.books().unwrap().active && ours.books().unwrap().cash() > 0.0);
        // The questions of the founding, but not those that the scenario began with.
        for game in [&mut ours, &mut new] {
            while let Some(event) = game.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                game.apply(answer).expect("an answer");
            }
        }
        let rights = |session: &Session| -> Vec<_> {
            (1..25).map(|land| session.has_access(land)).collect()
        };
        assert_eq!(rights(&ours), rights(&new), "{map}");
        // A station in the first town that has room for one costs the same in both.
        let towns: Vec<_> = ours.places().iter().map(|one| one.at).collect();
        let order = |at| SessionOrder::BuildStation { at, heading: 0.0 };
        let at = towns.into_iter().find(|at| ours.apply(order(*at)).is_ok());
        let at = at.unwrap_or_else(|| panic!("{map}: no station"));
        new.apply(order(at)).expect("the same station");
        assert_eq!(ours.books().unwrap().cash(), new.books().unwrap().cash());
        for game in [&mut ours, &mut new] {
            game.step_ticks(60);
        }
        assert_eq!(ours.date(), new.date(), "{map}");
        assert!(ours.asked().is_some() || ours.tick() == 60);
        played += 1;
    }
    assert_eq!(played, 6);
}

/// A medal as in the original, which was seen to give it (`docs/evidence/short-starts-v1.md`,
/// 6): in a save of January 1851 the event that loses the game is made into *bronze as March
/// begins*. The original has no outcome on 28 February and bronze from 1 March, 0:00; the event
/// is done, and no other is looked at from then on.
#[test]
fn a_medal_comes_on_the_day_it_came_in_the_original() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let mut session = changed(&home, &runs.join("month-12.gms"), |bytes| {
        let records = events::read(bytes).expect("events").records;
        let lose = records.iter().find(|one| one.slot == 4).expect("the event");
        let mut all = bytes.windows(lose.data.len());
        let at = all.position(|one| one == lose.data).expect("its place");
        // As a month begins; once, as it was.
        bytes[at + 0x7ef] = 2;
        // Its one condition, *more than 30 years*, and behind the tag its one effect, the loss.
        let mut old = 1i32.to_le_bytes().to_vec();
        old.extend(5i32.to_le_bytes());
        old.push(2);
        old.extend(0i32.to_le_bytes());
        old.extend(30i32.to_le_bytes());
        let found: Vec<_> = bytes
            .windows(old.len())
            .enumerate()
            .filter(|(_, one)| *one == old)
            .map(|(at, _)| at + 4)
            .collect();
        let [at] = found[..] else {
            panic!("{} places", found.len());
        };
        bytes[at..at + 4].copy_from_slice(&8i32.to_le_bytes());
        bytes[at + 4] = 0;
        bytes[at + 9..at + 13].copy_from_slice(&3i32.to_le_bytes());
        let effect = at + 22 + 8;
        assert_eq!(bytes[effect..effect + 4], 7i32.to_le_bytes());
        bytes[effect..effect + 4].copy_from_slice(&4i32.to_le_bytes());
    });
    play_to(&mut session, 1851, 2);
    let date = session.date();
    while session.date() == date {
        assert_eq!(session.outcome(), Outcome::Pending, "not before March");
        session.step_ticks(1);
    }
    assert_eq!(session.outcome().describe(), "bronze in March 1851");
    assert_eq!(done(&session), [4, 6, 10]);
    // The question of December 1852 does not come any more.
    play_to(&mut session, 1853, 2);
    assert_eq!(done(&session), [4, 6, 10]);
    assert!(session
        .news()
        .iter()
        .all(|said| said.voice != engine::session::Voice::Event(11)));
}

/// The industries that were upgraded in the original are so here, and the others go on
/// towards it from where they were.
#[test]
fn a_saves_upgraded_industries_stay_so() {
    let Some((home, runs)) = saves("germantown/g1") else {
        return;
    };
    let path = runs.join("month-120.gms");
    let save = save::from_bytes(&fs::read(&path).expect("the save")).expect("it reads");
    let game = session(&home, &path);
    let all = game.industries();
    let saved = |works: usize| rt3_kit::buildings::upgrade(&save.buildings.records[works].data);
    for one in &all {
        let (upgraded, scores) = saved(one.works).expect("an industry's");
        assert_eq!(one.upgraded, upgraded, "{}", one.works);
        assert!(scores.iter().all(|score| (-6.0..=36.0).contains(score)));
    }
    let upgraded = all.iter().filter(|one| one.upgraded);
    assert_eq!(upgraded.clone().count(), 15);
    // It is worth more than an equal one that is not: its upgrade counts in the price.
    let one = upgraded.max_by_key(|one| one.price).expect("one");
    let capacity = |upgraded: bool| {
        let same = |other: &&_| {
            let other: &engine::session::IndustryView = other;
            other.kind == one.kind && other.upgraded == upgraded
        };
        all.iter().find(same).map(|one| one.trade.capacity)
    };
    if let (Some(large), Some(small)) = (capacity(true), capacity(false)) {
        assert!(large > small, "{large} {small}");
    }
}
