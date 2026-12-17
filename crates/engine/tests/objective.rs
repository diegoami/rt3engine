//! The objective and the outcome (milestone 10, claim C7, #284): a
//! connection between two cities earns a medal by the year it is made, the
//! date passing the end of the last deadline's year loses the scenario, the
//! best outcome is kept, the session finishes at the scenario's end, and
//! the outcome is in the digest, replays and resets.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{
    Medal, Objective, Outcome, Place, ScenarioDate, Session, SessionOrder, SessionRules,
    BUILT_STATION_BASE,
};
use engine::track::{station_points, BuildTrackPath, Join, WorldPoint};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const TPM: u64 = 2;
const A: WorldPoint = [1000.0, 1500.0];
const B: WorldPoint = [2400.0, 1500.0];
/// Albany's station, away from the line between the other two.
const ALBANY_STATION: WorldPoint = [3400.0, 2600.0];

fn world() -> World {
    World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 40,
            cols: 60,
            heights: vec![10.0; 2400],
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    }
}

fn objective() -> Objective {
    Objective {
        cities: ["Boston".to_string(), "Buffalo".to_string()],
        gold: 1856,
        silver: 1861,
        bronze: 1866,
    }
}

fn session() -> Session {
    Session::from_map(
        world(),
        1840,
        SessionRules {
            ticks_per_month: TPM as u32,
            months: 1_000,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        },
    )
    .unwrap()
    .with_places(vec![
        Place {
            name: "Boston".to_string(),
            at: A,
        },
        Place {
            name: "Buffalo".to_string(),
            at: B,
        },
        Place {
            name: "Albany".to_string(),
            at: ALBANY_STATION,
        },
    ])
    .unwrap()
    .with_objective(objective())
    .unwrap()
}

fn join(station: usize, point: u8) -> Option<Join> {
    Some(Join::Station { station, point })
}

/// Boston and Buffalo joined by a path, at tick 0, and Albany a station
/// of its own to the south, with no track.
fn built() -> Session {
    let mut session = session();
    for at in [A, B, ALBANY_STATION] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
    let [_, a_ahead] = station_points(A, 0.0);
    let [b_behind, _] = station_points(B, 0.0);
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![a_ahead, b_behind],
            joins: [join(BUILT_STATION_BASE, 1), join(BUILT_STATION_BASE + 1, 0)],
        }))
        .unwrap();
    session
}

/// Boston and Albany joined, and Buffalo a station of its own.
fn boston_to_albany() -> Session {
    let mut session = session();
    for at in [A, B, ALBANY_STATION] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
    let [_, a_ahead] = station_points(A, 0.0);
    let [c_behind, _] = station_points(ALBANY_STATION, 0.0);
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![a_ahead, [2000.0, 2000.0], c_behind],
            joins: [join(BUILT_STATION_BASE, 1), join(BUILT_STATION_BASE + 2, 0)],
        }))
        .unwrap();
    session
}

/// The month index of January of `year` (the start is January 1840).
fn january(year: u32) -> u64 {
    u64::from(year - 1840) * 12
}

/// Runs to `months` months after the start, buys a train and dispatches it
/// between the stations given (by index).
fn connect(session: &mut Session, months: u64, stops: [usize; 2]) {
    session.step_ticks(months * TPM - session.tick());
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        })
        .unwrap();
    let train = session.player_train_id();
    session
        .apply(SessionOrder::AssignSchedule {
            train,
            stops: stops.map(|stop| BUILT_STATION_BASE + stop).to_vec(),
            dwell_ticks: 1,
        })
        .unwrap();
}

fn medal(year: u32, month: u8, medal: Medal) -> Outcome {
    Outcome::Medal {
        medal,
        date: ScenarioDate { year, month },
    }
}

#[test]
fn the_date_is_the_start_januarys_plus_the_months() {
    let mut session = session();
    assert_eq!(
        session.date(),
        Some(ScenarioDate {
            year: 1840,
            month: 1
        })
    );
    assert_eq!(session.date().unwrap().to_string(), "January 1840");
    session.step_ticks(13 * TPM);
    assert_eq!(session.date().unwrap().to_string(), "February 1841");
    session.step_ticks(11 * TPM);
    assert_eq!(session.date().unwrap().to_string(), "January 1842");
    assert_eq!(session.outcome(), Outcome::Pending);
}

#[test]
fn a_connection_earns_the_medal_of_its_year_and_each_boundary_holds() {
    for (months, expected) in [
        (0, medal(1840, 1, Medal::Gold)),
        (january(1856) + 11, medal(1856, 12, Medal::Gold)),
        (january(1857), medal(1857, 1, Medal::Silver)),
        (january(1861) + 11, medal(1861, 12, Medal::Silver)),
        (january(1862), medal(1862, 1, Medal::Bronze)),
        (january(1866) + 11, medal(1866, 12, Medal::Bronze)),
    ] {
        let mut session = built();
        assert_eq!(session.outcome(), Outcome::Pending);
        connect(&mut session, months, [0, 1]);
        assert_eq!(session.outcome(), expected, "at month {months}");
        assert!(!session.finished(), "the scenario runs on to its end");
    }
}

#[test]
fn the_date_passing_the_end_of_1866_loses_and_ends_the_session() {
    let mut session = built();
    session.step_ticks(january(1866) * TPM + 11 * TPM);
    assert_eq!(session.date().unwrap().to_string(), "December 1866");
    assert_eq!(session.outcome(), Outcome::Pending);
    assert!(!session.finished());
    session.step_ticks(TPM);
    assert_eq!(session.date().unwrap().to_string(), "January 1867");
    assert_eq!(
        session.outcome(),
        Outcome::Lost {
            date: ScenarioDate {
                year: 1867,
                month: 1
            }
        }
    );
    assert!(session.finished(), "the session ends with the scenario");
    // Time stops; nothing changes after it.
    let digest = session.state_digest();
    session.step_ticks(100);
    assert_eq!(session.state_digest(), digest);
}

