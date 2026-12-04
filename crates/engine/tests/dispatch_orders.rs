//! Milestone 9 claim C5, slice 2 (#167): `AssignSchedule` binds the
//! player's train to the chain its stops are on; building clears the
//! schedule; refusals change nothing; the digest covers the schedule and
//! replay re-validates it.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{
    DispatchRefusal, Refusal, ReplayError, SaveConsistMode, Session, SessionOrder, SessionRules,
    StationAttachment, TimedOrder, BUILT_PIECE_BASE,
};
use engine::track::{
    BuildTrackPath, ChainPoint, Footprint, Join, Provenance, SnapTarget, TargetKind, TrackSite,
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

/// Applies `order`, which must be refused by dispatch, and checks that
/// nothing changed; returns the refusal.
fn refused(session: &mut Session, order: SessionOrder) -> DispatchRefusal {
    let text = session.state_line();
    let route = session.player_route().cloned();
    let network = session.network().clone();
    let trains = (
        session.player_train().clone(),
        session.competitor_train().clone(),
    );
    let refusal = match session.apply(order) {
        Err(Refusal::Dispatch(refusal)) => refusal,
        other => panic!("expected a dispatch refusal, got {other:?}"),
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

fn distance(a: WorldPoint, b: WorldPoint) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

#[test]
fn the_synthetic_dispatch_runs_a_trip_between_the_stations() {
    let mut session = session();
    session.step_ticks(11);
    session.apply(between_stations()).expect("the path");
    session.apply(assign(&[0, 1], 5)).expect("the schedule");
    // The new trip exists at the order's tick, at A, before any step.
    let train = session.player_train().clone().expect("the trip at tick 11");
    assert_eq!(train.movement.tick, 0);
    assert_eq!(train.movement.distance, 0.0);
    assert_eq!(train.stops[0].slot, 0);
    assert!(!session.state_line().contains("train player idle"));
    let (path, schedule) = session.player_route().expect("a route").clone();
    assert_eq!(path.points[0], [A1[0], A1[1], 0.0]);
    assert_eq!(*path.points.last().unwrap(), [B0[0], B0[1], 0.0]);
    let length = distance(A1, V) + distance(V, B0);
    assert!((path.length() - length).abs() < 1e-9);
    let stops: Vec<(usize, f64, u64)> = schedule
        .stops
        .iter()
        .map(|stop| (stop.station.slot, stop.distance, stop.dwell_ticks))
        .collect();
    assert_eq!(stops, [(0, 0.0, 5), (1, path.length(), 0)]);
    assert_eq!(
        path.pieces,
        [BUILT_PIECE_BASE, BUILT_PIECE_BASE + 1, BUILT_PIECE_BASE + 2]
    );
    // The exact credit: one car's fare, and the costs of the movement ticks
    // (dwell included) and of the 2D route length.
    let (revenue, costs, cash) = (
        session.player().revenue,
        session.player().costs,
        session.player().cash,
    );
    let trips = session.player().trips;
    let mut ticks = 0;
    while session.player().trips == trips {
        assert!(session.tick() < 400, "no trip");
        session.step();
        if let Some(train) = session.player_train() {
            ticks = train.movement.tick;
        }
    }
    // The finishing step moves the train once more, then ends the trip.
    let ticks = ticks + 1;
    let company = CompanyRules::default();
    assert_eq!(
        session.player().revenue - revenue,
        company.fare_per_car_trip
    );
    let expected = company.cost_per_tick * ticks as f64 + company.cost_per_unit * length;
    let net = company.fare_per_car_trip - expected;
    assert!(
        (session.player().cash - cash - net).abs() < 1e-6,
        "cash changed by {}, expected {net}",
        session.player().cash - cash
    );
    assert!(
        (session.player().costs - costs - expected).abs() < 1e-6,
        "costs {} for {ticks} ticks, expected {expected}",
        session.player().costs - costs
    );
    assert!(session
        .state_line()
        .contains("order 11 assign-schedule 0 2 0 1 5\n"));
}

#[test]
fn each_refusal_changes_nothing() {
    let mut session = session();
    let unknown = SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![0, 1],
        dwell_ticks: 5,
    };
    assert_eq!(
        refused(&mut session, unknown),
        DispatchRefusal::UnknownTrain { train: 1 }
    );
    assert_eq!(
        refused(&mut session, assign(&[5], 5)),
        DispatchRefusal::TooFewStops { count: 1 }
    );
    // A and B are on no chain before a path joins them.
    assert_eq!(
        refused(&mut session, assign(&[5, 0], 5)),
        DispatchRefusal::StopNotOnChain { station: 0 }
    );
    session.apply(between_stations()).expect("the path");
    assert_eq!(
        refused(&mut session, assign(&[5, 0], 5)),
        DispatchRefusal::StopsOnDifferentChains { station: 0 }
    );
    // Every stop is looked up before the chains are compared.
    assert_eq!(
        refused(&mut session, assign(&[5, 0, 9], 5)),
        DispatchRefusal::StopNotOnChain { station: 9 }
    );
    assert_eq!(
        refused(&mut session, assign(&[0, 0, 1], 5)),
        DispatchRefusal::RepeatedStop { index: 1 }
    );
    assert_eq!(
        refused(&mut session, assign(&[0, 9], 5)),
        DispatchRefusal::StopNotOnChain { station: 9 }
    );
}

#[test]
fn building_clears_the_schedule() {
    let mut session = session();
    // The boot route runs trips.
    run_one_trip(&mut session, 400);
    session.step_ticks(3);
    session.apply(between_stations()).expect("the path");
    assert!(session.player_route().is_none());
    let trips = session.player().trips;
    session.step_ticks(500);
    assert_eq!(session.player().trips, trips, "no trip without a schedule");
    session.apply(assign(&[0, 1], 0)).expect("the schedule");
    run_one_trip(&mut session, 400);
}

#[test]
fn an_extended_chain_offers_saved_and_built_stations() {
    let mut session = session();
    session.apply(extension()).expect("the extension");
    let chains = session.chains();
    assert_eq!(chains.len(), 1);
    let ids: Vec<ChainPoint> = chains[0].points.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        [
            ChainPoint::Saved { piece: 0 },
            ChainPoint::Saved { piece: 1 },
            ChainPoint::Saved { piece: 2 },
            ChainPoint::Saved { piece: 3 },
            ChainPoint::Built { path: 0, vertex: 1 },
        ]
    );
    let places: Vec<(usize, usize)> = session
        .station_places()
        .iter()
        .map(|place| (place.station, place.point))
        .collect();
    assert_eq!(places, [(5, 1), (6, 2), (1, 4)]);

    let leg = distance(CHAIN_END, B0);
    let stops = |session: &Session| -> Vec<f64> {
        let (_, schedule) = session.player_route().expect("a route");
        schedule.stops.iter().map(|stop| stop.distance).collect()
    };
    session.apply(assign(&[5, 1], 5)).expect("forward");
    let forward = stops(&session);
    assert_eq!(forward.len(), 2);
    assert!((forward[1] - (60.0 + leg)).abs() < 1e-9);
    // In reverse chain order the path starts at B.
    session.apply(assign(&[1, 5], 5)).expect("reverse");
    let (path, _) = session.player_route().unwrap();
    assert_eq!(path.points[0], [B0[0], B0[1], 0.0]);
    assert_eq!(*path.points.last().unwrap(), [1030.0, 2000.0, 0.0]);
    // Turning back at B: 5 → 1 → 6.
    session
        .apply(assign(&[5, 1, 6], 5))
        .expect("there and back");
    let back = stops(&session);
    assert!((back[1] - (60.0 + leg)).abs() < 1e-9);
    assert!((back[2] - (60.0 + leg + leg + 30.0)).abs() < 1e-9);
    // The train dwells at the turning stop as at the first.
    let dwell_at = |session: &mut Session, stop: usize| -> u64 {
        for _ in 0..800 {
            if let Some(train) = session.player_train() {
                if let Some(record) = train.stops.get(stop) {
                    if let Some(departure) = record.departure {
                        return departure - record.arrival;
                    }
                }
            }
            session.step();
        }
        panic!("no departure from stop {stop}");
    };
    assert_eq!(dwell_at(&mut session, 0), 5);
    assert_eq!(dwell_at(&mut session, 1), 5);
    run_one_trip(&mut session, 800);
    // The saved label goes with the saved station.
    let (_, schedule) = session.player_route().unwrap();
    assert_eq!(schedule.stops[0].station.label, "Five");
    assert_eq!(schedule.stops[1].station.label, "station 1");
}

/// Both saved ends extended: the chain starts at a path's end, runs the
/// saved chain backwards, and keeps the saved end pieces where the paths
/// join them, so a station on an end piece stays on the chain.
#[test]
fn a_chain_extended_at_both_ends_keeps_the_saved_pieces() {
    let mut session = session()
        .with_station_attachments(vec![attachment(5, "Five", 1), attachment(7, "Seven", 3)])
        .expect("no order yet");
    session
        .apply(extension())
        .expect("the extension at piece 3");
    let start = [1000.0, 2000.0];
    session
        .apply(build(&[start, [700.0, 2300.0]], [chain_end(0), None]))
        .expect("the extension at piece 0");
    let chains = session.chains();
    assert_eq!(chains.len(), 1);
    let ids: Vec<ChainPoint> = chains[0].points.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        [
            ChainPoint::Built { path: 0, vertex: 1 },
            ChainPoint::Saved { piece: 3 },
            ChainPoint::Saved { piece: 2 },
            ChainPoint::Saved { piece: 1 },
            ChainPoint::Saved { piece: 0 },
            ChainPoint::Built { path: 1, vertex: 1 },
        ]
    );
    let places: Vec<(usize, usize)> = session
        .station_places()
        .iter()
        .map(|place| (place.station, place.point))
        .collect();
    assert_eq!(places, [(5, 3), (7, 1), (1, 0)]);
    session
        .apply(assign(&[7, 1], 5))
        .expect("the end piece's station");
}

