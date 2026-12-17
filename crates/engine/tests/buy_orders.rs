//! Milestone 9 claim C5, slice 4 (#173): `BuyTrain` replaces the player's
//! one train under the next id and clears its route (owner decision on
//! #173); refusals change nothing; the digest covers the purchase and replay
//! re-validates it.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{
    BuyRefusal, DispatchRefusal, Refusal, ReplayError, Session, SessionOrder, SessionRules,
    StationAttachment, UndoRefusal, BUILT_PIECE_BASE,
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
/// The centre of the footprint drawn at heading 30°.
const ROTATED_AT: WorldPoint = [1400.0, 1600.0];
/// The saved chain's end: piece 3, at z = 2000.
const CHAIN_END: WorldPoint = [1090.0, 2000.0];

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

/// The design's synthetic path: A's east point, V, B's west point.
fn between_stations() -> SessionOrder {
    build(&[A1, V, B0], [station(0, 1), station(1, 0)])
}

fn assign(train: usize, stops: &[usize], dwell_ticks: u64) -> SessionOrder {
    SessionOrder::AssignSchedule {
        train,
        stops: stops.to_vec(),
        dwell_ticks,
    }
}

/// Applies `order`, which must be refused, and checks that nothing changed;
/// returns the refusal.
fn refused(session: &mut Session, order: SessionOrder) -> Refusal {
    let before = session.clone();
    let refusal = session.apply(order).expect_err("a refusal");
    assert_eq!(session.state_line(), before.state_line(), "{refusal:?}");
    assert_eq!(session.player_route(), before.player_route(), "{refusal:?}");
    assert_eq!(*session.network(), *before.network(), "{refusal:?}");
    assert_eq!(session.player_train(), before.player_train(), "{refusal:?}");
    assert_eq!(
        session.player_consist(),
        before.player_consist(),
        "{refusal:?}"
    );
    assert_eq!(
        session.player_train_id(),
        before.player_train_id(),
        "{refusal:?}"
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

fn buy(locomotive: &str, cars: &[&str]) -> SessionOrder {
    SessionOrder::BuyTrain {
        locomotive: locomotive.to_string(),
        cars: cars.iter().map(|car| car.to_string()).collect(),
    }
}

/// The bought train: three cars, a name with a space.
fn bought() -> SessionOrder {
    buy("Big Boy", &["Box", "Box", "Tank"])
}

/// The design's synthetic sequence: build, buy, dispatch train 1. The log
/// holds exactly those orders, and the bought train's trip is credited by
/// its three cars.
#[test]
fn the_design_sequence_dispatches_the_bought_train() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.apply(bought()).expect("the purchase");
    assert_eq!(session.player_train_id(), 1);
    assert_eq!(session.player_consist().unwrap().locomotive, "Big Boy");
    session.apply(assign(1, &[0, 1], 5)).expect("the schedule");
    let orders: Vec<&str> = session
        .orders()
        .iter()
        .map(|timed| match timed.order {
            SessionOrder::BuildTrackPath(_) => "build",
            SessionOrder::BuyTrain { .. } => "buy",
            SessionOrder::AssignSchedule { train: 1, .. } => "assign 1",
            _ => "other",
        })
        .collect();
    assert_eq!(orders, ["build", "buy", "assign 1"]);
    assert!(session
        .state_line()
        .contains("order 0 buy-train Big\\sBoy 3 Box Box Tank\n"));
    assert_eq!(
        session.player_train().as_ref().expect("the trip").consist,
        *session.player_consist().unwrap()
    );
    // Each trip, the first and the next the session starts, is the bought
    // train's and is credited by its three cars.
    let fare = CompanyRules::default().fare_per_car_trip;
    for _ in 0..2 {
        let revenue = session.player().revenue;
        run_one_trip(&mut session, 400);
        assert_eq!(session.player().revenue - revenue, 3.0 * fare);
    }
    session.step_ticks(2);
    assert_eq!(
        session
            .player_train()
            .as_ref()
            .expect("the third trip")
            .consist,
        *session.player_consist().unwrap()
    );
}

#[test]
fn ids_follow_the_purchases_and_refusals_change_nothing() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.apply(bought()).expect("the first purchase");
    assert_eq!(
        refused(&mut session, assign(0, &[0, 1], 5)),
        Refusal::Dispatch(DispatchRefusal::UnknownTrain { train: 0 })
    );
    session
        .apply(buy("Mogul", &[]))
        .expect("the second purchase");
    assert_eq!(session.player_train_id(), 2);
    assert_eq!(
        refused(&mut session, assign(1, &[0, 1], 5)),
        Refusal::Dispatch(DispatchRefusal::UnknownTrain { train: 1 })
    );
    session.apply(assign(2, &[0, 1], 5)).expect("train 2");
    for (order, refusal) in [
        (buy("", &["Box"]), BuyRefusal::BadLocomotiveName),
        (buy("Bad\tName", &["Box"]), BuyRefusal::BadLocomotiveName),
        (
            buy("Loco", &["Box", ""]),
            BuyRefusal::BadCarName { index: 1 },
        ),
        (
            buy("Loco", &["Box", "Box", "Bad\nCar"]),
            BuyRefusal::BadCarName { index: 2 },
        ),
    ] {
        assert_eq!(refused(&mut session, order), Refusal::Buy(refusal));
    }
}

