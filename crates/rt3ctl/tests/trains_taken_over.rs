//! Trains that are there as a game begins, on a map or in a save of the original (`trains` 7):
//! they keep the goods in their cars, their speed and the stop they stand at
//! (`docs/evidence/several-trains-v1.md`). Needs `RT3_HOME`, and the saves theirs.

use std::path::PathBuf;

use engine::session::Session;
use rt3ctl::session_cmd::{new_imported_save_session, new_map_session, SessionStore};

/// The state of the kept game after 60 more ticks, by the program that made it.
const LATER: &str = "d14ad122f0cb022c5f92a138e05462f1affd7318c92c41a7387f159215ef6a38";

/// The same of the game with the seventh rules.
const SEVENTH: &str = "3559573179df71655c6ceada8ab582181d7d46a233e3285c5b7053ec4c46f649";

fn named(variable: &str) -> Option<PathBuf> {
    let path = std::env::var_os(variable).filter(|path| !path.is_empty())?;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    path.exists().then_some(path)
}

fn home() -> Option<PathBuf> {
    let home = named("RT3_HOME");
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the trains that are taken over");
    }
    home
}

fn begun(home: &std::path::Path, variable: &str) -> Option<Session> {
    let Some(save) = named(variable) else {
        eprintln!("{variable} unset; skipping its train");
        return None;
    };
    Some(new_imported_save_session(home, &save, 24, 1).expect("a game from the save"))
}

/// What a train holds: cargo, loads and whole dollars.
fn held(session: &Session) -> Vec<(String, f64, i64)> {
    let train = session.trains()[0].id;
    let lines = session.aboard_train(train).into_iter();
    lines
        .map(|line| {
            (
                line.cargo,
                (line.loads * 1_000.0).round() / 1_000.0,
                line.dollars.round() as i64,
            )
        })
        .collect()
}

/// The first pay of a game, in whole dollars.
fn first_pay(mut session: Session) -> i64 {
    let before = session.player().revenue;
    for _ in 0..240 {
        session.step();
        let paid = session.player().revenue - before;
        if paid > 0.0 {
            return paid.round() as i64;
        }
    }
    panic!("no pay in two months");
}

/// A train a day old, loaded and still at its first station. The values are those of
/// `docs/evidence/train-cargo-v1.md`, less what that day took: 2 × 24,149.91 and 20,826.31.
/// It is paid at the other end and not where it stands.
#[test]
fn a_loaded_train_of_a_save_stands_where_it_stood() {
    let Some(session) = home().and_then(|home| begun(&home, "RT3_MISMATCH_SAVE")) else {
        return;
    };
    let trip = session.trains()[0].trip.expect("a trip").clone();
    assert!(trip.dwelling());
    let has = |cargo: &str, loads, dollars| (cargo.to_string(), loads, dollars);
    assert_eq!(
        held(&session),
        [has("Goods", 1.0, 20_823), has("Meat", 2.0, 48_276)]
    );
    // What the station remembers: a load of each at three quarters of $180,000 and $61,904,
    // their prices at the other end.
    let freight = session.freight().expect("freight");
    let kinds = &freight.map().cargo;
    let from = session.built_stations()[0].id;
    let held: Vec<_> = (kinds.iter().enumerate())
        .filter_map(|(index, kind)| Some((kind.name.as_str(), freight.drawn(from, index)?)))
        .filter(|(_, (draw, _))| *draw > 0.0)
        .collect();
    let of = [("Lumber", (1.0, 135_000.0)), ("Pulpwood", (1.0, 46_428.0))];
    assert_eq!(held, of);
    drop(freight);
    let paid = first_pay(session);
    assert!((65_000..69_099).contains(&paid), "{paid}");
}

/// One on its way, at 14 miles an hour and 33 pieces of track from its last station.
#[test]
fn a_train_of_a_save_on_its_way_brings_its_goods() {
    let Some(session) = home().and_then(|home| begun(&home, "RT3_TRACK_SAVE")) else {
        return;
    };
    let trip = session.trains()[0].trip.expect("a trip").clone();
    assert!(!trip.dwelling() && trip.movement.speed > 0.0);
    let has = |cargo: &str, loads, dollars| (cargo.to_string(), loads, dollars);
    assert_eq!(
        held(&session),
        [has("Cotton", 0.501, 7_254), has("Lumber", 0.867, 11_387)]
    );
    let paid = first_pay(session);
    assert!((18_000..18_641).contains(&paid), "{paid}");
}

/// Poland's three trains are on their way as the map begins. Those that are on ours too go on
/// at their speed.
#[test]
fn a_moving_train_of_a_map_goes_on_at_its_speed() {
    let Some(home) = home() else {
        return;
    };
    let session = new_map_session(&home, "Poland", 24, 7, true).expect("a game");
    let trains = session.trains();
    assert_eq!(trains.len(), 3);
    let speeds: Vec<f64> = (trains.iter())
        .map(|train| train.trip.expect("a trip").movement.speed)
        .collect();
    // The first is on a way this engine does not take to its stop, and begins at its first.
    assert_eq!(speeds[0], 0.0);
    // 28.6 and 61.8 miles an hour.
    assert!(
        (speeds[2] / speeds[1] - 61.8 / 28.6).abs() < 0.01,
        "{speeds:?}"
    );
}