/// A path from the saved chain's end to the end of the path between the
/// stations: B's point is walked first as the second path's end, and B
/// stays on the chain under the id the walk merged.
#[test]
fn a_station_at_a_continued_end_stays_on_the_chain() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session
        .apply(build(
            &[CHAIN_END, B0],
            [chain_end(3), Some(Join::CommittedEnd { path: 0, end: 1 })],
        ))
        .expect("the saved chain joined to B's end");
    let chains = session.chains();
    assert_eq!(chains.len(), 1);
    let ids: Vec<ChainPoint> = chains[0].points.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        [
            ChainPoint::Saved { piece: 0 },
            ChainPoint::Saved { piece: 1 },
            ChainPoint::Saved { piece: 2 },
            ChainPoint::Saved { piece: 3 },
            ChainPoint::Built { path: 1, vertex: 1 },
            ChainPoint::Built { path: 0, vertex: 1 },
            ChainPoint::Built { path: 0, vertex: 0 },
        ]
    );
    assert_eq!(
        chains[0].position(ChainPoint::Built { path: 0, vertex: 2 }),
        Some(4)
    );
    assert_eq!(
        chains[0].position(ChainPoint::Built { path: 1, vertex: 0 }),
        Some(3)
    );
    let places: Vec<(usize, usize)> = session
        .station_places()
        .iter()
        .map(|place| (place.station, place.point))
        .collect();
    assert_eq!(places, [(5, 1), (6, 2), (0, 6), (1, 4)]);
    session.apply(assign(&[5, 1], 5)).expect("to B");
    session.apply(assign(&[1, 0], 5)).expect("from B to A");
    run_one_trip(&mut session, 800);
}