/// A purchase mid-trip retires the boot train without credit and clears the
/// route; the competitor runs as in a session without the purchase.
#[test]
fn a_purchase_ends_the_trip_and_leaves_the_competitor_alone() {
    let mut control = session();
    control.step_ticks(15);
    let mut session = control.clone();
    assert!(session.player_train().is_some());
    let trips = session.player().trips;
    session.apply(bought()).expect("the purchase");
    assert!(session.player_train().is_none());
    assert!(session.player_route().is_none());
    session.step_ticks(500);
    control.step_ticks(500);
    assert_eq!(session.player().trips, trips, "no trip without a route");
    assert_eq!(session.competitor(), control.competitor());
    assert_eq!(session.competitor_train(), control.competitor_train());
    assert_eq!(session.consist(), control.consist());
    assert!(control.player().trips > trips);
}

/// What a build kept was the retired train's: its undo gives back nothing.
/// Under a route of the bought train, `TrainOnTrack` names it.
#[test]
fn undo_after_a_purchase_gives_back_no_route() {
    let mut session = session();
    session.step_ticks(5);
    session.apply(between_stations()).expect("the path");
    session.apply(bought()).expect("the purchase");
    session
        .apply(SessionOrder::RemoveLastBuild)
        .expect("the undo");
    assert_eq!(*session.network(), Network::default());
    assert!(session.player_route().is_none());
    assert!(session.player_train().is_none());

    let mut session = self::session();
    session.apply(between_stations()).expect("the path");
    session.apply(bought()).expect("the purchase");
    session.apply(assign(1, &[0, 1], 5)).expect("the schedule");
    assert_eq!(
        refused(&mut session, SessionOrder::RemoveLastBuild),
        Refusal::Undo(UndoRefusal::TrainOnTrack { train: 1 })
    );
}

/// Two builds, then a purchase: neither build's undo gives back the retired
/// train, the older build's (which kept the boot route) included.
#[test]
fn no_undo_gives_back_the_retired_train() {
    let mut session = session();
    session.step_ticks(5);
    session.apply(between_stations()).expect("the path");
    session
        .apply(build(
            &[CHAIN_END, [1090.0, 2300.0]],
            [Some(Join::ChainEnd { piece: 3, chain: 0 }), None],
        ))
        .expect("the extension");
    session.apply(bought()).expect("the purchase");
    for _ in 0..2 {
        session
            .apply(SessionOrder::RemoveLastBuild)
            .expect("an undo");
        assert!(session.player_route().is_none());
        assert!(session.player_train().is_none());
    }
    assert_eq!(*session.network(), Network::default());
}

