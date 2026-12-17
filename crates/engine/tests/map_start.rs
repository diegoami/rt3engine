//! Scenario start from a map with no save (milestone 10, claim C4, #281):
//! the session has a company with the declared cash, the scenario's start
//! year, and no track, station, train or competitor run; its digest covers
//! the start state; a replay from an empty log reproduces it.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{
    DispatchRefusal, Refusal, ReplayError, ScenarioStart, Session, SessionOrder, SessionRules,
    TimedOrder, SCENARIO_START_CASH,
};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::typed::CargoType;

fn world() -> World {
    World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 2,
            cols: 2,
            heights: vec![0.0; 4],
            nan_cells: 0,
            zero_cells: 4,
        },
        city_records: 2,
        building_records: 3,
        cargo: vec![CargoType {
            name: "Coal".to_string(),
            price: 100.0,
            factor: 0.2,
            category: 0,
            icon: 0,
            car_type: "Hopper".to_string(),
            index: 0,
        }],
    }
}

fn rules() -> SessionRules {
    SessionRules {
        ticks_per_month: 10,
        months: 6,
        seed: 3,
        company: CompanyRules {
            initial_cash: SCENARIO_START_CASH,
            ..CompanyRules::default()
        },
        // The competitor would start at tick 5 if it had a path.
        policy: CompetitorPolicy {
            start_tick: 5,
            interval_ticks: 5,
        },
    }
}

fn session() -> Session {
    Session::from_map(world(), 1840, rules()).expect("a map start")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn a_map_start_has_the_declared_company_and_year_and_nothing_built() {
    let session = session();
    assert_eq!(session.scenario_start(), Some(ScenarioStart { year: 1840 }));
    assert_eq!(session.player().cash, 250_000.0);
    assert_eq!(session.player().trips, 0);
    assert_eq!(session.tick(), 0);
    assert!(session.path().is_none());
    assert!(session.schedule().is_none());
    assert!(session.consist().is_none());
    assert!(session.player_consist().is_none());
    assert!(session.player_route().is_none());
    assert!(session.player_train().is_none());
    assert!(session.station_attachments().is_empty());
    assert!(session.chains().is_empty());
    assert!(session.network().paths().is_empty());
    assert!(session.track_site().footprints.is_empty());
}

#[test]
fn no_train_runs_and_no_competitor_without_a_path() {
    let mut session = session();
    session.step_ticks(40);
    assert_eq!(session.tick(), 40);
    assert!(session.player_train().is_none());
    assert!(session.competitor_train().is_none());
    assert_eq!(session.competitor().trips, 0);
    assert_eq!(session.player().trips, 0);
    assert_eq!(session.player().cash, 250_000.0);
    assert_eq!(session.month(), 4);
}

#[test]
fn the_digest_covers_the_start_year_and_the_cash() {
    let base = session().state_digest();
    assert_eq!(base, session().state_digest(), "the start is deterministic");
    let other_year = Session::from_map(world(), 1841, rules())
        .unwrap()
        .state_digest();
    assert_ne!(base, other_year, "the start year is in the digest");
    let mut poorer = rules();
    poorer.company.initial_cash = 1.0;
    let other_cash = Session::from_map(world(), 1840, poorer)
        .unwrap()
        .state_digest();
    assert_ne!(base, other_cash, "the starting cash is in the digest");
    let mut other_world = world();
    other_world.map_name = "elsewhere".to_string();
    assert_ne!(
        base,
        Session::from_map(other_world, 1840, rules())
            .unwrap()
            .state_digest(),
        "the map is in the digest"
    );
}

#[test]
fn a_map_start_is_refused_for_unusable_rules() {
    assert!(Session::from_map(world(), 0, rules()).is_none());
    assert!(Session::from_map(world(), 10_000, rules()).is_none());
    let mut zero = rules();
    zero.ticks_per_month = 0;
    assert!(Session::from_map(world(), 1840, zero).is_none());
    let mut negative = rules();
    negative.company.initial_cash = -1.0;
    assert!(Session::from_map(world(), 1840, negative).is_none());
}

#[test]
fn the_first_order_lands_at_tick_zero_and_replays_from_an_empty_log() {
    let mut live = session();
    live.apply(SessionOrder::SetHorizon { months: Some(12) })
        .expect("the first order at tick 0");
    assert_eq!(live.orders().len(), 1);
    assert_eq!(live.orders()[0].at_tick, 0);
    live.step_ticks(25);

    // An empty log reproduces the start.
    let empty = Session::replay(session(), &[], 0).expect("replay");
    assert_eq!(empty.state_digest(), session().state_digest());

    // The one order reproduces the live run.
    let log = live.orders().to_vec();
    let replayed = Session::replay(session(), &log, 25).expect("replay");
    assert_eq!(hex(&replayed.state_digest()), hex(&live.state_digest()));
}

#[test]
fn a_purchase_at_tick_zero_replays_and_a_train_still_has_no_route() {
    let mut live = session();
    live.apply(SessionOrder::BuyTrain {
        locomotive: "Planet Loco".to_string(),
        cars: vec!["Boxcar".to_string()],
    })
    .expect("a purchase at tick 0");
    assert_eq!(live.player_train_id(), 1);
    assert_eq!(live.player_consist().unwrap().locomotive, "Planet Loco");
    live.step_ticks(20);
    assert!(live.player_train().is_none(), "no route, so no trip");
    let log: Vec<TimedOrder> = live.orders().to_vec();
    let replayed = Session::replay(session(), &log, 20).expect("replay");
    assert_eq!(replayed.state_digest(), live.state_digest());
    assert!(matches!(
        Session::replay(
            session(),
            &[TimedOrder {
                at_tick: 0,
                order: SessionOrder::SetHorizon { months: Some(3) },
            }],
            0,
        ),
        Err(ReplayError::Refused {
            refusal: Refusal::HorizonNotRaised { .. },
            ..
        })
    ));
}

#[test]
fn a_schedule_is_refused_until_a_train_is_bought_and_stations_exist() {
    let mut session = session();
    let before = session.state_digest();
    assert_eq!(
        session.apply(SessionOrder::AssignSchedule {
            train: 0,
            stops: vec![0, 1],
            dwell_ticks: 1,
        }),
        Err(Refusal::Dispatch(DispatchRefusal::UnknownTrain {
            train: 0
        })),
        "there is no train yet, whatever its id"
    );
    assert_eq!(session.state_digest(), before, "a refusal changes nothing");
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        })
        .unwrap();
    assert_eq!(
        session.apply(SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![0, 1],
            dwell_ticks: 1,
        }),
        Err(Refusal::Dispatch(DispatchRefusal::StopNotOnChain {
            station: 0
        })),
        "a station must be on a chain, and none is built yet"
    );
}

#[test]
fn reset_returns_to_the_start() {
    let mut session = session();
    let start = session.state_digest();
    session
        .apply(SessionOrder::BuyTrain {
            locomotive: "Planet Loco".to_string(),
            cars: vec![],
        })
        .unwrap();
    session.step_ticks(30);
    assert_ne!(session.state_digest(), start);
    session.reset();
    assert_eq!(session.state_digest(), start);
    assert!(session.player_consist().is_none());
    assert_eq!(session.player_train_id(), 0);
    assert_eq!(session.scenario_start(), Some(ScenarioStart { year: 1840 }));
}