/// Two saved pieces that differ only in the origin value the world
/// projection drops share a 2D point: the leg between them has length 0.
#[test]
fn a_leg_of_length_zero_is_a_repeated_stop() {
    let pieces = [
        [1000.0, 2000.0, 0.0],
        [1000.0, 2000.0, 20.0],
        [1030.0, 2000.0, 20.0],
    ]
    .into_iter()
    .map(|origin| TrackPiece { origin })
    .collect();
    let path = Path::from_graph(&TrackGraph::from_pieces(pieces)).expect("path");
    let mut session = session_on(GRID, site(30.0), path)
        .with_station_attachments(vec![
            attachment(5, "Five", 0),
            attachment(6, "Six", 1),
            attachment(7, "Seven", 2),
        ])
        .expect("no order yet");
    assert_eq!(
        refused(&mut session, assign(&[5, 6], 5)),
        DispatchRefusal::RepeatedStop { index: 1 }
    );
    assert_eq!(
        refused(&mut session, assign(&[7, 5, 6], 5)),
        DispatchRefusal::RepeatedStop { index: 2 }
    );
    session
        .apply(assign(&[5, 7], 5))
        .expect("a leg of length 30");
    run_one_trip(&mut session, 400);
}

#[test]
fn the_digest_covers_the_schedule_and_replay_revalidates_it() {
    let dispatched = |stops: &[usize], dwell: u64| {
        let mut session = session();
        session.apply(extension()).expect("the extension");
        session.step_ticks(4);
        session.apply(assign(stops, dwell)).expect("the schedule");
        session.step_ticks(40);
        session
    };
    let base = dispatched(&[5, 1], 5);
    for other in [
        dispatched(&[6, 1], 5),
        dispatched(&[1, 5], 5),
        dispatched(&[5, 1], 6),
    ] {
        assert_ne!(base.state_digest(), other.state_digest());
    }
    let replayed = Session::replay(session(), base.orders(), base.tick()).expect("replay");
    assert_eq!(replayed.state_digest(), base.state_digest());
    // At the order's tick, before any step, only the order line can tell
    // two stop orders apart.
    let at_order = |stops: &[usize]| {
        let mut session = session();
        session.apply(extension()).expect("the extension");
        session.step_ticks(4);
        session.apply(assign(stops, 5)).expect("the schedule");
        session
    };
    let (one, two) = (at_order(&[5, 6, 1]), at_order(&[5, 1, 6]));
    let without_orders = |text: String| -> Vec<String> {
        text.lines()
            .filter(|line| !line.starts_with("order"))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        without_orders(one.state_line()),
        without_orders(two.state_line())
    );
    assert_ne!(one.state_digest(), two.state_digest());

    let mut altered = base.orders().to_vec();
    altered[1] = TimedOrder {
        at_tick: altered[1].at_tick,
        order: assign(&[5, 0], 5),
    };
    match Session::replay(session(), &altered, base.tick()) {
        Err(ReplayError::Refused {
            index: 1,
            refusal: Refusal::Dispatch(DispatchRefusal::StopNotOnChain { station: 0 }),
        }) => {}
        other => panic!("expected the altered schedule to be refused, got {other:?}"),
    }
}

