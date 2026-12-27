//! A service tower or a maintenance shed counts as a large station for those who choose
//! where to go (`freight` 3, `docs/evidence/income-of-a-line-v1.md`). Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::carriage::FREIGHT_VERSION;
use engine::freight::CELL_UNITS;
use engine::services::Serves;
use engine::session::{SessionOrder, TRAINS_VERSION};
use engine::track::distance;
use rt3ctl::session_cmd::{new_map_session, route_order, SessionStore};

/// A line with a tower and a shed on it as the program of before kept it (024a7a6): two years
/// on it is where that program has it, though new games have the third rules
/// of the freight and the sixth of trains since.
#[test]
fn a_game_kept_with_the_second_rules_of_freight_goes_on_as_it_was() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the kept game with a tower");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3ctl-freight-2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let checkpoint = include_bytes!("../../../tools/fixtures/session-freight-2/checkpoint.json");
    let log = include_bytes!("../../../tools/fixtures/session-freight-2/orders.jsonl");
    let [saved, orders] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    std::fs::write(&saved, checkpoint).unwrap();
    std::fs::write(&orders, log).unwrap();
    let boot: serde_json::Value = serde_json::from_slice(checkpoint).unwrap();
    assert_eq!(boot["boot"]["freight"], 2);
    assert_eq!(boot["boot"]["trains"], 5);
    assert_eq!((FREIGHT_VERSION, TRAINS_VERSION), (3, 6));
    let opened = SessionStore::open(saved, orders, Some(home));
    let mut kept = opened
        .map_err(|refusal| refusal.to_string())
        .expect("the kept pair opens at its saved digest")
        .session;
    assert_eq!(kept.tick(), 90);
    kept.step_ticks(720);
    let digest: String = (kept.state_digest().iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "d594453f09bd546da22da6f4258792231ef0cff6001693b255e27ea901fb3820"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Between two stations 22 terrain cells apart the middle would end the travel between them,
/// so the first tower and the first shed go beside it, as near as they end none; on one of 47
/// cells they go into the middle, as they did.
#[test]
fn a_tower_goes_where_it_ends_no_travel() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping where a tower goes");
        return;
    };
    let new = new_map_session(&home, "Louisiana", 600, 7, true).expect("a game");
    let places = new.places();
    let of = |name: &str| places.iter().find(|one| one.name == name).unwrap().at;
    let (houston, beaumont) = (of("Houston"), of("Beaumont"));
    let whole = distance(houston, beaumont);
    for (away, ends_it) in [(22.0 * CELL_UNITS, true), (whole, false)] {
        let mut session = new.clone();
        let part = away / whole;
        let other = [0, 1].map(|i| houston[i] + (beaumont[i] - houston[i]) * part);
        for near in [houston, other] {
            let steps = (-24..=24).flat_map(|x| (-24..=24).map(move |z| [x, z]));
            let points = steps.map(|by| by.map(|by| f64::from(by) * 23.0));
            let mut points: Vec<[f64; 2]> =
                points.map(|[x, z]| [near[0] + x, near[1] + z]).collect();
            points.sort_by(|a, b| distance(*a, near).total_cmp(&distance(*b, near)));
            let fits = |at: &[f64; 2]| session.check_trackside_station(*at, 0.0).is_ok();
            let at = points.into_iter().find(fits).expect("a site");
            let station = SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            };
            session.apply(station).expect("built");
        }
        let way = route_order(&session, 1, 2).expect("a way");
        session.apply(way).expect("laid");
        let [a, b] = [0, 1].map(|index| session.built_stations()[index].clone());
        let middle = [0, 1].map(|i| (a.at[i] + b.at[i]) / 2.0);
        let parted = session.parted_by(middle).map(|mut pair| {
            pair.sort_unstable();
            pair
        });
        assert_eq!(parted, ends_it.then_some([a.id, b.id]));
        let buy = SessionOrder::BuyTrain {
            locomotive: "American 4-4-0 Loco".to_string(),
            cars: vec!["Boxcar".to_string(); 4],
        };
        session.apply(buy).expect("bought");
        let sent = SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![a.id, b.id],
            dwell_ticks: 5,
        };
        session.apply(sent).expect("sent");
        for serves in Serves::ALL {
            let (spot, flipped) = session.next_service(1, serves).expect("one is wanted");
            let centre = serves.beside(&spot, flipped).0;
            assert_eq!(session.parted_by(centre), None, "{serves:?}");
            // On the long one nothing moves it from the middle.
            let off = distance(spot.at, middle);
            assert!(ends_it || off < 0.1 * away, "{serves:?}: {off} of {away}");
        }
    }
}
