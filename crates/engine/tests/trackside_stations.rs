//! Trackside stations (#353): a station brings its own track beside the
//! building, as the original's do, and the player's track joins either end.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::route::find_route_between;
use engine::session::{Place, Refusal, Session, SessionOrder, SessionRules, BUILT_STATION_BASE};
use engine::track::{
    distance, station_polygon, station_track, turn_degrees, BuildTrackPath, Footprint, Join,
    Provenance, StationRefusal, TrackSite, WorldPoint, STATION_TRACK_HALF_LENGTH,
    STATION_TRACK_OFFSET,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const SIZE: usize = 60;
const A: WorldPoint = [1000.0, 1000.0];
const B: WorldPoint = [2500.0, 1000.0];
const C: WorldPoint = [4000.0, 1000.0];
const FIRST: usize = BUILT_STATION_BASE;

/// Land at height 10, with water around the corner at (3680, 1840) and a
/// house at (3000, 1500).
fn session() -> Session {
    let mut heights = vec![10.0; SIZE * SIZE];
    heights[20 * SIZE + 40] = 0.0;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: SIZE,
            cols: SIZE,
            heights,
            nan_cells: 0,
            zero_cells: 1,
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
            initial_cash: 250_000.0,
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
                polygon: engine::site::rectangle([3000.0, 1500.0], 0.0, [46.0, 46.0]),
            }],
            stations: Vec::new(),
        })
        .unwrap()
        .with_places(vec![place("Alpha", A), place("Beta", B), place("Gamma", C)])
        .unwrap()
}

fn station(at: WorldPoint, heading: f64) -> SessionOrder {
    SessionOrder::BuildTracksideStation {
        at,
        heading,
        size: Default::default(),
    }
}

fn end(path: usize, end: u8) -> Option<Join> {
    Some(Join::CommittedEnd { path, end })
}

fn track(points: Vec<WorldPoint>, joins: [Option<Join>; 2]) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath { points, joins })
}

/// Three stations in a row, their tracks joined end to end, and a train.
fn line() -> Session {
    let mut session = session();
    for at in [A, B, C] {
        session.apply(station(at, 0.0)).unwrap();
    }
    let [a, b, c] = [A, B, C].map(|at| station_track(at, 0.0));
    session
        .apply(track(vec![a[2], b[0]], [end(0, 1), end(1, 0)]))
        .expect("from the first station's track to the second's");
    session
        .apply(track(vec![b[2], c[0]], [end(1, 1), end(2, 0)]))
        .expect("on from the second station's other end");
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        })
        .unwrap();
    session
}

/// The track lies parallel to the building, on its local +Z side and clear
/// of it, at every heading the tool gives.
#[test]
fn a_station_has_its_track_beside_the_building() {
    for step in 0..8 {
        let heading = f64::from(step) * std::f64::consts::FRAC_PI_4;
        let mut session = session();
        session.apply(station(B, heading)).unwrap();
        assert_eq!(session.network().paths(), [station_track(B, heading)]);
        assert!(session.track_site().stations.is_empty());
        let [behind, middle, ahead] = station_track(B, heading);
        let (sin, cos) = heading.sin_cos();
        let local = |p: WorldPoint| {
            let d = [p[0] - B[0], p[1] - B[1]];
            [d[0] * cos - d[1] * sin, d[0] * sin + d[1] * cos]
        };
        for (point, along) in [
            (behind, -STATION_TRACK_HALF_LENGTH),
            (middle, 0.0),
            (ahead, STATION_TRACK_HALF_LENGTH),
        ] {
            let [x, z] = local(point);
            assert!((x - along).abs() < 1e-9, "{heading}: {x}");
            assert!((z - STATION_TRACK_OFFSET).abs() < 1e-9, "{heading}: {z}");
        }
        let polygon = station_polygon(B, heading);
        assert!(!engine::track::segment_crosses_polygon(
            behind, ahead, &polygon
        ));
    }
}

