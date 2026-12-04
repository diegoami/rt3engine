//! Milestone 9 claim C5, slice 3 (#170): `RemoveLastBuild` removes the last
//! path, gives back the route and trip the build cleared, and is refused
//! with `TrainOnTrack` under a dispatched route; the digest and replay cover
//! it.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{
    Refusal, ReplayError, Session, SessionOrder, SessionRules, StationAttachment, TimedOrder,
    UndoRefusal, BUILT_PIECE_BASE,
};
use engine::track::{
    BuildTrackPath, Footprint, Join, Network, Provenance, SnapTarget, TargetKind, TrackSite,
    WorldPoint,
};
use engine::world::World;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::terrain::HeightGrid;
use rt3_kit::typed::CargoType;

/// Corner rows and columns of the synthetic grid (92 units per cell).
const GRID: usize = 40;

/// Stations A (0) and B (1), unattached, with their connection points.
const A0: WorldPoint = [552.0, 1000.0];
const A1: WorldPoint = [648.0, 1000.0];
const B0: WorldPoint = [1552.0, 1000.0];
const B1: WorldPoint = [1648.0, 1000.0];
/// A free point between the stations, north of the house.
const V: WorldPoint = [1100.0, 1150.0];
/// The saved chain's end: piece 3, at z = 2000.
const CHAIN_END: WorldPoint = [1090.0, 2000.0];
/// The centre of the footprint drawn at heading 30°.
const ROTATED_AT: WorldPoint = [1400.0, 1600.0];

/// Land at height 10, water in columns 0–2 (x below 276 counts as water by
/// the triangle rule), and a slope rising 20 per cell north of row 29.
fn terrain(size: usize) -> HeightGrid {
    let mut heights = Vec::with_capacity(size * size);
    for row in 0..size {
        for col in 0..size {
            heights.push(if col <= 2 {
                0.0
            } else if row >= 30 && size == GRID {
                10.0 + (row - 29) as f32 * 20.0
            } else {
                10.0
            });
        }
    }
    HeightGrid {
        offset: 0,
        rows: size,
        cols: size,
        nan_cells: 0,
        zero_cells: heights.iter().filter(|height| **height == 0.0).count(),
        heights,
    }
}

fn world(size: usize) -> World {
    World {
        map_name: "synthetic".to_string(),
        terrain: terrain(size),
        city_records: 0,
        building_records: 3,
        cargo: vec![CargoType {
            name: "Coal".to_string(),
            price: 100.0,
            factor: 0.2,
            category: 0,
            icon: 0,
            car_type: "Boxcar".to_string(),
            index: 0,
        }],
    }
}

/// The saved chain: pieces 0–3 from x = 1000 to 1090 at z = 2000.
fn path() -> Path {
    let pieces = (0..4)
        .map(|index| TrackPiece {
            origin: [1000.0 + 30.0 * index as f32, 2000.0, 0.0],
        })
        .collect();
    Path::from_graph(&TrackGraph::from_pieces(pieces)).expect("path")
}

fn schedule(path: &Path) -> Schedule {
    let stop = |slot: usize, distance: f64, dwell_ticks: u64| Stop {
        station: Station {
            slot,
            label: format!("S{slot}"),
        },
        distance,
        dwell_ticks,
    };
    Schedule::new(
        vec![stop(0, 0.0, 2), stop(1, path.length(), 0)],
        path.length(),
    )
    .expect("schedule")
}

fn rules() -> SessionRules {
    SessionRules {
        ticks_per_month: 50,
        months: 24,
        seed: 7,
        company: CompanyRules::default(),
        policy: CompetitorPolicy {
            start_tick: 10,
            interval_ticks: 10,
        },
    }
}

fn rectangle(centre: WorldPoint, half_x: f64, half_z: f64) -> Vec<WorldPoint> {
    vec![
        [centre[0] - half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] - half_z],
        [centre[0] + half_x, centre[1] + half_z],
        [centre[0] - half_x, centre[1] + half_z],
    ]
}

