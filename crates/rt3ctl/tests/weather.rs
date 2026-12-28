//! Weather that slows trains (`weather` 1, `docs/evidence/weather-v1.md`) on a map of the
//! installation. Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::session::{Session, SessionOrder, StationSize};
use engine::track::distance;
use rt3ctl::session_cmd::{new_map_session, new_map_session_but_for};

/// *Ireland* with a line between two towns near each other and a train on it.
fn with_a_train(mut session: Session) -> Session {
    let places = session.places().to_vec();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for a in 0..places.len() {
        for b in a + 1..places.len() {
            pairs.push((distance(places[a].at, places[b].at), a, b));
        }
    }
    pairs.retain(|pair| (2_000.0..4_000.0).contains(&pair.0));
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, a, b) in pairs {
        let mut tried = session.clone();
        let mut ends = Vec::new();
        for at in [places[a].at, places[b].at] {
            let sites = (1..8).flat_map(|ring| (0..8).map(move |turn| (ring, turn)));
            let built = sites.into_iter().any(|(ring, turn)| {
                let angle = f64::from(turn) * std::f64::consts::FRAC_PI_4;
                let away = f64::from(ring) * 80.0;
                let order = SessionOrder::BuildTracksideStation {
                    at: [at[0] + angle.cos() * away, at[1] + angle.sin() * away],
                    heading: 0.0,
                    size: StationSize::Small,
                };
                tried.apply(order).is_ok()
            });
            if built {
                ends.push(tried.built_stations().last().expect("built").id);
            }
        }
        let [from, to] = ends[..] else { continue };
        let Ok(way) = tried.way_between(from, to, Default::default()) else {
            continue;
        };
        if tried.apply(SessionOrder::BuildTrackPath(way)).is_err() {
            continue;
        }
        let engine = tried.on_sale().expect("a market")[0].name.clone();
        let orders = [
            SessionOrder::BuyTrain {
                locomotive: engine,
                cars: vec!["Boxcar".to_string(); 4],
            },
            SessionOrder::AssignSchedule {
                train: 1,
                stops: vec![from, to],
                dwell_ticks: 1,
            },
        ];
        if orders.into_iter().all(|order| tried.apply(order).is_ok()) {
            session = tried;
            return session;
        }
    }
    panic!("no line in Ireland");
}

#[test]
fn trains_are_slower_in_storms_and_nothing_else_changes_by_them() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the weather");
        return;
    };
    let clear = new_map_session_but_for(&home, "Ireland", (60, 1), "weather").expect("a game");
    assert!(clear.weather().is_none());
    let weather = new_map_session(&home, "Ireland", 60, 1, true).expect("a game");
    let mut session = with_a_train(weather);
    let mut clear = with_a_train(clear);
    // Each train by its own, where the other one is at the same place of its way.
    let limits = |session: &Session| session.pace(1).map(|pace| (pace.reach, pace.weather));
    let (mut bad, mut fine) = (0, 0);
    while (bad == 0 || fine == 0) && !session.finished() && session.month() < 59 {
        session.step();
        clear.step();
        let weather = session.weather().expect("it has some");
        let slows = if weather.is_bad() { 0.8 } else { 1.0 };
        if let Some((_, by)) = limits(&session) {
            assert_eq!(by, slows, "{}", weather.strength());
            let moves = session.trains()[0]
                .trip
                .is_some_and(|trip| !trip.dwelling());
            if moves {
                bad += usize::from(weather.is_bad());
                fine += usize::from(!weather.is_bad());
            }
        }
        if bad == 0 {
            // Until the first storm the two games are one.
            assert_eq!(
                limits(&clear).map(|one| one.0),
                limits(&session).map(|one| one.0)
            );
        }
    }
    assert!(bad > 0 && fine > 0, "{bad} {fine}");
}