/// A train runs the whole line: it stops beside the buildings, passes the
/// middle station, and the log replays to the same state.
#[test]
fn a_line_runs_on_through_a_station_and_a_train_stops_beside_each() {
    let mut session = line();
    let stops = vec![FIRST, FIRST + 1, FIRST + 2];
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops,
            dwell_ticks: 2,
        })
        .expect("one chain holds all three stations");
    let (path, schedule) = session.player_route().unwrap();
    let start = path.points[0];
    let middle = station_track(A, 0.0)[1];
    assert_eq!([start[0], start[1]], middle);
    assert!((schedule.stops[1].distance - 1500.0).abs() < 1e-6);
    assert!((path.length() - 3000.0).abs() < 1e-6);
    session.step_ticks(600);
    assert!(session.player().trips >= 1);
    let replayed = Session::replay(self::session(), session.orders(), 600).unwrap();
    assert_eq!(replayed.state_digest(), session.state_digest());
}

/// A station alone is no stop: its track leads nowhere yet.
#[test]
fn a_station_is_a_stop_once_track_joins_it() {
    let mut session = session();
    session.apply(station(A, 0.0)).unwrap();
    assert!(session.station_places().is_empty());
    let from = station_track(A, 0.0)[2];
    session
        .apply(track(vec![from, [1500.0, 1200.0]], [end(0, 1), None]))
        .unwrap();
    let places = session.station_places();
    assert_eq!(places.len(), 1);
    assert_eq!((places[0].station, places[0].point), (FIRST, 1));
}

/// Track runs on from a station's track: it may bend there, but not fold
/// back, at the path's start or at its end.
#[test]
fn track_leaves_a_station_the_way_its_track_runs() {
    let mut session = session();
    session.apply(station(A, 0.0)).unwrap();
    session.apply(station(B, 0.0)).unwrap();
    let from = station_track(A, 0.0)[2];
    let refused = |session: &mut Session, order| match session.apply(order).unwrap_err() {
        Refusal::Track(refusal) => refusal.name(),
        other => panic!("{other:?}"),
    };
    let steep = [from[0] + 50.0, from[1] + 200.0];
    assert_eq!(
        refused(&mut session, track(vec![from, steep], [end(0, 1), None])),
        "TooSharp"
    );
    // The same leg as the end of a path that starts at the other station.
    let to = station_track(B, 0.0)[0];
    let above = [to[0] - 50.0, to[1] + 400.0];
    let far = [to[0] - 250.0, to[1] + 800.0];
    let last = track(vec![from, far, above, to], [end(0, 1), end(1, 0)]);
    assert_eq!(refused(&mut session, last), "TooSharp");
    session
        .apply(track(
            vec![from, [from[0] + 200.0, from[1] + 200.0]],
            [end(0, 1), None],
        ))
        .expect("45 degrees is allowed");
}

/// The two ends of one station can be joined to each other since #360, but a
/// path into the middle of its track would be a junction.
#[test]
fn a_station_track_makes_a_loop_and_no_junction() {
    let mut session = session();
    session.apply(station(A, 0.0)).unwrap();
    let [behind, middle, ahead] = station_track(A, 0.0);
    let round = vec![
        ahead,
        [ahead[0] + 200.0, ahead[1]],
        [ahead[0] + 340.0, ahead[1] + 140.0],
        [ahead[0] + 340.0, ahead[1] + 340.0],
        [ahead[0] + 200.0, ahead[1] + 480.0],
        [behind[0] - 200.0, ahead[1] + 480.0],
        [behind[0] - 340.0, ahead[1] + 340.0],
        [behind[0] - 340.0, ahead[1] + 140.0],
        [behind[0] - 200.0, ahead[1]],
        behind,
    ];
    let name = |refusal: Refusal| match refusal {
        Refusal::Track(refusal) => refusal.name(),
        other => panic!("{other:?}"),
    };
    session.apply(station(B, 0.0)).unwrap();
    let mut closed = session.clone();
    closed
        .apply(track(round, [end(0, 1), end(0, 0)]))
        .expect("a loop");
    assert_eq!(closed.chains().len(), 2);
    let from = station_track(B, 0.0)[0];
    let into = session.apply(track(vec![from, middle], [end(1, 0), None]));
    assert_eq!(name(into.unwrap_err()), "JunctionUnsupported");
}