/// The rectangle with half-extents 80 × 10 turned to heading `h` degrees,
/// its long side along `local_x_axis(h) = (cos h, −sin h)` (design
/// section 2).
fn turned(centre: WorldPoint, degrees: f64) -> Vec<WorldPoint> {
    let h = degrees.to_radians();
    let axis = [h.cos(), -h.sin()];
    let across = [h.sin(), h.cos()];
    [(-80.0, -10.0), (80.0, -10.0), (80.0, 10.0), (-80.0, 10.0)]
        .iter()
        .map(|(s, t)| {
            [
                centre[0] + s * axis[0] + t * across[0],
                centre[1] + s * axis[1] + t * across[1],
            ]
        })
        .collect()
}

fn footprint(slot: usize, building_type: &str, polygon: Vec<WorldPoint>) -> Footprint {
    Footprint {
        slot,
        building_type: building_type.to_string(),
        provenance: Provenance::Declared,
        polygon,
    }
}

fn station_point(at: WorldPoint, station: usize, point: u8) -> SnapTarget {
    SnapTarget {
        at,
        kind: TargetKind::StationPoint { station, point },
    }
}

/// The site: both stations' footprints and points, a house between them,
/// and the depot at `ROTATED_AT` turned to `heading` degrees.
fn site(heading: f64) -> TrackSite {
    TrackSite {
        footprints: vec![
            footprint(
                1,
                "VictorianStationSml",
                rectangle([600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(
                2,
                "VictorianStationSml",
                rectangle([1600.0, 1000.0], 40.0, 20.0),
            ),
            footprint(9, "House", rectangle([1100.0, 1000.0], 50.0, 50.0)),
            footprint(12, "Depot", turned(ROTATED_AT, heading)),
        ],
        stations: vec![
            station_point(A0, 0, 0),
            station_point(A1, 0, 1),
            station_point(B0, 1, 0),
            station_point(B1, 1, 1),
        ],
    }
}

fn session_with(size: usize, site: TrackSite) -> Session {
    session_on(size, site, path())
}

fn session_on(size: usize, site: TrackSite, path: Path) -> Session {
    Session::new(
        world(size),
        path.clone(),
        schedule(&path),
        Consist {
            locomotive: "Loco".to_string(),
            cars: vec!["Car".to_string()],
        },
        rules(),
    )
    .expect("session")
    .with_track_site(site)
    .expect("no order yet")
    .with_station_attachments(vec![attachment(5, "Five", 1), attachment(6, "Six", 2)])
    .expect("no order yet")
}

fn attachment(slot: usize, label: &str, piece: usize) -> StationAttachment {
    StationAttachment {
        slot,
        label: label.to_string(),
        piece,
    }
}

fn session() -> Session {
    session_with(GRID, site(30.0))
}

fn build(points: &[WorldPoint], joins: [Option<Join>; 2]) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: points.to_vec(),
        joins,
    })
}

fn station(station: usize, point: u8) -> Option<Join> {
    Some(Join::Station { station, point })
}

fn chain_end(piece: usize) -> Option<Join> {
    Some(Join::ChainEnd { piece, chain: 0 })
}

/// The design's synthetic path: A's east point, V, B's west point.
fn between_stations() -> SessionOrder {
    build(&[A1, V, B0], [station(0, 1), station(1, 0)])
}

/// The saved chain extended from its end (piece 3) to B's west point.
fn extension() -> SessionOrder {
    build(&[CHAIN_END, B0], [chain_end(3), station(1, 0)])
}

fn assign(stops: &[usize], dwell_ticks: u64) -> SessionOrder {
    SessionOrder::AssignSchedule {
        train: 0,
        stops: stops.to_vec(),
        dwell_ticks,
    }
}

