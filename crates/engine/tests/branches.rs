//! Branches: track that leaves a line in its middle, and trains that find
//! their way over it (#360).

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{
    Refusal, Session, SessionOrder, SessionRules, UndoRefusal, BUILT_STATION_BASE,
};
use engine::track::{path_length, BuildTrackPath, Join, WorldPoint};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const A: usize = BUILT_STATION_BASE;
const B: usize = A + 1;
const C: usize = A + 2;
const BRANCH: Option<Join> = Some(Join::Branch { path: 0 });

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
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 48,
        seed: 1,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    Session::from_map(world, 1840, rules).unwrap()
}

fn track(points: &[WorldPoint], joins: [Option<Join>; 2]) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: points.to_vec(),
        joins,
    })
}

fn stand(path: usize, at: WorldPoint) -> SessionOrder {
    SessionOrder::BuildStationOnTrack {
        path,
        at,
        flipped: false,
        size: Default::default(),
    }
}

/// The branch from the middle of the line, bearing away to the east.
const OFF: [WorldPoint; 4] = [
    [2000.0, 1000.0],
    [2200.0, 1100.0],
    [2300.0, 1300.0],
    [2300.0, 2500.0],
];

/// A line from west to east with a station near each end (A and B).
fn line() -> Session {
    let mut session = session();
    session
        .apply(track(&[[800.0, 1000.0], [4400.0, 1000.0]], [None, None]))
        .unwrap();
    session.apply(stand(0, [1000.0, 1000.0])).unwrap();
    session.apply(stand(0, [4200.0, 1000.0])).unwrap();
    session
}

/// The line, a branch from its middle and a station on that (C).
fn branched() -> Session {
    let mut session = line();
    session.apply(track(&OFF, [BRANCH, None])).expect("branch");
    session.apply(stand(1, [2300.0, 2300.0])).unwrap();
    session
}

fn run(session: &mut Session, stops: &[usize]) -> Vec<WorldPoint> {
    if session.player_consist().is_none() {
        session
            .apply(SessionOrder::BuyTrain {
                locomotive: "Planet Loco".to_string(),
                cars: vec!["Boxcar".to_string()],
            })
            .unwrap();
    }
    session
        .apply(SessionOrder::AssignSchedule {
            train: session.player_train_id(),
            stops: stops.to_vec(),
            dwell_ticks: 2,
        })
        .expect("the stops are joined");
    let (path, _) = session.player_route().unwrap();
    path.points.iter().map(|at| [at[0], at[1]]).collect()
}

#[test]
fn a_branch_joins_its_station_to_both_ends_of_the_line() {
    let mut session = branched();
    let places = session.station_places();
    assert_eq!(places.len(), 3);
    assert!(places.iter().all(|place| place.chain == 0));
    let chains = session.chains();
    assert_eq!((chains.len(), chains[0].lines.len()), (1, 2));

    let way = run(&mut session, &[A, C]);
    let expected: Vec<WorldPoint> = [[1000.0, 1000.0]]
        .into_iter()
        .chain(OFF[..3].iter().copied())
        .chain([[2300.0, 2300.0]])
        .collect();
    assert_eq!(way, expected);
    // From the other end the train turns round where the line parts.
    let way = run(&mut session, &[C, B]);
    assert_eq!(way.first(), Some(&[2300.0, 2300.0]));
    assert_eq!(way[way.len() - 2..], [OFF[0], [4200.0, 1000.0]]);
    // All three, and back to the first.
    let way = run(&mut session, &[A, B, C, A]);
    assert_eq!(way.first(), way.last());

    // It arrives, and earns.
    session.step_ticks(3_000);
    assert!(!session.trip_receipts().is_empty());
}

#[test]
fn undo_takes_a_branch_back_and_leaves_the_line_as_it_was() {
    let mut session = line();
    let before = session.network().clone();
    session.apply(track(&OFF, [BRANCH, None])).unwrap();
    assert_eq!(
        session.network().paths()[0].len(),
        5,
        "a point at the switch"
    );
    // A second branch from the same point, then both go again.
    let mirrored = OFF.map(|[x, z]| [x, 2000.0 - z]);
    session
        .apply(track(&mirrored[..3], [BRANCH, None]))
        .unwrap();
    assert_eq!(session.network().paths()[0].len(), 5);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert_eq!(*session.network(), before);
}