/// The building or the track over water, a building, another station or
/// built track is refused, and nothing changes.
#[test]
fn a_site_is_refused_for_its_track_as_for_its_building() {
    let mut session = session();
    session.apply(station(A, 0.0)).unwrap();
    let digest = session.state_digest();
    let mut refused = |at: WorldPoint, heading: f64| match session.apply(station(at, heading)) {
        Err(Refusal::Station(refusal)) => refusal,
        other => panic!("{at:?}: {other:?}"),
    };
    // Only the track's far end, at (3620, 1750), is in the water.
    let wet = [3500.0, 1750.0 - STATION_TRACK_OFFSET];
    assert_eq!(refused(wet, 0.0), StationRefusal::InWater);
    assert_eq!(refused([100.0, 1000.0], 0.0), StationRefusal::OutsideMap);
    // Only the track crosses the house: the building stands north of it.
    let house = StationRefusal::OverlapsBuilding {
        slot: 7,
        building_type: "House".to_string(),
    };
    assert_eq!(refused([3000.0, 1420.0], 0.0), house);
    assert_eq!(
        refused([1020.0, 1000.0], 0.0),
        StationRefusal::OverlapsStation { slot: FIRST }
    );
    // The building on the first station's track, and track across track.
    let across = StationRefusal::OverlapsTrack { path: 0 };
    assert_eq!(refused([1090.0, 1060.0], 0.0), across);
    let quarter = std::f64::consts::FRAC_PI_2;
    assert_eq!(refused([1040.0, 1130.0], quarter), across);
    assert_eq!(session.state_digest(), digest);
}

/// Undo takes back the last thing built, a station with its track included,
/// and the next station gets the same id.
#[test]
fn undo_takes_a_station_back_with_its_track() {
    let mut session = session();
    session.apply(station(A, 0.0)).unwrap();
    let (network, site) = (session.network().clone(), session.track_site().clone());
    session.apply(station(B, 0.0)).unwrap();
    let both = (session.network().clone(), session.track_site().clone());
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!((session.network(), session.track_site()), (&network, &site));
    assert_eq!(session.built_stations().len(), 1);
    session.apply(station(B, 0.0)).unwrap();
    assert_eq!(session.built_stations()[1].id, FIRST + 1);
    assert_eq!(
        (session.network().clone(), session.track_site().clone()),
        both
    );
    // Track laid since goes first, and the station stays.
    let from = station_track(B, 0.0)[2];
    session
        .apply(track(vec![from, [3200.0, 1200.0]], [end(1, 1), None]))
        .unwrap();
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!(
        (session.network().clone(), session.track_site().clone()),
        both
    );
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert!(session.apply(SessionOrder::RemoveLastBuild).is_err());
    assert!(session.built_stations().is_empty());
}

/// A new station takes no route from a running train, and undoing the
/// station does not either.
#[test]
fn a_station_leaves_a_running_train_alone() {
    let mut session = line();
    session
        .apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![FIRST, FIRST + 2],
            dwell_ticks: 2,
        })
        .unwrap();
    session.step_ticks(20);
    let route = session.player_route().cloned();
    session.apply(station([2500.0, 3000.0], 0.0)).unwrap();
    assert_eq!(session.player_route().cloned(), route);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!(session.player_route().cloned(), route);
}

/// A route between two stations turns within the limit where it leaves the
/// one and where it meets the other, whichever way they face.
#[test]
fn a_route_runs_on_from_both_stations() {
    for (from, to) in [(0, 0), (1, 0), (2, 0), (0, 3), (6, 5), (7, 1)] {
        let mut session = session();
        let turn = |step: i32| f64::from(step) * std::f64::consts::FRAC_PI_4;
        session.apply(station(A, turn(from))).unwrap();
        session.apply(station([2500.0, 2600.0], turn(to))).unwrap();
        let ends = |path| session.network().free_ends(path);
        let (start, stop) = (ends(0)[1], ends(1)[0]);
        let route = find_route_between(
            &session.track_world(),
            start.0,
            Some(start.2),
            stop.0,
            Some(stop.2),
        )
        .expect("open land");
        let points = &route.points;
        let last = points.len() - 1;
        for (at, out, next) in [
            (start.0, start.2, points[1]),
            (stop.0, stop.2, points[last - 1]),
        ] {
            let before = [at[0] - out[0], at[1] - out[1]];
            let degrees = turn_degrees(before, at, next);
            assert!(degrees <= 45.0 + 1e-6, "{from} {to}: {degrees}");
        }
        assert!(distance(points[0], start.0) < 1e-9);
        let order = track(points.clone(), [Some(start.1), Some(stop.1)]);
        session.apply(order).expect("the session takes the route");
    }
}
