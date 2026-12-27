//! Stations on track that is there, and a railway's first track (#353).

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{
    Place, Refusal, Session, SessionOrder, SessionRules, UndoRefusal, BUILT_STATION_BASE,
};
use engine::track::{
    distance, station_on_track, BuildTrackPath, Footprint, Join, Provenance, StationRefusal,
    TrackSite, WorldPoint, STATION_TRACK_OFFSET,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const FIRST: usize = BUILT_STATION_BASE;

fn session() -> Session {
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 60,
            cols: 60,
            heights: vec![10.0; 3600],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 1,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 48,
        seed: 1,
        company: CompanyRules {
            initial_cash: 1_000_000.0,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    let place = |name: &str, at| Place {
        name: name.to_string(),
        at,
    };
    Session::from_map(world, 1840, rules)
        .unwrap()
        .with_track_site(TrackSite {
            footprints: vec![Footprint {
                slot: 7,
                building_type: "House".to_string(),
                provenance: Provenance::Declared,
                polygon: engine::site::rectangle([2500.0, 940.0], 0.0, [30.0, 30.0]),
            }],
            stations: Vec::new(),
        })
        .unwrap()
        .with_places(vec![
            place("Alpha", [1000.0, 1000.0]),
            place("Beta", [4000.0, 1000.0]),
        ])
        .unwrap()
}

fn track(points: Vec<WorldPoint>, joins: [Option<Join>; 2]) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath { points, joins })
}

fn stand(path: usize, x: f64, flipped: bool) -> SessionOrder {
    SessionOrder::BuildStationOnTrack {
        path,
        at: [x, 1000.0],
        flipped,
        size: Default::default(),
    }
}

/// A straight line with nothing on it: the railway's first track.
fn line() -> Session {
    let mut session = session();
    session
        .apply(track(vec![[800.0, 1000.0], [4400.0, 1000.0]], [None, None]))
        .expect("the first track joins nothing");
    session
}

fn buy(session: &mut Session, stops: Vec<usize>) {
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        })
        .unwrap();
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops,
            dwell_ticks: 2,
        })
        .expect("stations on one line");
}

fn station_refusal(session: &mut Session, order: SessionOrder) -> StationRefusal {
    match session.apply(order).unwrap_err() {
        Refusal::Station(refusal) => refusal,
        other => panic!("{other:?}"),
    }
}

/// Only the first track is free of the rule that track joins the railway.
#[test]
fn only_the_first_track_joins_nothing() {
    let mut session = line();
    let second = track(vec![[800.0, 2000.0], [1400.0, 2000.0]], [None, None]);
    assert_eq!(
        session.apply(second.clone()).unwrap_err().name(),
        "Unconnected"
    );
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session.apply(second).expect("it is the first again");
}

/// Track first, then a station at each town: a train runs between them and
/// the log replays.
#[test]
fn a_train_runs_between_stations_put_on_track() {
    let mut session = line();
    let before = session.network().paths()[0].clone();
    session.apply(stand(0, 1000.0, false)).unwrap();
    session.apply(stand(0, 4000.0, true)).unwrap();
    // The line is the same, with a point where each train stops.
    let points = &session.network().paths()[0];
    assert_eq!(
        points,
        &[before[0], [1000.0, 1000.0], [4000.0, 1000.0], before[1]]
    );
    // The buildings stand on either side, clear of it, facing it.
    let [a, b] = [0, 1].map(|index| session.built_stations()[index].clone());
    assert_eq!(
        (a.serves.clone(), b.serves.clone()),
        (vec!["Alpha".to_string()], vec!["Beta".to_string()])
    );
    assert!(
        (a.at[1] - (1000.0 - STATION_TRACK_OFFSET)).abs() < 1e-9,
        "{:?}",
        a.at
    );
    assert!(
        (b.at[1] - (1000.0 + STATION_TRACK_OFFSET)).abs() < 1e-9,
        "{:?}",
        b.at
    );
    assert_eq!(session.station_places().len(), 2);
    buy(&mut session, vec![FIRST, FIRST + 1]);
    let (path, _) = session.player_route().unwrap();
    assert!((path.length() - 3000.0).abs() < 1e-6);
    session.step_ticks(400);
    assert!(session.player().trips >= 1);
    let replayed = Session::replay(self::session(), session.orders(), 400).unwrap();
    assert_eq!(replayed.state_digest(), session.state_digest());
}

/// A station put on the line of a running train, and taken back, leaves the
/// train its route; a station the train calls at stays.
#[test]
fn a_running_train_keeps_its_route() {
    let mut session = line();
    session.apply(stand(0, 1000.0, false)).unwrap();
    session.apply(stand(0, 4000.0, false)).unwrap();
    buy(&mut session, vec![FIRST, FIRST + 1]);
    session.step_ticks(40);
    let mut alone = session.clone();
    let network = session.network().clone();
    session.apply(stand(0, 2000.0, true)).unwrap();
    assert!(session.player_route().is_some());
    assert_ne!(session.network(), &network);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!(session.network(), &network);
    assert_eq!(session.built_stations().len(), 2);
    session.step_ticks(300);
    alone.step_ticks(300);
    assert_eq!(session.player(), alone.player(), "the same trips");
    assert_eq!(
        session.apply(SessionOrder::RemoveLastBuild),
        Err(Refusal::Undo(UndoRefusal::TrainOnTrack { train: 1 }))
    );
    // A new station on the way becomes a stop of a new schedule.
    session.apply(stand(0, 2000.0, true)).unwrap();
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![FIRST, FIRST + 2, FIRST + 1],
            dwell_ticks: 2,
        })
        .unwrap();
    let (_, schedule) = session.player_route().unwrap();
    assert!((schedule.stops[1].distance - 1000.0).abs() < 1e-6);
}