#[test]
fn a_branch_a_train_runs_on_stays_and_one_beside_its_way_can_go() {
    let mut session = branched();
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    // On the branch's end stands no station now; put one back and run there.
    session.apply(stand(1, [2300.0, 2300.0])).unwrap();
    run(&mut session, &[A, C]);
    let refused = session.apply(SessionOrder::RemoveLastBuild);
    assert!(matches!(
        refused,
        Err(Refusal::Undo(UndoRefusal::TrainOnTrack { .. }))
    ));
    let way = run(&mut session, &[A, B]);
    session.step_ticks(20);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    let (path, _) = session.player_route().expect("the train keeps its route");
    assert_eq!(path.points.len(), way.len());
    session.step_ticks(2_000);
    assert!(!session.trip_receipts().is_empty());
}

#[test]
fn a_branch_leaves_along_the_line_or_not_at_all() {
    let mut session = line();
    let name = |session: &mut Session, points: &[WorldPoint], joins| match session
        .apply(track(points, joins))
    {
        Err(Refusal::Track(refusal)) => refusal.name(),
        other => panic!("{other:?}"),
    };
    let from = OFF[0];
    let across = [from, [2000.0, 1500.0]];
    assert_eq!(name(&mut session, &across, [BRANCH, None]), "TooSharp");
    // Beside the line, at its free end, and off a path that is not there.
    let beside = [[2000.0, 1010.0], [2300.0, 1100.0]];
    assert_eq!(name(&mut session, &beside, [BRANCH, None]), "JoinMismatch");
    let end = [[4400.0, 1000.0], [4700.0, 1100.0]];
    assert_eq!(name(&mut session, &end, [BRANCH, None]), "JoinMismatch");
    let nowhere = [Some(Join::Branch { path: 9 }), None];
    assert_eq!(name(&mut session, &OFF, nowhere), "JoinMismatch");
    // An end that touches the line without saying so is still refused.
    let silent = [from, [2300.0, 1200.0]];
    assert_eq!(name(&mut session, &silent, [None, None]), "Unconnected");
    // Along the line itself there is track already.
    let over = [from, [2300.0, 1000.0], [2600.0, 1200.0]];
    assert_eq!(name(&mut session, &over, [BRANCH, None]), "OverTrack");
    // Either way along the line is good.
    for to in [[2300.0, 1200.0], [1700.0, 1200.0]] {
        session.apply(track(&[from, to], [BRANCH, None])).unwrap();
    }
}

#[test]
fn a_station_keeps_its_own_track_clear() {
    let mut session = session();
    let at = [2000.0, 2000.0];
    session
        .apply(SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        })
        .unwrap();
    let own = session.network().paths()[0].clone();
    let end = own[2];
    session
        .apply(track(
            &[end, [end[0] + 900.0, end[1]]],
            [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
        ))
        .unwrap();
    let away = |from: WorldPoint| [from, [from[0] + 300.0, from[1] + 250.0]];
    let refused = session.apply(track(&away(own[1]), [BRANCH, None]));
    assert!(matches!(refused, Err(Refusal::Track(_))), "{refused:?}");
    // At the end of the platform the track that goes on from it branches.
    session
        .apply(track(&away(end), [Some(Join::Branch { path: 1 }), None]))
        .expect("a branch at the station's throat");
    assert_eq!(session.chains().len(), 1);
    // And a branch may branch.
    let middle = [end[0] + 150.0, end[1] + 125.0];
    session
        .apply(track(
            &[middle, [middle[0] + 300.0, middle[1] + 50.0]],
            [Some(Join::Branch { path: 2 }), None],
        ))
        .expect("a branch off a branch");
    assert_eq!(session.chains().len(), 1);
    assert_eq!(session.chains()[0].lines.len(), 3);
}