/// The same game as the program of before kept it (bd15790): its trains set off from a stand,
/// to that program's digests.
#[test]
fn a_game_kept_with_the_sixth_rules_of_trains_goes_on_as_it_was() {
    let Some(home) = home() else {
        return;
    };
    let checkpoint = include_bytes!("../../../tools/fixtures/session-trains-6/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-trains-6/orders.jsonl");
    goes_on_as_it_was(home, 6, (checkpoint, log), LATER);
}

/// And as the next program kept it (8cbd1af): its trains stand where they have nothing to do.
#[test]
fn a_game_kept_with_the_seventh_rules_of_trains_goes_on_as_it_was() {
    let Some(home) = home() else {
        return;
    };
    let checkpoint = include_bytes!("../../../tools/fixtures/session-trains-7/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-trains-7/orders.jsonl");
    goes_on_as_it_was(home, 7, (checkpoint, log), SEVENTH);
}

fn goes_on_as_it_was(home: PathBuf, version: u32, (checkpoint, log): (&[u8], &[u8]), later: &str) {
    let name = format!("rt3ctl-trains-{version}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let [saved, orders] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    std::fs::write(&saved, checkpoint).unwrap();
    std::fs::write(&orders, log).unwrap();
    let boot: serde_json::Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(boot["boot"]["trains"], version);
    let opened = SessionStore::open(saved, orders, Some(home));
    let mut kept = opened
        .map_err(|refusal| refusal.to_string())
        .expect("the kept pair opens at its saved digest")
        .session;
    kept.step_ticks(60);
    let digest: String = (kept.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(digest, later);
    std::fs::remove_dir_all(dir).unwrap();
}

/// What the trains and stations of a save did before is in the books of the game that goes on
/// from it: each train's accounts, what the stations moved in twelve months, what ran over the
/// track, and what came in by the year. None of it is part of the game's state.
#[test]
fn what_was_earned_before_is_in_the_books() {
    use engine::session::Overlook;
    use rt3_kit::companies::{Hauled, Line};
    let Some(home) = home() else { return };
    let mut booked = 0;
    for variable in ["RT3_TRACK_SAVE", "RT3_MISMATCH_SAVE"] {
        let Some(mut session) = begun(&home, variable) else {
            continue;
        };
        let bytes = std::fs::read(named(variable).expect("the save")).expect("its bytes");
        let saved = rt3_kit::standing::read(&bytes).expect("what stands");
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{variable}: {a} for {b}");
        assert_eq!(session.trains().len(), saved.trains.len());
        for (train, was) in session.trains().iter().zip(&saved.trains) {
            let (last, all) = train.profits.expect("accounts");
            let this = was.years[0].iter().sum::<f64>();
            near(train.operating.expect("an account").profit(), this);
            near(all, this + was.before.iter().sum::<f64>());
            let year = session.date().expect("a date").year as i32;
            assert_eq!(last.is_some(), was.bought < year);
            near(last.unwrap_or(0.0), was.years[1].iter().sum());
            near(train.mean_speed.unwrap_or(was.pace), was.pace);
            booked += usize::from(was.years[0].iter().any(|sum| *sum != 0.0));
        }
        let month = f64::from(session.date().expect("a date").month) - 1.0;
        for (station, was) in session.built_stations().iter().zip(
            // Towers and sheds are records of the same kind.
            saved
                .stations
                .iter()
                .filter(|one| !matches!(one.kind.as_str(), "ServiceTower" | "Maintenance")),
        ) {
            let moved = session.traffic(station.id).expect("what it moved");
            let part = (12.0 - month) / 12.0;
            near(moved.into[0], was.moved[0][0] + was.moved[1][0] * part);
            near(moved.out[1], was.moved[0][3] + was.moved[1][3] * part);
        }
        let ran = saved.pieces.iter().any(|piece| piece.passed > 0.0);
        let track = session.overlook(Overlook::Traffic).track;
        assert_eq!(track.iter().any(|(_, share)| *share < 1.0), ran);
        let (year, books) = session.taken_over().expect("it is from a save");
        assert_eq!(year, session.date().expect("a date").year as i32);
        let paid = [Line::ExpressRevenue, Line::FreightRevenue];
        let paid: f64 = paid.iter().filter_map(|line| books.line(*line, 0)).sum();
        let [loads, _] = books.hauled(Hauled::All, 0).expect("the year's loads");
        assert_eq!(paid > 0.0, loads > 0.0);
        let did = session.haulage(Some(year));
        near(did.loads.iter().sum(), loads);
        let all = session.haulage(None);
        assert!(all.miles[1] >= did.miles[1] && all.breakdowns >= did.breakdowns);

        let state = session.state_digest();
        session.step();
        let mut again = begun(&home, variable).expect("the same game");
        assert_eq!(again.state_digest(), state);
        again.step();
        assert_eq!(again.state_digest(), session.state_digest());
    }
    assert!(booked > 0 || named("RT3_TRACK_SAVE").is_none());
}
