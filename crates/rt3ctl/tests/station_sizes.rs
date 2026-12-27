//! Stations of three sizes for the player, and making one larger
//! (`docs/evidence/station-sizes-v1.md`). Needs `RT3_HOME`.

use std::path::{Path, PathBuf};

use engine::session::{Refusal, Session, SessionOrder, StationSize};
use engine::track::{distance, StationRefusal};
use rt3ctl::session_cmd::{new_map_session, run, Action, SessionCommand, SessionStore};

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the sizes of stations");
    }
    home
}

fn game(home: &Path) -> Session {
    new_map_session(home, "Louisiana", 600, 7, true).expect("a game")
}

/// The nearest place to a town where a station can stand.
fn site(session: &Session, town: &str) -> [f64; 2] {
    let places = session.places();
    let centre = places.iter().find(|one| one.name == town).unwrap().at;
    let steps = (-20..=20).flat_map(|x| (-20..=20).map(move |z| [x, z]));
    let points = steps.map(|by| by.map(|by| f64::from(by) * 23.0));
    let mut points: Vec<[f64; 2]> = points
        .map(|[x, z]| [centre[0] + x, centre[1] + z])
        .collect();
    points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
    let fits = |at: &[f64; 2]| session.check_trackside_station(*at, 0.0).is_ok();
    points.into_iter().find(fits).expect("a site")
}

fn build(session: &mut Session, at: [f64; 2], size: StationSize) -> Result<usize, Refusal> {
    let order = SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size,
    };
    session.apply(order)?;
    Ok(session.built_stations().last().expect("built").id)
}

fn cells(session: &Session, station: usize) -> Vec<usize> {
    session.freight().expect("freight").stop_cells(station)
}

/// $50,000, $100,000 and $200,000 as the original's files have it, and further with each.
#[test]
fn a_larger_station_costs_more_and_reaches_further() {
    let Some(home) = home() else {
        return;
    };
    let new = game(&home);
    let at = site(&new, "Houston");
    let mut reached = Vec::new();
    for (size, price) in StationSize::ALL.into_iter().zip([50e3, 100e3, 200e3]) {
        let mut session = new.clone();
        assert_eq!(session.station_price(size), Some(price));
        let cash = session.player().cash;
        let id = build(&mut session, at, size).expect("built");
        assert_eq!(cash - session.player().cash, price);
        assert_eq!(session.built_stations()[0].size, size.index());
        assert_eq!(session.assets().stations, price);
        reached.push(cells(&session, id));
        // An undo gives back all of it.
        session
            .apply(SessionOrder::RemoveLastBuild)
            .expect("undone");
        assert_eq!(session.player().cash, cash);
        assert!(session.built_stations().is_empty());
    }
    assert!(reached[0].len() < reached[1].len() && reached[1].len() < reached[2].len());
    assert_eq!(reached[2].len(), 25);
}