/// The bridge case of the undo tests with the bought train: a route of
/// train 1 kept through the bridge's undo names only surviving track.
#[test]
fn a_kept_route_of_the_bought_train_is_relabelled() {
    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session
        .apply(build(
            &[CHAIN_END, B0],
            [
                Some(Join::ChainEnd { piece: 3, chain: 0 }),
                Some(Join::CommittedEnd { path: 0, end: 1 }),
            ],
        ))
        .expect("the bridge");
    session.apply(bought()).expect("the purchase");
    session.apply(assign(1, &[1, 0], 5)).expect("B to A");
    session.step_ticks(2);
    session
        .apply(SessionOrder::RemoveLastBuild)
        .expect("the bridge's undo");
    let b = BUILT_PIECE_BASE + 2;
    let (path, _) = session.player_route().expect("the kept route");
    assert_eq!(path.pieces, [b, BUILT_PIECE_BASE + 1, BUILT_PIECE_BASE]);
    let train = session.player_train().clone().expect("the trip");
    assert_eq!(train.movement.position().0, b);
    assert_eq!(train.consist, *session.player_consist().unwrap());
}

/// Reset restores the boot train: id 0 and the boot consist.
#[test]
fn reset_restores_the_boot_train() {
    let mut session = session();
    let boot = session.clone();
    session.apply(bought()).expect("the purchase");
    session.reset();
    assert_eq!(session.player_train_id(), 0);
    assert_eq!(session.player_consist(), boot.player_consist());
    assert_eq!(session.state_line(), boot.state_line());
    session.apply(assign(0, &[5, 6], 5)).expect("train 0 again");
}

/// A purchase is free and earns nothing: the player's company is unchanged
/// by it and by waiting without a route.
#[test]
fn a_purchase_is_free() {
    let mut session = session();
    session.step_ticks(5);
    let company = session.player().clone();
    session.apply(bought()).expect("the purchase");
    assert_eq!(*session.player(), company);
    session.step_ticks(200);
    assert_eq!(*session.player(), company);
}

#[test]
fn the_digest_covers_the_purchase_and_replay_revalidates_it() {
    let bought_as = |order: SessionOrder| {
        let mut session = session();
        session.step_ticks(3);
        session.apply(order).expect("the purchase");
        session
    };
    let base = bought_as(buy("Loco", &["Box", "Tank"]));
    let (one, two) = (
        bought_as(buy("Loco", &["A B", "C"])),
        bought_as(buy("Loco", &["A", "B C"])),
    );
    assert_ne!(one.state_digest(), two.state_digest());
    for other in [
        buy("Loco2", &["Box", "Tank"]),
        buy("Loco", &["Box", "Box"]),
        buy("Loco", &["Tank", "Box"]),
        // Escaped car names: raw tokens would read the same.
        buy("Loco", &["Box Tank"]),
    ] {
        let session = bought_as(other.clone());
        assert_eq!(
            without_orders(&session.state_line()),
            without_orders(&base.state_line()),
            "{other:?}"
        );
        assert_ne!(session.state_digest(), base.state_digest(), "{other:?}");
    }

    let mut session = session();
    session.apply(between_stations()).expect("the path");
    session.step_ticks(4);
    session.apply(bought()).expect("the purchase");
    session.apply(assign(1, &[0, 1], 5)).expect("the schedule");
    session.step_ticks(60);
    let log = session.orders().to_vec();
    let replayed = Session::replay(self::session(), &log, session.tick()).expect("the replay");
    assert_eq!(replayed.state_digest(), session.state_digest());
    assert_eq!(replayed.player_consist(), session.player_consist());
    let mut altered = log.clone();
    altered[1].order = buy("Loco", &["Box", ""]);
    assert_eq!(
        Session::replay(self::session(), &altered, session.tick()).unwrap_err(),
        ReplayError::Refused {
            index: 1,
            refusal: Refusal::Buy(BuyRefusal::BadCarName { index: 1 }),
        }
    );
}

/// The session text without its order lines.
fn without_orders(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("order"))
        .map(|line| format!("{line}\n"))
        .collect()
}
