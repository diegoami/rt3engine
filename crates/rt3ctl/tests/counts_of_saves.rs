//! What a session begun from a save goes on counting from (#605,
//! `docs/evidence/events-in-saves-v1.md`): the loads by cargo and territory, the speeds and
//! what industry earned of each company, and where it may build, are those of the save.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::session::Session;
use engine::territory::Way;
use rt3_kit::companies::{self, Counter, Finance, Line};
use rt3_kit::events::kind::{Period, TrainClass};
use rt3ctl::session_cmd::new_imported_save_session;

const NOW: Period = Period::YearToDate;
const EVER: Period = Period::LifeToDate;

/// The installation and the monthly saves of a game of *Germantown* in which the player's
/// company did nothing and four others hauled (`docs/evidence/rivals-observed-v1.md`).
fn game() -> Option<(PathBuf, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let named = |name| std::env::var_os(name).filter(|one| !one.is_empty());
    let home = named("RT3_HOME").map(|home| root.join(home))?;
    let runs = named("RT3_RIVALS_RUNS").map_or_else(
        || root.join(".cache/research/original-rivals-2026-12-25/saves"),
        |runs| root.join(runs),
    );
    let game = runs.join("germantown/g1");
    if !game.is_dir() || !home.is_dir() {
        eprintln!("the game or its saves are not there; skipping");
        return None;
    }
    Some((home, game))
}

fn session(home: &Path, save: &Path) -> Session {
    new_imported_save_session(home, save, 24, 0).expect("a session")
}

/// Where a company's record has what it counts: the loads by cargo, those of the year, and
/// what it did in a territory; then the finished years of loads, speeds and industry.
fn counters() -> Vec<Range<usize>> {
    let line = |table: usize, line: usize, one: usize| table + line * one;
    let mut all = vec![0x17b..0x347, 0x1d9f..0x7680];
    for number in [3, 22, 24, 26, 38, 39, 40] {
        let ledger = line(0xd7f, number, 88);
        let ever = line(0x1c47, number, 8);
        all.extend([ledger..ledger + 88, ever..ever + 8]);
    }
    all
}

/// A copy of a save in which the player's company has counted what another did, and may not
/// build in the first territory.
fn as_if_ours(save: &Path, other: usize) -> (PathBuf, Finance) {
    let mut bytes = fs::read(save).expect("the save");
    let records = companies::read(&bytes).expect("companies").records;
    let place = |bytes: &[u8], data: &[u8]| {
        let mut windows = bytes.windows(data.len());
        windows.position(|one| one == data).expect("the record")
    };
    let find = |id: usize| {
        let mut all = records.iter();
        all.find(|one| one.data[..4] == (id as u32).to_le_bytes())
            .expect("the company")
    };
    let mut ours = find(1).data.clone();
    let at = place(&bytes, &ours);
    for range in counters() {
        ours[range.clone()].copy_from_slice(&find(other).data[range]);
    }
    ours[0x1d9f + 0x38d] = 0;
    bytes[at..at + ours.len()].copy_from_slice(&ours);
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let name = format!("rt3ctl-counts-{made}-{}.gms", std::process::id());
    let path = std::env::temp_dir().join(name);
    fs::write(&path, &bytes).expect("written");
    let record = companies::read(&bytes).expect("companies").records;
    let mut all = record.iter().filter_map(Finance::read);
    (path, all.find(|one| one.id == 1).expect("ours"))
}

fn same(session: &Session, books: &Finance) {
    let told = |counter: Counter| (f64::from(counter.this_year), f64::from(counter.lifetime()));
    let hauled = |now: Option<f64>, ever: Option<f64>| (now.unwrap(), ever.unwrap());
    let near = |a: (f64, f64), b: (f64, f64), what: &str| {
        let apart = (a.0 - b.0).abs().max((a.1 - b.1).abs());
        assert!(
            apart <= 1e-3 * (1.0 + b.1.abs() / 100.0),
            "{what}: {a:?} {b:?}"
        );
    };
    near(
        hauled(session.hauled(None, NOW), session.hauled(None, EVER)),
        told(books.loads),
        "all loads",
    );
    let freight = session.freight().expect("freight");
    let names: Vec<_> = freight
        .map()
        .cargo
        .iter()
        .map(|one| one.name.clone())
        .collect();
    drop(freight);
    let mut kinds = 0;
    for (cargo, name) in names.iter().enumerate() {
        let name = Some(name.as_bytes());
        // One that no train carries is not counted.
        let Some(now) = session.hauled(name, NOW) else {
            continue;
        };
        let whole = books.cargo[cargo + 1];
        near(
            (now, session.hauled(name, EVER).unwrap()),
            told(whole),
            "a cargo",
        );
        kinds += usize::from(whole != Counter::default());
        for (territory, account) in books.territories.iter().enumerate().skip(1) {
            for (way, all) in [
                (Way::To, &account.cargo_to),
                (Way::From, &account.cargo_from),
            ] {
                let of = |period| session.hauled_by(territory as i32, way, name, period);
                near(
                    hauled(of(NOW), of(EVER)),
                    told(all[cargo + 1]),
                    "a cargo abroad",
                );
            }
        }
    }
    assert!(kinds > 1, "more than one cargo was hauled");
    for (territory, account) in books.territories.iter().enumerate().skip(1) {
        let id = territory as i32;
        assert_eq!(session.has_access(id), Some(account.access), "{id}");
        for (way, loads, paid) in [
            (Way::To, account.loads_to, account.revenue_to),
            (Way::From, account.loads_from, account.revenue_from),
        ] {
            let of = |period| session.hauled_by(id, way, None, period);
            near(hauled(of(NOW), of(EVER)), told(loads), "loads abroad");
            let of = |period| session.paid_by(id, way, period);
            near(hauled(of(NOW), of(EVER)), told(paid), "their pay");
        }
    }
    for (class, haste) in [TrainClass::All, TrainClass::Express, TrainClass::Freight]
        .into_iter()
        .zip(books.haste)
    {
        let year = f64::from(haste.sped) / f64::from(haste.miles).max(1.0);
        let of = |period| session.speed(class, period);
        near(hauled(of(NOW), of(EVER)), (year, haste.before), "a speed");
    }
    let year = books.line(Line::IndustryProfits, 0).unwrap();
    near(
        hauled(
            session.industry_profit(true),
            session.industry_profit(false),
        ),
        (year, books.line_lifetime(Line::IndustryProfits)),
        "industry",
    );
}

