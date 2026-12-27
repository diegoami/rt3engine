//! A game with costs (#356): what building takes from the company, what a
//! train earns, the upkeep, and the refusals of what it cannot pay for. The
//! same session without prices is a sandbox, where all of it is free.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::prices::{LocomotivePrice, Prices, Shortfall};
use engine::session::{
    BuyRefusal, Refusal, Session, SessionOrder, SessionRules, BUILT_STATION_BASE,
};
use engine::track::{station_track, BuildTrackPath, Join, Refusal as Track, StationRefusal};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;

const A: [f64; 2] = [1000.0, 1000.0];
const B: [f64; 2] = [2500.0, 1000.0];
/// From the end of A's own track to the start of B's.
const GAP: f64 = 1500.0 - 240.0;

fn sandbox(cash: f64) -> Session {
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
        company: CompanyRules {
            initial_cash: cash,
            ..CompanyRules::default()
        },
        policy: CompetitorPolicy::default(),
    };
    Session::from_map(world, 1840, rules).unwrap()
}

fn prices() -> Prices {
    Prices {
        station: 50_000.0,
        track_per_unit: 70.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![LocomotivePrice {
            name: "Planet Loco".to_string(),
            price: 10_000.0,
            upkeep: 6_000.0,
        }],
    }
}

fn game(cash: f64) -> Session {
    sandbox(cash).with_prices(prices()).unwrap()
}

fn station(at: [f64; 2]) -> SessionOrder {
    SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size: Default::default(),
    }
}

fn line() -> SessionOrder {
    let end = |path, end| Some(Join::CommittedEnd { path, end });
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![station_track(A, 0.0)[2], station_track(B, 0.0)[0]],
        joins: [end(0, 1), end(1, 0)],
    })
}

fn buy(locomotive: &str) -> SessionOrder {
    SessionOrder::BuyTrain {
        locomotive: locomotive.to_string(),
        cars: vec!["Boxcar".to_string(); 2],
    }
}

fn run() -> SessionOrder {
    SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![BUILT_STATION_BASE, BUILT_STATION_BASE + 1],
        dwell_ticks: 2,
    }
}

#[test]
fn building_and_buying_take_their_price_and_undo_pays_a_build_back() {
    let mut session = game(1_000_000.0);
    session.apply(station(A)).unwrap();
    session.apply(station(B)).unwrap();
    assert_eq!(session.player().cash, 900_000.0);
    session.apply(line()).unwrap();
    assert!((session.player().cash - (900_000.0 - 70.0 * GAP)).abs() < 1e-6);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert!((session.player().cash - 900_000.0).abs() < 1e-6);
    session.apply(SessionOrder::RemoveLastBuild).unwrap();
    assert!((session.player().cash - 950_000.0).abs() < 1e-6);
    session.apply(buy("Planet Loco")).unwrap();
    assert!((session.player().cash - 940_000.0).abs() < 1e-6);
    // An older kind of station costs the same.
    session
        .apply(SessionOrder::BuildStation {
            at: B,
            heading: 0.0,
        })
        .unwrap();
    assert!((session.player().cash - 890_000.0).abs() < 1e-6);
    assert!((session.yearly_upkeep() - (0.05 * 100_000.0 + 6_000.0)).abs() < 1e-6);
}

/// The last dollar can be spent, and one more cannot; a refusal changes
/// nothing and names both sums.
#[test]
fn what_the_company_cannot_pay_for_is_refused() {
    let whole = 100_000.0 + 70.0 * GAP;
    let mut session = game(whole);
    session.apply(station(A)).unwrap();
    session.apply(station(B)).unwrap();
    session.apply(line()).expect("exactly enough");
    assert_eq!(session.player().cash, 0.0);
    let digest = session.state_digest();
    assert_eq!(
        session.apply(buy("Planet Loco")),
        Err(Refusal::Buy(BuyRefusal::TooExpensive(Shortfall {
            cost: 10_000,
            cash: 0
        })))
    );
    assert_eq!(
        session.apply(station([4000.0, 1000.0])),
        Err(Refusal::Station(StationRefusal::TooExpensive(Shortfall {
            cost: 50_000,
            cash: 0
        })))
    );
    assert_eq!(session.state_digest(), digest);

    let mut session = game(whole - 1.0);
    session.apply(station(A)).unwrap();
    session.apply(station(B)).unwrap();
    assert_eq!(
        session.apply(line()),
        Err(Refusal::Track(Track::TooExpensive(Shortfall {
            cost: 88_200,
            cash: 88_199
        })))
    );
    assert_eq!(
        session.apply(buy("Toy Loco")),
        Err(Refusal::Buy(BuyRefusal::NoPrice))
    );
}