#[test]
fn attachments_are_a_boot_input() {
    let mut session = session();
    session.apply(extension()).expect("the extension");
    assert!(session.with_station_attachments(Vec::new()).is_none());
}

/// On the private fixture, Bath and Gloucester are on the saved chain at
/// their decoded pieces, and a schedule between them runs a trip.
#[test]
fn the_fixture_dispatches_between_its_saved_stations() {
    let (Some(home), Some(track)) = (
        std::env::var_os("RT3_HOME"),
        std::env::var_os("RT3_TRACK_SAVE"),
    ) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the fixture dispatch check");
        return;
    };
    let bytes = std::fs::read(track).expect("save");
    let save = rt3_kit::save::from_bytes(&bytes).expect("save container");
    let cargo = engine::world::load_cargo(std::path::Path::new(&home)).expect("cargo");
    let (mut session, _) = Session::from_save_with_saved_route(
        &save,
        cargo,
        Consist {
            locomotive: "PlanetL".to_string(),
            cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
        },
        SaveConsistMode::Resolved { has_tender: true },
        rules(),
    )
    .expect("saved-route session");
    let slot = |label: &str| {
        session
            .station_attachments()
            .iter()
            .find(|attachment| attachment.label == label)
            .unwrap_or_else(|| panic!("{label} is on the saved chain"))
            .slot
    };
    let (bath, gloucester) = (slot("Bath"), slot("Gloucester"));
    // The decoded attachments: Bath (station slot 1, track slot 3) on graph
    // piece 2, Gloucester (station slot 2, track slot 8) on piece 7; a
    // track slot read as the piece would put them on pieces 3 and 8.
    let piece = |label: &str| {
        session
            .station_attachments()
            .iter()
            .find(|attachment| attachment.label == label)
            .expect("attached")
            .piece
    };
    assert_eq!((bath, piece("Bath")), (1, 2));
    assert_eq!((gloucester, piece("Gloucester")), (2, 7));
    let chain = &session.chains()[0];
    let at = |piece: usize| {
        let index = chain
            .position(ChainPoint::Saved { piece })
            .expect("on the chain");
        let point = chain.points[index].1;
        [point[0], point[1], 0.0]
    };
    session
        .apply(assign(&[bath, gloucester], 5))
        .expect("the schedule");
    let (path, schedule) = session.player_route().expect("a route").clone();
    assert!(path.length() > 0.0);
    assert_eq!(schedule.stops.len(), 2);
    assert_eq!(path.points[0], at(2));
    assert_eq!(*path.points.last().unwrap(), at(7));
    run_one_trip(&mut session, 20_000);
}