/// Applies `order`, which must be refused by undo, and checks that
/// nothing changed; returns the refusal.
fn refused(session: &mut Session, order: SessionOrder) -> UndoRefusal {
    let text = session.state_line();
    let route = session.player_route().cloned();
    let network = session.network().clone();
    let trains = (
        session.player_train().clone(),
        session.competitor_train().clone(),
    );
    let refusal = match session.apply(order) {
        Err(Refusal::Undo(refusal)) => refusal,
        other => panic!("expected an undo refusal, got {other:?}"),
    };
    assert_eq!(
        session.state_line(),
        text,
        "{refusal:?} changed the session"
    );
    assert_eq!(
        session.player_route().cloned(),
        route,
        "{refusal:?} changed the route"
    );
    assert_eq!(
        *session.network(),
        network,
        "{refusal:?} changed the network"
    );
    assert_eq!(
        (
            session.player_train().clone(),
            session.competitor_train().clone()
        ),
        trains,
        "{refusal:?} changed a train"
    );
    refusal
}

/// Steps until the player completes one more trip; returns the ticks taken.
fn run_one_trip(session: &mut Session, limit: u64) -> u64 {
    let trips = session.player().trips;
    let start = session.tick();
    while session.player().trips == trips {
        assert!(
            session.tick() - start < limit,
            "no trip within {limit} ticks"
        );
        session.step();
    }
    session.tick() - start
}

const UNDO: SessionOrder = SessionOrder::RemoveLastBuild;

/// The saved chain extended from piece 3 to a free point north of it.
fn free_extension() -> SessionOrder {
    build(&[CHAIN_END, [1090.0, 2300.0]], [chain_end(3), None])
}

/// The session text without its order lines (the count and each order).
fn without_orders(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("order"))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// The session text's order lines.
fn order_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("order"))
        .map(str::to_string)
        .collect()
}

/// Build then undo at the same tick restores everything but the log. The
/// session digest covers the order count and lines, so the digests differ;
/// as the design allows, the test asserts that the text differs only there.
#[test]
fn build_then_undo_restores_all_but_the_log() {
    let mut session = session();
    session.step_ticks(7);
    let before = session.clone();
    session.apply(between_stations()).expect("the path");
    session.apply(UNDO).expect("the undo");
    assert_eq!(*session.network(), *before.network());
    assert_eq!(session.player_route(), before.player_route());
    assert_eq!(session.player_train(), before.player_train());
    assert_eq!(
        without_orders(&session.state_line()),
        without_orders(&before.state_line())
    );
    let lines = order_lines(&session.state_line());
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "orders 2");
    assert!(lines[1].starts_with("order 7 build-track-path 3 "));
    assert_eq!(lines[2], "order 7 remove-last-build");
    assert_ne!(session.state_digest(), before.state_digest());
}

/// A trip the build interrupted resumes where it stopped and completes; two
/// builds undone in turn restore the network step by step.
#[test]
fn undo_gives_back_the_interrupted_trip() {
    let mut session = session();
    session.step_ticks(5);
    let trip = session.player_train().clone().expect("the boot trip");
    let trips = session.player().trips;
    session.apply(between_stations()).expect("the path");
    let one = session.network().clone();
    session.step_ticks(30);
    session.apply(free_extension()).expect("the extension");
    session.step_ticks(30);
    assert_eq!(session.player().trips, trips, "no trip without a route");
    session.apply(UNDO).expect("the extension's undo");
    assert_eq!(*session.network(), one);
    // The second build found no route: the first one had cleared it.
    assert!(session.player_route().is_none());
    session.apply(UNDO).expect("the path's undo");
    assert_eq!(*session.network(), Network::default());
    assert_eq!(*session.player_train(), Some(trip));
    run_one_trip(&mut session, 400);
}

#[test]
fn a_route_along_the_last_path_refuses_undo() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.apply(assign(&[0, 1], 5)).expect("the schedule");
    session.step_ticks(3);
    assert_eq!(
        refused(&mut session, UNDO),
        UndoRefusal::TrainOnTrack { train: 0 }
    );
}