/// The full price of the new size, nothing back for the old one (`0x0040dc40`); then it is
/// what a station built so is.
#[test]
fn a_station_is_made_larger_at_the_full_price() {
    let Some(home) = home() else {
        return;
    };
    let new = game(&home);
    let at = site(&new, "Houston");
    let mut session = new.clone();
    let id = build(&mut session, at, StationSize::Small).expect("built");
    let enlarge = |size| SessionOrder::EnlargeStation { station: id, size };
    let refused = |session: &Session, order: SessionOrder| {
        let mut tried = session.clone();
        let refusal = tried.apply(order).expect_err("refused");
        assert_eq!(tried.state_digest(), session.state_digest());
        refusal
    };
    assert_eq!(
        refused(&session, enlarge(StationSize::Small)),
        Refusal::Station(StationRefusal::NotLarger)
    );
    let order = SessionOrder::EnlargeStation {
        station: 7,
        size: StationSize::Large,
    };
    assert_eq!(
        refused(&session, order),
        Refusal::Station(StationRefusal::NoSuchStation { station: 7 })
    );
    let cash = session.player().cash;
    session.apply(enlarge(StationSize::Large)).expect("larger");
    assert_eq!(cash - session.player().cash, 200e3);
    assert_eq!(session.assets().stations, 250e3);
    assert_eq!(
        refused(&session, enlarge(StationSize::Medium)),
        Refusal::Station(StationRefusal::NotLarger)
    );
    let mut large = new.clone();
    let same = build(&mut large, at, StationSize::Large).expect("built");
    assert_eq!(cells(&session, id), cells(&large, same));
    // The same orders give the same game.
    session.step_ticks(90);
    let again = Session::replay(new, session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn a_size_the_company_cannot_pay_is_refused() {
    let Some(home) = home() else {
        return;
    };
    let mut session = game(&home);
    let price = session.station_price(StationSize::Large).unwrap();
    // Small ones made large take the money until there is less than one more costs.
    let mut towns = ["Houston", "Beaumont", "Austin", "New Orleans", "St. Louis"].into_iter();
    let refused = loop {
        let at = site(&session, towns.next().expect("the money ends first"));
        let station = build(&mut session, at, StationSize::Small).expect("built");
        let cash = session.player().cash;
        let order = SessionOrder::EnlargeStation {
            station,
            size: StationSize::Large,
        };
        match session.apply(order) {
            Ok(()) => assert!(cash >= price),
            Err(refused) => {
                assert!(cash < price && session.player().cash == cash);
                break refused;
            }
        }
    };
    assert!(
        matches!(refused, Refusal::Station(StationRefusal::TooExpensive(_))),
        "{refused:?}"
    );
}

/// A small station's order is written as it was before there were others, and any other says
/// its size. The pair opens again to the same game.
#[test]
fn the_log_names_a_size_that_is_not_small() {
    let Some(home) = home() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3ctl-sizes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = || ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let [checkpoint, log] = files();
    let _ = run(SessionCommand {
        checkpoint,
        log,
        path: Some(home.clone()),
        json: false,
        action: Action::InitMap {
            map: "Louisiana".to_string(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let open = || {
        let [checkpoint, log] = files();
        SessionStore::open(checkpoint, log, Some(home.clone()))
            .map_err(|refusal| refusal.to_string())
            .expect("opens")
    };
    let mut opened = open();
    let session = &mut opened.session;
    for (town, size) in [
        ("Houston", StationSize::Small),
        ("Beaumont", StationSize::Medium),
    ] {
        let at = site(session, town);
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size,
        };
        session.apply(order.clone()).expect("applied");
        let kept = opened.store.commit(session, &order);
        kept.map_err(|refusal| refusal.to_string()).expect("kept");
    }
    let first = session.built_stations()[0].id;
    let order = SessionOrder::EnlargeStation {
        station: first,
        size: StationSize::Large,
    };
    session.apply(order.clone()).expect("applied");
    let kept = opened.store.commit(session, &order);
    kept.map_err(|refusal| refusal.to_string()).expect("kept");
    let digest = session.state_digest();
    drop(opened);
    let text = std::fs::read_to_string(&files()[1]).unwrap();
    let lines: Vec<&str> = text.lines().skip(1).collect();
    assert!(!lines[0].contains("size"), "{}", lines[0]);
    assert!(
        lines[1].contains(r#""heading":0.0,"size":"medium""#),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains(r#""enlarge-station":{"size":"large""#),
        "{}",
        lines[2]
    );
    let again = open();
    assert_eq!(again.session.state_digest(), digest);
    let sizes: Vec<usize> = again
        .session
        .built_stations()
        .iter()
        .map(|one| one.size)
        .collect();
    assert_eq!(sizes, [2, 1]);
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whoever looks at the freight changes nothing: a railway with trains, over two years' ends
/// and the map's events, looked at after every tick and never. No input of a sweep may hang
/// on where a stretch of it begins.
#[test]
fn a_game_that_is_looked_at_every_day_is_the_same() {
    let Some(home) = home() else {
        return;
    };
    let mut session = game(&home);
    for (town, size) in [
        ("Beaumont", StationSize::Medium),
        ("Houston", StationSize::Small),
    ] {
        let at = site(&session, town);
        build(&mut session, at, size).expect("built");
    }
    let way = rt3ctl::session_cmd::route_order(&session, 1, 2).expect("a way");
    session.apply(way).expect("laid");
    let ids: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    for (train, stops) in [(1, vec![ids[0], ids[1]]), (2, vec![ids[1], ids[0]])] {
        let order = SessionOrder::BuyTrain {
            locomotive: "American 4-4-0 Loco".to_string(),
            cars: vec!["Boxcar".to_string(); 8],
        };
        session.apply(order).expect("bought");
        let order = SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 5,
        };
        session.apply(order).expect("sent");
    }
    let play = |looks: bool| {
        let mut session = session.clone();
        let mut enlarged = false;
        while session.month() < 40 {
            session.step();
            if looks {
                drop(session.freight());
            }
            if let Some(event) = session.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                session.apply(answer).expect("an answer");
            }
            // A station that grows on the way.
            if session.month() == 13 && !enlarged {
                enlarged = true;
                let order = SessionOrder::EnlargeStation {
                    station: ids[1],
                    size: StationSize::Medium,
                };
                session.apply(order).expect("larger");
            }
        }
        assert!(session.player().revenue > 0.0);
        session.state_digest()
    };
    assert_eq!(play(true), play(false));
}