/// Two ways between two stations: the train takes the shorter one, unless it
/// would have to turn round for it.
#[test]
fn a_train_takes_the_shorter_way_round_a_loop() {
    let mut session = line();
    let detour = [
        [1500.0, 1000.0],
        [1800.0, 1200.0],
        [2600.0, 1200.0],
        [2900.0, 1000.0],
    ];
    session.apply(track(&detour, [BRANCH, BRANCH])).unwrap();
    let way = run(&mut session, &[A, B]);
    assert!((path_length(&way) - 3200.0).abs() < 1e-6, "{way:?}");
    // A station on the detour is reached over it, and left the same way on.
    session.apply(stand(1, [2200.0, 1200.0])).unwrap();
    let way = run(&mut session, &[A, C, B]);
    let round = 500.0 + path_length(&detour) + 1300.0;
    assert!((path_length(&way) - round).abs() < 1e-6, "{way:?}");
}

#[test]
fn a_line_may_close_on_itself() {
    let mut session = session();
    let half = [
        [2000.0, 1000.0],
        [3000.0, 1000.0],
        [3200.0, 1080.0],
        [3300.0, 1230.0],
        [3300.0, 1370.0],
        [3200.0, 1520.0],
        [3000.0, 1600.0],
        [2000.0, 1600.0],
    ];
    session.apply(track(&half, [None, None])).unwrap();
    let back = [
        half[7],
        [1800.0, 1520.0],
        [1700.0, 1370.0],
        [1700.0, 1230.0],
        [1800.0, 1080.0],
        half[0],
    ];
    let end = |end| Some(Join::CommittedEnd { path: 0, end });
    session.apply(track(&back, [end(1), end(0)])).unwrap();
    let chain = &session.chains()[0];
    assert_eq!(chain.points.len(), half.len() + back.len() - 2);
    assert_eq!(chain.lines[0].points.first(), chain.lines[0].points.last());
    assert!(session.network().all_free_ends().is_empty());

    session.apply(stand(0, [2200.0, 1000.0])).unwrap();
    session.apply(stand(0, [2100.0, 1600.0])).unwrap();
    let way = run(&mut session, &[A, B]);
    // West over the second path is the short way.
    assert!(way.contains(&back[2]), "{way:?}");
    assert!(path_length(&way) < 1500.0);
}

#[test]
fn an_order_log_with_a_branch_replays() {
    let mut session = branched();
    run(&mut session, &[A, C]);
    session.step_ticks(100);
    let replayed = Session::replay(self::session(), session.orders(), session.tick()).unwrap();
    assert_eq!(replayed.state_digest(), session.state_digest());
    let text = session.orders()[3].order.canonical();
    assert!(text.ends_with("branch:0 free"), "{text}");
}

/// Track may cross other track, but trains only change lines at a branch.
#[test]
fn track_that_only_crosses_joins_nothing() {
    let mut session = line();
    let over = [
        [2000.0, 1000.0],
        [2200.0, 1100.0],
        [2500.0, 1100.0],
        [2900.0, 850.0],
        [3900.0, 850.0],
    ];
    session.apply(track(&over, [BRANCH, None])).unwrap();
    session.apply(stand(1, [3700.0, 850.0])).unwrap();
    let way = run(&mut session, &[A, C]);
    let along = 1000.0 + path_length(&over) - 200.0;
    assert!((path_length(&way) - along).abs() < 1e-6, "{way:?}");
}

#[test]
fn an_undone_station_takes_its_name_with_it() {
    let mut session = branched();
    let name = |name: &str| SessionOrder::NameStation {
        station: C,
        name: name.to_string(),
    };
    session.apply(name("The Pits")).unwrap();
    assert_eq!(session.station_name(C), Some("The Pits"));
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    // The next one has its number, but a name of its own.
    session.apply(stand(1, [2300.0, 2300.0])).unwrap();
    assert!(session.built_stations().iter().any(|one| one.id == C));
    assert_eq!(session.station_name(C), None);
}
