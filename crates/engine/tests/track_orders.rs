//! Milestone 9 claim C5, slice 1 (#164): the session validates and applies
//! `BuildTrackPath` orders against its terrain, its declared site and its
//! network; a refused order changes nothing; the digest covers the paths;
//! replay re-validates them.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{
    Refusal, ReplayError, SaveConsistMode, Session, SessionOrder, SessionRules, TimedOrder,
};
use engine::track::{
    grade_band, steepest_grade, BuildTrackPath, Contact, Footprint, GradeBand, Join, Provenance,
    Refusal as TrackRefusal, SnapTarget, TargetKind, TrackSite, TrackWorld, WorldPoint, EASY_GRADE,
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
/// The saved chain's two ends: pieces 0 and 3, at z = 2000.
const CHAIN_START: WorldPoint = [1000.0, 2000.0];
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
        months: 2,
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
    let path = path();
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

/// Applies `order`, which must be refused by the track model, and checks
/// that nothing changed; returns the track refusal.
fn refused(session: &mut Session, order: SessionOrder) -> TrackRefusal {
    let (text, network) = (session.state_line(), session.network().clone());
    let refusal = match session.apply(order) {
        Err(Refusal::Track(refusal)) => refusal,
        other => panic!("expected a track refusal, got {other:?}"),
    };
    assert_eq!(
        session.state_line(),
        text,
        "{refusal:?} changed the session"
    );
    assert_eq!(
        session.network(),
        &network,
        "{refusal:?} changed the network"
    );
    refusal
}

#[test]
fn the_synthetic_path_between_the_stations_is_applied() {
    let mut session = session();
    session.apply(between_stations()).expect("accepted");
    assert_eq!(session.orders().len(), 1);
    assert_eq!(session.network().commits(), 1);
    assert_eq!(session.network().paths(), &[vec![A1, V, B0]]);
    assert!(session.state_line().contains(
        "order 0 build-track-path 3 648 1000 1100 1150 1552 1000 station:0:1 station:1:0\n"
    ));
}

/// Milestone 10, claim C6: the declared grade refusal is gone. The slope
/// north of z = 2500 rises half a unit a unit, 50 %: a path up it is
/// accepted, and its grade is measured and banded yellow, 3.7 % as shown, where milestone 9
/// refused it as `TooSteep`.
#[test]
fn a_path_over_steep_ground_is_accepted_and_banded_yellow() {
    let mut session = session();
    let points = [CHAIN_END, [1090.0, 2900.0]];
    let grade = steepest_grade(points[0], points[1], &session.track_world());
    assert!(grade > EASY_GRADE, "{grade}");
    assert_eq!(grade_band(grade), GradeBand::Yellow);
    session
        .apply(build(&points, [chain_end(3), None]))
        .expect("a steep path is not refused for its grade");
    assert_eq!(session.network().paths(), &[points.to_vec()]);
    // A flat one is green, and one of more than 6 % as shown red, with the same rule.
    assert_eq!(grade_band(0.0), GradeBand::Green);
    assert_eq!(grade_band(0.36), GradeBand::Red);
}

#[test]
fn each_refusal_reason_changes_nothing() {
    let mut session = session();
    let free = [None, None];
    let cases: Vec<(SessionOrder, &str)> = vec![
        (
            build(&[A1, [5000.0, 1000.0]], [station(0, 1), None]),
            "OutsideMap",
        ),
        (
            build(&[[100.0, 1000.0], A0], [None, station(0, 0)]),
            "InWater",
        ),
        (
            build(&[A1, B0], [station(0, 1), station(1, 0)]),
            "CrossesFootprint",
        ),
        (
            build(&[A1, V, [700.0, 1300.0]], [station(0, 1), None]),
            "TooSharp",
        ),
        (
            build(&[A1, [649.0, 1000.0]], [station(0, 1), None]),
            "TooShort",
        ),
        (octagon_loop(), "SelfOverlap"),
        (
            build(&[[700.0, 1300.0], [800.0, 1300.0]], free),
            "Unconnected",
        ),
        // A join that names an interior piece of the chain: with the other
        // end joined it is a junction; with it free the path is first
        // unconnected; and a geometric rule comes before either (design
        // table order, as the client core orders them).
        (
            build(&[[1030.0, 2000.0], B0], [chain_end(1), station(1, 0)]),
            "JunctionUnsupported",
        ),
        (
            build(&[[1030.0, 2000.0], [1030.0, 2300.0]], [chain_end(1), None]),
            "Unconnected",
        ),
        (
            build(&[[1030.0, 2000.0], [-10.0, 2000.0]], [chain_end(1), None]),
            "OutsideMap",
        ),
        // A free end on a station's point: the client core would have
        // joined it.
        (build(&[[700.0, 1300.0], B0], free), "JoinMismatch"),
        // A station join whose end is not at the station's point.
        (
            build(&[[649.0, 1000.0], V], [station(0, 1), None]),
            "JoinMismatch",
        ),
        // A station the site does not have.
        (build(&[A1, V], [station(5, 0), None]), "JoinMismatch"),
    ];
    for (order, name) in cases {
        let refusal = refused(&mut session, order);
        assert_eq!(refusal.name(), name, "{refusal:?}");
    }
    assert!(session.orders().is_empty());
}

/// Eight 100-unit sides turning 45° each (the steepest turn allowed is
/// 45°, so each side turns a little less), then a ninth crossing the first.
fn octagon_loop() -> SessionOrder {
    let mut points = vec![[700.0, 1300.0]];
    let mut heading: f64 = 0.0;
    for _ in 0..9 {
        let last: WorldPoint = *points.last().unwrap();
        points.push([
            last[0] + 100.0 * heading.cos(),
            last[1] + 100.0 * heading.sin(),
        ]);
        heading += 44.0_f64.to_radians();
    }
    build(&points, [None, None])
}

#[test]
fn a_path_longer_than_the_bound_is_refused() {
    // A grid of 1,200 cells a side is 110,308 units wide, so a straight
    // path can pass the 100,000-unit bound on land.
    let mut session = session_with(1_200, TrackSite::default());
    let refusal = refused(
        &mut session,
        build(&[[300.0, 300.0], [100_400.0, 300.0]], [None, None]),
    );
    assert_eq!(refusal.name(), "TooLong", "{refusal:?}");
}

#[test]
fn topology_is_the_sessions_network() {
    let mut session = session();
    // Extend the chain from its end at piece 3 to a free end.
    let extension = [CHAIN_END, [1300.0, 2300.0]];
    session
        .apply(build(&extension, [chain_end(3), None]))
        .expect("extension");
    // Piece 3 is interior now.
    let refusal = refused(
        &mut session,
        build(&[CHAIN_END, B0], [chain_end(3), station(1, 0)]),
    );
    assert_eq!(
        refusal,
        TrackRefusal::JunctionUnsupported {
            contact: Contact::Piece { piece: 3, chain: 0 }
        }
    );
    // A free end exactly on the extension's midpoint is on track: a
    // junction, as the client core names a click there.
    let refusal = refused(
        &mut session,
        build(&[CHAIN_START, [1195.0, 2150.0]], [chain_end(0), None]),
    );
    assert_eq!(
        refusal,
        TrackRefusal::JunctionUnsupported {
            contact: Contact::Path {
                path: 0,
                segment: 0
            }
        }
    );
    // Joining the extension's free end back to the chain's other end closes
    // a loop, which is allowed since #360.
    let mut closed = session.clone();
    closed
        .apply(build(
            &[[1300.0, 2300.0], CHAIN_START],
            [Some(Join::CommittedEnd { path: 0, end: 1 }), chain_end(0)],
        ))
        .expect("a loop");
    let line = &closed.chains()[0].lines[0];
    assert_eq!(line.points.first(), line.points.last());
    // A station a path attached is no longer offered.
    session.apply(between_stations()).expect("stations");
    let refusal = refused(
        &mut session,
        build(&[A0, [552.0, 1200.0]], [station(0, 0), None]),
    );
    assert_eq!(refusal, TrackRefusal::JoinMismatch { end: 0 });
}

/// Design section 9: a path that clears the unrotated footprint but hits the
/// one turned 30° is refused, and the mirror case passes. This catches a
/// picker that ignores heading.
#[test]
fn the_crossing_check_uses_the_turned_footprint() {
    // Inside the turned rectangle (60 along its axis), north of the
    // unrotated one.
    let hits_turned = [CHAIN_END, [1348.0, 1630.0]];
    // Inside the unrotated rectangle near its east end, outside the turned.
    let hits_unrotated = [CHAIN_END, [1470.0, 1600.0]];

    let mut turned = session();
    let turned_boot = turned.state_digest();
    let refusal = refused(&mut turned, build(&hits_turned, [chain_end(3), None]));
    assert!(
        matches!(&refusal, TrackRefusal::CrossesFootprint { slot: 12, .. }),
        "{refusal:?}"
    );
    turned
        .apply(build(&hits_unrotated, [chain_end(3), None]))
        .expect("the mirror case clears the turned footprint");

    let mut unrotated = session_with(GRID, site(0.0));
    let unrotated_boot = unrotated.state_digest();
    unrotated
        .apply(build(&hits_turned, [chain_end(3), None]))
        .expect("the unrotated footprint is clear of this path");
    let mut unrotated = session_with(GRID, site(0.0));
    let refusal = refused(&mut unrotated, build(&hits_unrotated, [chain_end(3), None]));
    assert!(
        matches!(&refusal, TrackRefusal::CrossesFootprint { slot: 12, .. }),
        "{refusal:?}"
    );
    assert_ne!(
        turned_boot, unrotated_boot,
        "the footprint changes validation"
    );
    let replaced = session();
    assert_eq!(replaced.state_digest(), turned_boot);
    assert_eq!(
        replaced.with_track_site(site(0.0)).unwrap().state_digest(),
        unrotated_boot,
        "replacing the site invalidates the cached digest"
    );
}

/// Design section 5, *The digest covers order-derived state*: two sessions
/// that differ only in one accepted path, at the same tick, have different
/// digests; a log that drops the order, or alters it, fails replay.
#[test]
fn the_digest_covers_the_path_and_replay_revalidates_it() {
    let mut built = session();
    built.step_ticks(5);
    built.apply(between_stations()).expect("accepted");
    built.step_ticks(5);
    let mut plain = session();
    plain.step_ticks(10);
    assert_eq!(built.tick(), plain.tick());
    assert_ne!(built.state_digest(), plain.state_digest());

    // The same order at another point differs too.
    let mut moved = session();
    moved.step_ticks(5);
    moved
        .apply(build(
            &[A1, [1100.0, 1160.0], B0],
            [station(0, 1), station(1, 0)],
        ))
        .expect("accepted");
    moved.step_ticks(5);
    assert_ne!(built.state_digest(), moved.state_digest());

    // So does the next representable coordinate: the order text is exact.
    let mut nudged = session();
    nudged.step_ticks(5);
    nudged
        .apply(build(
            &[A1, [1100.0, 1150.0_f64.next_up()], B0],
            [station(0, 1), station(1, 0)],
        ))
        .expect("accepted");
    nudged.step_ticks(5);
    assert_ne!(built.state_digest(), nudged.state_digest());

    // Replay of the log reproduces the session.
    let replayed = Session::replay(session(), built.orders(), 10).expect("replay");
    assert_eq!(replayed.state_digest(), built.state_digest());
    assert_eq!(replayed.network(), built.network());

    // Dropped: the replay differs.
    let dropped = Session::replay(session(), &[], 10).expect("replay");
    assert_ne!(dropped.state_digest(), built.state_digest());

    // Altered to cross the house: replay refuses it at its tick.
    let altered = [TimedOrder {
        at_tick: 5,
        order: build(&[A1, B0], [station(0, 1), station(1, 0)]),
    }];
    match Session::replay(session(), &altered, 10) {
        Err(ReplayError::Refused {
            index: 0,
            refusal: Refusal::Track(TrackRefusal::CrossesFootprint { slot: 9, .. }),
        }) => {}
        other => panic!("expected the altered path to be refused, got {other:?}"),
    }
}

#[test]
fn the_site_is_set_before_any_order() {
    let mut session = session();
    session.apply(between_stations()).expect("accepted");
    assert!(session.with_track_site(TrackSite::default()).is_none());
}

/// A join is exact: an end a hair away from its target is not on it, so the
/// rules cannot be checked at one point and the join made at another. Here
/// the station's point is on water by a fraction of a unit and the end is
/// just on land.
#[test]
fn a_join_is_exact() {
    let mut station_site = site(30.0);
    let wet: WorldPoint = [275.999_999_5, 800.0];
    station_site.stations.push(station_point(wet, 3, 0));
    let mut session = session_with(GRID, station_site);
    let refusal = refused(
        &mut session,
        build(&[[276.0, 800.0], [400.0, 800.0]], [station(3, 0), None]),
    );
    assert_eq!(refusal, TrackRefusal::JoinMismatch { end: 0 });
    let refusal = refused(
        &mut session,
        build(&[wet, [400.0, 800.0]], [station(3, 0), None]),
    );
    assert_eq!(refusal, TrackRefusal::InWater { point: 0 });
}

/// On the private fixture, a session that runs the saved route (57 pieces
/// of the train's itinerary) still lays track against the saved graph's
/// chain (61 pieces): its chain ends are the graph's ends, not the
/// itinerary's.
#[test]
fn a_saved_route_session_builds_against_the_saved_graph() {
    let (Some(home), Some(track)) = (
        std::env::var_os("RT3_HOME"),
        std::env::var_os("RT3_TRACK_SAVE"),
    ) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the saved-route chain check");
        return;
    };
    let bytes = std::fs::read(track).expect("save");
    let save = rt3_kit::save::from_bytes(&bytes).expect("save container");
    let cargo = engine::world::load_cargo(std::path::Path::new(&home)).expect("cargo");
    let (session, _) = Session::from_save_with_saved_route(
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
    let graph = TrackGraph::from_collection(&save.track).expect("graph");
    let full = Path::from_graph(&graph).expect("graph path");
    assert_ne!(
        session.path().unwrap().pieces.len(),
        full.pieces.len(),
        "the itinerary must differ from the graph for this check"
    );
    let world = session.track_world();
    let chain: Vec<(usize, bool)> = world
        .targets()
        .iter()
        .filter_map(|target| match target.kind {
            TargetKind::ChainEnd { piece, .. } => Some((piece, true)),
            TargetKind::InteriorPiece { piece, .. } => Some((piece, false)),
            TargetKind::StationPoint { .. } => None,
        })
        .collect();
    assert_eq!(chain.len(), full.pieces.len());
    let ends: Vec<usize> = chain
        .iter()
        .filter(|(_, end)| *end)
        .map(|(piece, _)| *piece)
        .collect();
    assert_eq!(ends, [full.pieces[0], *full.pieces.last().unwrap()]);
}

/// A free end on the saved chain between two pieces is on the chain: its
/// contact is the nearer piece (the first at equal distance), as the client
/// core snaps a click there. Replay refuses the same order.
#[test]
fn a_free_end_on_a_saved_leg_is_on_the_chain() {
    let mut built = session();
    let order = build(&[B0, [1045.0, 2000.0]], [station(1, 0), None]);
    let refusal = refused(&mut built, order.clone());
    assert_eq!(
        refusal,
        TrackRefusal::JunctionUnsupported {
            contact: Contact::Piece { piece: 1, chain: 0 }
        }
    );
    let log = [TimedOrder {
        at_tick: 0,
        order: order.clone(),
    }];
    match Session::replay(session(), &log, 1) {
        Err(ReplayError::Refused {
            index: 0,
            refusal: Refusal::Track(TrackRefusal::JunctionUnsupported { .. }),
        }) => {}
        other => panic!("expected the leg contact to be refused, got {other:?}"),
    }
    // Off the leg the end is free.
    built
        .apply(build(&[B0, [1045.0, 2010.0]], [station(1, 0), None]))
        .expect("an end beside the chain is free");
}

/// Station 0's east point and station 1's west point share a point. The
/// client core snaps there to the first, so a join that names the second is
/// one no client draft makes; the first is judged on its merits. After a
/// commit the client core starts the next path on the last path's end, so
/// that join is accepted at the shared point too.
#[test]
fn coincident_targets_resolve_as_the_client_snaps() {
    const P: WorldPoint = [500.0, 600.0];
    const X: WorldPoint = [900.0, 600.0];
    let coincident = TrackSite {
        footprints: Vec::new(),
        stations: vec![
            station_point(P, 0, 0),
            station_point(X, 0, 1),
            station_point(X, 1, 0),
        ],
    };
    let mut session = session_with(GRID, coincident);
    let refusal = refused(&mut session, build(&[P, X], [station(0, 0), station(1, 0)]));
    assert_eq!(refusal, TrackRefusal::JoinMismatch { end: 1 });
    let refusal = refused(&mut session, build(&[P, X], [station(0, 0), station(0, 1)]));
    assert_eq!(refusal, TrackRefusal::LoopUnsupported);

    session
        .apply(build(&[[500.0, 900.0], X], [None, station(0, 1)]))
        .expect("a path into station 0");
    // Station 1's point is now the first legal target at X, but the
    // continuation from the last path's end is what the client core drafts.
    session
        .apply(build(
            &[X, [1300.0, 600.0]],
            [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
        ))
        .expect("the continuation");
}