#[test]
fn a_company_goes_on_from_what_it_has_counted() {
    let Some((home, game)) = game() else {
        return;
    };
    // In the middle of a year, and with nine years behind it, of which one had industry.
    for (month, other) in [("month-11", 2), ("month-120", 2), ("month-120", 3)] {
        let (path, books) = as_if_ours(&game.join(format!("{month}.gms")), other);
        let mut session = session(&home, &path);
        fs::remove_file(&path).expect("removed");
        same(&session, &books);
        assert!(!books.territories[1].access);
        let now = session.books().expect("books");
        assert_eq!(
            now.loads.lifetime(),
            session.hauled(None, EVER).unwrap() as f32
        );
        // As a replay begins.
        let begun = session.state_digest();
        session.step_ticks(60);
        session.reset();
        same(&session, &books);
        assert_eq!(session.state_digest(), begun);
    }
}

/// As the year ends what was counted in it joins the years before, as in the original.
#[test]
fn the_year_of_the_save_ends_like_any_other() {
    let Some((home, game)) = game() else {
        return;
    };
    let (path, books) = as_if_ours(&game.join("month-11.gms"), 2);
    let mut session = session(&home, &path);
    fs::remove_file(&path).expect("removed");
    // The player has no train, so nothing is added.
    let month = session.date().expect("a date");
    while session.date().is_some_and(|date| date.year == month.year) {
        session.step_ticks(60);
    }
    assert_eq!(session.hauled(None, NOW), Some(0.0));
    let ever = session.hauled(None, EVER).unwrap();
    assert!((ever - f64::from(books.loads.this_year)).abs() < 1e-3);
    // Its first year with a speed is taken whole.
    let first = f64::from(books.haste[0].sped) / f64::from(books.haste[0].miles);
    assert!((session.speed(TrainClass::All, EVER).unwrap() - first).abs() < 1e-3);
    assert_eq!(session.speed(TrainClass::All, NOW), Some(0.0));
}

#[test]
fn the_other_companies_go_on_from_theirs() {
    let Some((home, game)) = game() else {
        return;
    };
    let save = game.join("month-11.gms");
    let session = session(&home, &save);
    let bytes = fs::read(&save).expect("the save");
    let records = companies::read(&bytes).expect("companies").records;
    let saved: Vec<_> = records.iter().filter_map(Finance::read).collect();
    let mut hauled = 0;
    for one in session.rivals() {
        let books = saved.iter().find(|books| books.id == one.id).unwrap();
        for (now, then) in [
            (one.books.loads, books.loads),
            (one.books.express_loads, books.express_loads),
            (one.books.freight_loads, books.freight_loads),
        ] {
            assert!(
                (now.this_year - then.this_year).abs() < 1e-3,
                "{}",
                one.name
            );
            assert!(
                (now.lifetime() - then.lifetime()).abs() < 1e-3,
                "{}",
                one.name
            );
        }
        hauled += usize::from(books.loads.this_year > 0.0);
    }
    assert_eq!(hauled, 3);
}

/// The towns' sums of a save, by their ids.
fn towns(save: &Path) -> BTreeMap<u16, f64> {
    let bytes = fs::read(save).expect("the save");
    let records = rt3_kit::cities::read(&bytes).expect("towns").records;
    let all = records.iter();
    all.map(|one| (one.slot as u16, one.loads_last_year().expect("a sum")))
        .collect()
}

/// A rival values a town by what it made and used in the last full year. The save has that,
/// and the year so far: played over New Year the towns come to the original's next sums.
#[test]
fn the_towns_go_on_from_their_sums() {
    let Some((home, game)) = game() else {
        return;
    };
    let mut session = session(&home, &game.join("month-11.gms"));
    let ours = |session: &Session| {
        let freight = session.freight().expect("freight");
        freight.town_loads().expect("they are kept").clone()
    };
    let before = towns(&game.join("month-11.gms"));
    assert_eq!(ours(&session), before);
    assert!(before.values().filter(|loads| **loads > 0.0).count() > 70);
    while session.date().is_some_and(|date| date.year == 1850) {
        session.step_ticks(1);
    }
    let after = towns(&game.join("month-12.gms"));
    let (ours, mut apart, mut all) = (ours(&session), 0.0, 0.0);
    for (id, theirs) in &after {
        let one = ours.get(id).copied().unwrap_or_default();
        apart += (one - theirs).abs();
        all += theirs;
    }
    println!(
        "{apart:.1} of {all:.1}, before {:.1}",
        before.values().sum::<f64>()
    );
    assert!(all > 900.0 && apart < all / 50.0, "{apart} of {all}");
}
