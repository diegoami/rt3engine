//! A train that gets other stops on its way weighs what it has left (`trains` 5, #634). Until
//! then a new one that had not left a stop had no weight at all, and crept to its first stop
//! at a tenth of its speed. Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::session::{Session, SessionOrder, TRAINS_VERSION};
use engine::track::distance;
use rt3ctl::session_cmd::{new_map_session, route_order, SessionStore};

/// What the locomotive of these tests weighs with its tender, in tons.
const ALONE: f64 = 65.0;

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the trains that are sent elsewhere");
    }
    home
}

/// A line from Beaumont to Houston with a train that has no stops yet.
fn line(home: &std::path::Path) -> (Session, [usize; 2]) {
    let mut session = new_map_session(home, "Louisiana", 600, 7, true).expect("a game");
    for town in ["Beaumont", "Houston"] {
        let places = session.places();
        let centre = places.iter().find(|one| one.name == town).unwrap().at;
        let steps = (-20..=20).flat_map(|x| (-20..=20).map(move |z| [x, z]));
        let points = steps.map(|by| by.map(|by| f64::from(by) * 23.0));
        let mut points: Vec<[f64; 2]> = points
            .map(|[x, z]| [centre[0] + x, centre[1] + z])
            .collect();
        points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
        let fits = |at: &[f64; 2]| session.check_trackside_station(*at, 0.0).is_ok();
        let at = points.into_iter().find(fits).expect("a site");
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        };
        session.apply(order).unwrap();
    }
    let way = route_order(&session, 1, 2).expect("a way");
    session.apply(way).unwrap();
    let order = SessionOrder::BuyTrain {
        locomotive: "American 4-4-0 Loco".to_string(),
        cars: vec!["Boxcar".to_string(); 8],
    };
    session.apply(order).unwrap();
    let ids: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    (session, ids.try_into().expect("two stations"))
}

fn send(session: &mut Session, stops: [usize; 2]) {
    let order = SessionOrder::AssignSchedule {
        train: 1,
        stops: stops.to_vec(),
        dwell_ticks: 5,
    };
    session.apply(order).expect("a way");
}

/// The most it goes in so many days, in miles an hour.
fn fastest(session: &mut Session, days: u64) -> f64 {
    (0..days)
        .map(|_| {
            session.step();
            session.pace(1).expect("a train").speed
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_new_train_with_other_stops_goes_to_them_at_its_own_speed() {
    let Some(home) = home() else {
        return;
    };
    let (new, [a, b]) = line(&home);
    for days in [0, 3] {
        let mut session = new.clone();
        send(&mut session, [a, b]);
        session.step_ticks(days);
        send(&mut session, [b, a]);
        // On its way with nothing aboard: the locomotive and its tender alone.
        let pace = session.pace(1).expect("a train");
        assert!(session.aboard().is_empty());
        assert_eq!((pace.deck, pace.weight), (1.0, ALONE), "after {days} days");
        assert_eq!(pace.reach, pace.top);
        let speed = fastest(&mut session, 40);
        assert!(speed > 20.0, "{speed} after {days} days");
    }
}

/// One that is under way with goods loses them as it is sent elsewhere, and their weight.
#[test]
fn a_loaded_train_sent_elsewhere_does_not_drag_what_it_lost() {
    let Some(home) = home() else {
        return;
    };
    let (mut session, [a, b]) = line(&home);
    send(&mut session, [a, b]);
    let mut days = 0;
    while session.aboard().is_empty() || session.pace(1).unwrap().speed < 10.0 {
        session.step();
        days += 1;
        assert!(days < 720, "it carries nothing in two years");
    }
    assert!(session.pace(1).unwrap().weight > ALONE);
    send(&mut session, [b, a]);
    assert!(session.aboard().is_empty());
    assert_eq!(session.pace(1).unwrap().weight, ALONE);
}

/// The smallest case as the program of before kept it (77a688f): the train creeps on as it
/// did, to that program's digests.
#[test]
fn a_game_kept_with_the_fourth_rules_of_trains_goes_on_as_it_was() {
    let Some(home) = home() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3ctl-trains-4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let checkpoint = include_bytes!("../../../tools/fixtures/session-trains-4/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-trains-4/orders.jsonl");
    let [saved, orders] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    std::fs::write(&saved, checkpoint).unwrap();
    std::fs::write(&orders, log).unwrap();
    let boot: serde_json::Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(boot["boot"]["trains"], 4);
    assert_eq!(TRAINS_VERSION, 5);
    let opened = SessionStore::open(saved, orders, Some(home));
    let mut kept = opened
        .map_err(|refusal| refusal.to_string())
        .expect("the kept pair opens at its saved digest")
        .session;
    assert_eq!(kept.tick(), 30);
    let speed = fastest(&mut kept, 90);
    assert!(speed < 5.0, "{speed}");
    let digest: String = (kept.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "ff646f0dc0e0b4f31d2288b00f340d6cae8f9d8e9d7e0eb7d4fff8eccf87ba7a"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