/// Undo goes back through track, stations on it and stations with their own
/// in the order they were built.
#[test]
fn undo_goes_back_in_build_order() {
    let mut session = session()
        .with_prices(Prices::new(
            50_000.0,
            vec![LocomotivePrice {
                name: "Planet Loco".to_string(),
                price: 10_000.0,
                upkeep: 6_000.0,
            }],
        ))
        .unwrap();
    let end = |path, end| Some(Join::CommittedEnd { path, end });
    let orders = [
        track(vec![[800.0, 1000.0], [3000.0, 1000.0]], [None, None]),
        stand(0, 1000.0, false),
        SessionOrder::BuildTracksideStation {
            at: [4000.0, 1000.0 - STATION_TRACK_OFFSET],
            heading: 0.0,
            size: Default::default(),
        },
        track(
            vec![[3000.0, 1000.0], [3880.0, 1000.0]],
            [end(0, 1), end(1, 0)],
        ),
        stand(2, 3400.0, true),
    ];
    let state = |session: &Session| {
        (
            session.network().clone(),
            session.track_site().clone(),
            session.built_stations().to_vec(),
            session.player().cash.round(),
            session.yearly_upkeep().round(),
        )
    };
    let mut seen = vec![state(&session)];
    for order in orders {
        session.apply(order).unwrap();
        seen.push(state(&session));
    }
    assert_eq!(session.yearly_upkeep().round(), {
        (0.05 * (150_000.0 + 70.0 * (2200.0 + 880.0_f64))).round()
    });
    while seen.pop().is_some() && !seen.is_empty() {
        session.apply(SessionOrder::RemoveLastBuild).unwrap();
        assert_eq!(state(&session), *seen.last().unwrap());
    }
    assert!(session.apply(SessionOrder::RemoveLastBuild).is_err());
}

/// The places a station cannot take on track.
#[test]
fn a_site_on_track_is_checked_as_any_other() {
    let mut session = line();
    session.apply(stand(0, 1000.0, false)).unwrap();
    let digest = session.state_digest();
    // Off the line, at its very end, on no path.
    let off = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [2000.0, 1001.0],
        flipped: false,
        size: Default::default(),
    };
    assert_eq!(
        station_refusal(&mut session, off),
        StationRefusal::NotOnTrack
    );
    for order in [stand(0, 810.0, false), stand(5, 2000.0, false)] {
        assert_eq!(
            station_refusal(&mut session, order),
            StationRefusal::NotOnTrack
        );
    }
    // Over another station, and over a house on one side but not the other.
    assert_eq!(
        station_refusal(&mut session, stand(0, 1050.0, false)),
        StationRefusal::OverlapsStation { slot: FIRST }
    );
    assert!(matches!(
        station_refusal(&mut session, stand(0, 2500.0, false)),
        StationRefusal::OverlapsBuilding { slot: 7, .. }
    ));
    assert_eq!(session.state_digest(), digest);
    session
        .apply(stand(0, 2500.0, true))
        .expect("the other side");
    session
        .apply(stand(0, 1050.0, true))
        .expect("across the line");
}

/// A spot is the nearest point of the line, not too near its ends; the
/// building of either side is one offset from it. A station's own track gives
/// none.
#[test]
fn a_spot_is_on_the_line_and_clear_of_its_ends() {
    let mut session = line();
    let network = session.network();
    let spot = network.spot_near([2000.0, 1060.0]).unwrap();
    assert_eq!((spot.path, spot.at), (0, [2000.0, 1000.0]));
    assert_eq!(
        network.spot_near([4500.0, 1000.0]).unwrap().at,
        [4360.0, 1000.0]
    );
    for flipped in [false, true] {
        let (at, _) = station_on_track(&spot, flipped);
        assert!((distance(at, spot.at) - STATION_TRACK_OFFSET).abs() < 1e-9);
    }
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session
        .apply(SessionOrder::BuildTracksideStation {
            at: [2000.0, 2000.0],
            heading: 0.0,
            size: Default::default(),
        })
        .unwrap();
    assert_eq!(session.network().spot_near([2000.0, 2050.0]), None);
}

/// Track goes on from the ends of the line a station stands on.
#[test]
fn a_line_goes_on_from_its_ends_past_its_stations() {
    let mut session = line();
    session.apply(stand(0, 1000.0, false)).unwrap();
    let ends: Vec<_> = session.line_ends(FIRST).iter().map(|end| end.0).collect();
    assert_eq!(ends, [[800.0, 1000.0], [4400.0, 1000.0]]);
    let more = track(
        vec![[4400.0, 1000.0], [5000.0, 1000.0]],
        [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
    );
    session.apply(more).unwrap();
    let ends: Vec<_> = session.line_ends(FIRST).iter().map(|end| end.0).collect();
    assert_eq!(ends, [[800.0, 1000.0], [5000.0, 1000.0]]);
}