/// On the saved chain extended to B: a route on the saved pieces, or one
/// ending where the extension starts, keeps running through the undo; one
/// running onto the extension, also only between its middle stops, refuses
/// it.
#[test]
fn a_route_beside_the_last_path_allows_undo() {
    let attachments = vec![
        attachment(5, "Five", 1),
        attachment(6, "Six", 2),
        attachment(7, "Seven", 3),
    ];
    let routed = |stops: &[usize]| {
        let mut session = session()
            .with_station_attachments(attachments.clone())
            .expect("no order yet");
        session.apply(extension()).expect("the extension");
        session.apply(assign(stops, 5)).expect("the schedule");
        session.step_ticks(4);
        session
    };
    for stops in [&[5, 6][..], &[7, 5], &[6, 7, 5]] {
        let mut session = routed(stops);
        let route = session.player_route().cloned();
        let train = session.player_train().clone();
        session.apply(UNDO).expect("a route beside the extension");
        assert_eq!(*session.network(), Network::default(), "{stops:?}");
        assert_eq!(session.player_route().cloned(), route, "{stops:?}");
        assert_eq!(*session.player_train(), train, "{stops:?}");
        run_one_trip(&mut session, 800);
    }
    for stops in [&[5, 1][..], &[1, 7], &[5, 1, 6]] {
        let mut session = routed(stops);
        assert_eq!(
            refused(&mut session, UNDO),
            UndoRefusal::TrainOnTrack { train: 0 },
            "{stops:?}"
        );
    }
}

/// A bridge from the saved chain's end to B's end of the path between the
/// stations: the chain walk gives B the bridge's id. A route from B to A
/// keeps running through the bridge's undo, and its route and trip then
/// name B by the surviving path's id, as a route dispatched without the
/// bridge does.
#[test]
fn a_kept_route_names_only_surviving_track() {
    let bridge = build(
        &[CHAIN_END, B0],
        [chain_end(3), Some(Join::CommittedEnd { path: 0, end: 1 })],
    );
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.apply(bridge).expect("the bridge");
    session.apply(assign(&[1, 0], 5)).expect("B to A");
    let b_on_bridge = BUILT_PIECE_BASE + 3 + 1;
    assert_eq!(session.player_route().unwrap().0.pieces[0], b_on_bridge);
    session.step_ticks(2);
    let progress = session.player_train().clone().expect("the trip").movement;
    session.apply(UNDO).expect("the bridge's undo");
    let b = BUILT_PIECE_BASE + 2;
    let (path, _) = session.player_route().expect("the kept route");
    assert_eq!(path.pieces, [b, BUILT_PIECE_BASE + 1, BUILT_PIECE_BASE]);
    let movement = session.player_train().clone().expect("the trip").movement;
    assert_eq!(movement.position().0, b);
    assert_eq!(
        (movement.tick, movement.distance),
        (progress.tick, progress.distance)
    );
    assert!(!session.state_line().contains(&b_on_bridge.to_string()));
    let mut fresh = self::session();
    fresh.apply(between_stations()).expect("the path");
    fresh.apply(assign(&[1, 0], 5)).expect("B to A");
    assert_eq!(session.player_route(), fresh.player_route());
    run_one_trip(&mut session, 800);
}

/// A dispatched route given back by an undo still blocks the undo of the
/// path it runs on, at every later attempt.
#[test]
fn a_given_back_route_keeps_its_track() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.apply(assign(&[1, 0, 1], 5)).expect("B, A and back");
    session.apply(free_extension()).expect("the extension");
    session.step_ticks(10);
    session.apply(UNDO).expect("the extension's undo");
    assert!(session.player_route().is_some());
    for _ in 0..2 {
        assert_eq!(
            refused(&mut session, UNDO),
            UndoRefusal::TrainOnTrack { train: 0 }
        );
        session.step_ticks(3);
    }
}