/// A trip earns by its cars and its distance, and each month takes a twelfth
/// of the year's upkeep. The log replays to the same state.
#[test]
fn a_train_earns_by_distance_and_the_railway_costs_its_upkeep() {
    let mut session = game(1_000_000.0);
    for order in [station(A), station(B), line(), buy("Planet Loco"), run()] {
        session.apply(order).unwrap();
    }
    let built = 100_000.0 + 70.0 * GAP;
    let start = session.player().cash;
    session.step_ticks(29);
    assert_eq!(session.player().cash, start);
    session.step_ticks(1);
    let month = (0.05 * built + 6_000.0) / 12.0;
    assert!((start - session.player().cash - month).abs() < 1e-6);
    session.step_ticks(270);
    let trip = session.trip_receipts().first().expect("a trip").clone();
    assert!((trip.distance - 1500.0).abs() < 1e-6);
    assert!((trip.fare - 20.0 * 2.0 * 1500.0).abs() < 1e-6);
    let fares: f64 = session
        .trip_receipts()
        .iter()
        .map(|trip| trip.fare - trip.tick_cost - trip.distance_cost)
        .sum();
    assert!((session.player().cash - (start + fares - 10.0 * month)).abs() < 1e-6);
    let replayed = Session::replay(game(1_000_000.0), session.orders(), 300).unwrap();
    assert_eq!(replayed.state_digest(), session.state_digest());
}

/// A sandbox builds with an empty purse and pays no upkeep; and the two
/// kinds of game never pass for each other.
#[test]
fn a_sandbox_is_free_and_is_another_game() {
    let mut session = sandbox(0.0);
    assert_ne!(session.state_digest(), game(0.0).state_digest());
    for order in [station(A), station(B), line(), buy("Toy Loco"), run()] {
        session.apply(order).unwrap();
    }
    assert_eq!(session.player().cash, 0.0);
    session.step_ticks(60);
    assert_eq!((session.player().cash, session.yearly_upkeep()), (0.0, 0.0));
    // Prices are a starting condition: not during play, and not bad ones.
    assert!(session.with_prices(prices()).is_none());
    let bad = Prices {
        station: f64::NAN,
        ..prices()
    };
    assert!(sandbox(0.0).with_prices(bad).is_none());
}

/// A game made before there were bridges: track over a lake lies on the water
/// and costs what track costs. The digest is the one
/// the engine gave it before.
#[test]
fn an_older_game_crosses_water_at_the_price_of_track() {
    let mut heights = vec![10.0; 3600];
    for row in 0..60 {
        for col in 20..30 {
            heights[row * 60 + col] = 0.0;
        }
    }
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 60,
            cols: 60,
            heights,
            nan_cells: 0,
            zero_cells: 600,
        },
        city_records: 0,
        building_records: 0,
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
    let mut session = Session::from_map(world, 1840, rules)
        .unwrap()
        .with_prices(prices())
        .unwrap();
    session
        .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![[1000.0, 1000.0], [3500.0, 1000.0]],
            joins: [None, None],
        }))
        .expect("over 1012 units of water in 1840");
    session.step_ticks(45);
    let paid = 70.0 * 2500.0;
    let upkeep = paid * 0.05 / 12.0;
    assert!((session.player().cash - (1_000_000.0 - paid - upkeep)).abs() < 1e-6);
    let digest: String = session
        .state_digest()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        digest,
        "eae1b40eb20790f4921e1f249655665c3d0f783d8dc894b372741748feb76552"
    );
}