#[test]
fn a_later_connection_changes_nothing() {
    // After a medal: a second schedule, later, keeps the first medal.
    let mut session = built();
    connect(&mut session, january(1857), [0, 1]);
    let kept = session.outcome();
    assert_eq!(kept, medal(1857, 1, Medal::Silver));
    connect(&mut session, january(1858), [1, 0]);
    assert_eq!(session.outcome(), kept);

    // After the loss.
    let mut lost = built();
    lost.step_ticks(january(1867) * TPM);
    let outcome = lost.outcome();
    assert!(matches!(outcome, Outcome::Lost { .. }));
    lost.apply(SessionOrder::BuyTrain {
        locomotive: "Planet Loco".to_string(),
        cars: Vec::new(),
    })
    .unwrap();
    let train = lost.player_train_id();
    lost.apply(SessionOrder::AssignSchedule {
        train,
        stops: vec![BUILT_STATION_BASE, BUILT_STATION_BASE + 1],
        dwell_ticks: 1,
    })
    .unwrap();
    assert_eq!(lost.outcome(), outcome);
}

#[test]
fn only_a_schedule_that_calls_at_both_cities_counts() {
    // Boston and Albany: Albany is not Buffalo.
    let mut session = boston_to_albany();
    connect(&mut session, 5, [0, 2]);
    assert!(session.player_route().is_some(), "a running schedule");
    assert_eq!(session.outcome(), Outcome::Pending);
    // Stations alone, and a track alone, are not a connection.
    let mut stations = session_with_stations_only();
    stations.step_ticks(20 * TPM);
    assert_eq!(stations.outcome(), Outcome::Pending);
    let mut track = built();
    track.step_ticks(20 * TPM);
    assert_eq!(track.outcome(), Outcome::Pending);
    // Buffalo first and Boston after counts as well: both are called at.
    let mut reversed = built();
    connect(&mut reversed, 5, [1, 0]);
    assert_eq!(reversed.outcome(), medal(1840, 6, Medal::Gold));
}

fn session_with_stations_only() -> Session {
    let mut session = session();
    for at in [A, B] {
        session
            .apply(SessionOrder::BuildStation { at, heading: 0.0 })
            .unwrap();
    }
    session
}

#[test]
fn the_outcome_is_in_the_digest_and_replays_and_resets() {
    let mut live = built();
    connect(&mut live, january(1857), [0, 1]);
    live.step_ticks(30 * TPM);
    let log = live.orders().to_vec();
    let to = live.tick();
    let replayed = Session::replay(built_boot(), &log, to).expect("replay");
    assert_eq!(replayed.outcome(), live.outcome());
    assert_eq!(replayed.state_digest(), live.state_digest());
    assert_eq!(replayed.date(), live.date());

    // A medal differing only in its year differs in the digest.
    let mut other = built();
    connect(&mut other, january(1858), [0, 1]);
    other.step_ticks(live.tick() - other.tick());
    assert_ne!(other.state_digest(), live.state_digest());

    // The objective is a boot input: another deadline is another session.
    let mut changed = objective();
    changed.gold = 1855;
    let rival = Session::from_map(
        world(),
        1840,
        SessionRules {
            ticks_per_month: TPM as u32,
            months: 1_000,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        },
    )
    .unwrap()
    .with_places(vec![])
    .unwrap()
    .with_objective(changed)
    .unwrap();
    assert_ne!(rival.state_digest(), session().state_digest());

    live.reset();
    assert_eq!(live.outcome(), Outcome::Pending);
    assert_eq!(live.state_digest(), session().state_digest());
}

/// The boot session of `built()`: the orders at tick 0 are replayed from the
/// log, so the replay starts from the session before them.
fn built_boot() -> Session {
    session()
}

#[test]
fn the_objective_is_refused_where_it_has_no_meaning() {
    let bad = |gold, silver, bronze| Objective {
        cities: ["Boston".to_string(), "Buffalo".to_string()],
        gold,
        silver,
        bronze,
    };
    let fresh = || {
        Session::from_map(
            world(),
            1840,
            SessionRules {
                ticks_per_month: 2,
                months: 12,
                seed: 0,
                company: CompanyRules::default(),
                policy: CompetitorPolicy::default(),
            },
        )
        .unwrap()
    };
    assert!(fresh().with_objective(bad(1856, 1861, 1866)).is_some());
    assert!(
        fresh().with_objective(bad(1856, 1855, 1866)).is_none(),
        "backwards"
    );
    assert!(
        fresh().with_objective(bad(1839, 1861, 1866)).is_none(),
        "before the start"
    );
    assert!(fresh().with_objective(bad(1856, 1861, 9999)).is_none());
    let mut late = fresh();
    late.step_ticks(1);
    late.apply(SessionOrder::SetHorizon { months: Some(13) })
        .unwrap();
    assert!(late.with_objective(objective()).is_none(), "after an order");
}

#[test]
fn the_horizon_cannot_carry_the_session_past_the_scenarios_end() {
    let mut session = built();
    session
        .apply(SessionOrder::SetHorizon { months: None })
        .unwrap();
    session.step_ticks(january(1867) * TPM + 500);
    assert!(session.finished());
    assert_eq!(session.date().unwrap().year, 1867);
    assert_eq!(session.tick(), january(1867) * TPM);
}