/// The last path is a two-vertex bridge between two built chains, one from
/// A and one from B. The chain walk names one of the bridge's ends by the
/// older path walked first, so the bridge is found on the chain partly by
/// merged ids. A route B, A, B crosses it and refuses its undo, in both
/// commit orders of the two older chains.
#[test]
fn a_route_across_a_built_bridge_refuses_undo() {
    let from_a = build(&[A1, [800.0, 1200.0]], [station(0, 1), None]);
    let from_b = build(&[B0, [1400.0, 1200.0]], [station(1, 0), None]);
    for (first, second, a_end, b_end) in [
        (from_a.clone(), from_b.clone(), 0, 1),
        (from_b, from_a, 1, 0),
    ] {
        let mut session = session();
        session.apply(first).expect("the first chain");
        session.apply(second).expect("the second chain");
        session
            .apply(build(
                &[[800.0, 1200.0], [1400.0, 1200.0]],
                [
                    Some(Join::CommittedEnd {
                        path: a_end,
                        end: 1,
                    }),
                    Some(Join::CommittedEnd {
                        path: b_end,
                        end: 1,
                    }),
                ],
            ))
            .expect("the bridge");
        assert_eq!(session.chains().len(), 2, "one chain and the saved one");
        session.apply(assign(&[1, 0, 1], 5)).expect("B, A and back");
        session.step_ticks(3);
        assert_eq!(
            refused(&mut session, UNDO),
            UndoRefusal::TrainOnTrack { train: 0 },
            "bridge after path {a_end} from A"
        );
    }
}

#[test]
fn undo_without_a_path_is_refused() {
    let mut session = session();
    assert_eq!(refused(&mut session, UNDO), UndoRefusal::NothingToRemove);
    session.apply(between_stations()).expect("the path");
    session.apply(free_extension()).expect("the extension");
    session.apply(UNDO).expect("one");
    session.apply(UNDO).expect("two");
    assert_eq!(refused(&mut session, UNDO), UndoRefusal::NothingToRemove);
}

#[test]
fn the_digest_covers_the_undo_and_replay_revalidates_it() {
    let mut session = session();
    session.step_ticks(3);
    session.apply(between_stations()).expect("the path");
    session.step_ticks(6);
    session.apply(UNDO).expect("the undo");
    session.step_ticks(40);
    let log = session.orders().to_vec();
    let replayed =
        Session::replay(session_with(GRID, site(30.0)), &log, session.tick()).expect("the replay");
    assert_eq!(replayed.state_digest(), session.state_digest());
    assert_eq!(*replayed.network(), *session.network());
    // Without the undo, another digest.
    let dropped = Session::replay(session_with(GRID, site(30.0)), &log[..1], session.tick())
        .expect("the replay without the undo");
    assert_ne!(dropped.state_digest(), session.state_digest());
    // An undo under a dispatched route is refused at its tick.
    let mut altered = log.clone();
    altered.insert(
        1,
        TimedOrder {
            at_tick: 5,
            order: assign(&[0, 1], 5),
        },
    );
    // Histories that differ only in the undo's tick, with every other line
    // of the text equal, have different digests.
    let undone_at = |tick: u64| {
        let mut session = self::session();
        session.apply(between_stations()).expect("the path");
        session.apply(free_extension()).expect("the extension");
        session.step_ticks(tick);
        session.apply(UNDO).expect("the undo");
        session.step_ticks(7 - tick);
        session
    };
    let (one, two) = (undone_at(1), undone_at(2));
    assert_eq!(*one.network(), *two.network());
    assert_eq!(
        without_orders(&one.state_line()),
        without_orders(&two.state_line())
    );
    assert_ne!(one.state_digest(), two.state_digest());
    assert_eq!(
        Session::replay(session_with(GRID, site(30.0)), &altered, session.tick()).unwrap_err(),
        ReplayError::Refused {
            index: 2,
            refusal: Refusal::Undo(UndoRefusal::TrainOnTrack { train: 0 }),
        }
    );
}
