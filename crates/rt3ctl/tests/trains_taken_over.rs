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
