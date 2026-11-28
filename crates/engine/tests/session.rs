//! Live session checks for milestone 7 claims C2 and C3.

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Session, SessionRules};
use engine::world::World;
use rt3_kit::rail::{TrackGraph, TrackPiece};
use rt3_kit::save::sha256;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::typed::CargoType;

fn cargo(name: &str, price: f32, index: i32) -> CargoType {
    CargoType {
        name: name.to_string(),
        price,
        factor: 0.2,
        category: 0,
        icon: 0,
        car_type: "Boxcar".to_string(),
        index,
    }
}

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
        cargo: vec![cargo("Coal", 100.0, 0), cargo("Grain", 50.0, 1)],
    }
}

fn path() -> Path {
    Path::from_graph(&TrackGraph::from_pieces(vec![
        TrackPiece {
            origin: [0.0, 0.0, 0.0],
        },
        TrackPiece {
            origin: [15.0, 0.0, 0.0],
        },
        TrackPiece {
            origin: [30.0, 0.0, 0.0],
        },
    ]))
    .expect("path")
}

fn schedule(path: &Path) -> Schedule {
    Schedule::new(
        vec![
            Stop {
                station: Station {
                    slot: 0,
                    label: "A".to_string(),
                },
                distance: 0.0,
                dwell_ticks: 2,
            },
            Stop {
                station: Station {
                    slot: 1,
                    label: "B".to_string(),
                },
                distance: path.length(),
                dwell_ticks: 0,
            },
        ],
        path.length(),
    )
    .expect("schedule")
}

fn consist() -> Consist {
    Consist {
        locomotive: "Test Loco".to_string(),
        cars: vec!["Car A".to_string(), "Car B".to_string()],
    }
}

fn rules() -> SessionRules {
    SessionRules {
        ticks_per_month: 50,
        months: 1,
        seed: 7,
        company: CompanyRules::default(),
        policy: CompetitorPolicy {
            start_tick: 10,
            interval_ticks: 10,
        },
    }
}

fn session() -> Session {
    let path = path();
    Session::new(world(), path.clone(), schedule(&path), consist(), rules()).expect("session")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn session_steps_the_run_and_accrues_cash() {
    let mut session = session();
    session.step_ticks(50);
    assert_eq!(session.tick, 50);
    assert_eq!(session.month(), 1);
    assert!(session.finished());
    assert!(session.player.trips > 0);
    assert!(session.player.cash > 0.0);
    assert!(session.competitor.trips > 0);
    assert!(session.competitor.cash > 0.0);
    if let Some(train) = &session.player_train {
        let (_, position) = train.movement.position();
        assert!((0.0..=path().length()).contains(&position[0]));
    }
    assert!(session.cargo().iter().all(|cargo| cargo.stock.is_finite()));

    let lines = session.state_line();
    assert!(lines.contains("company player"));
    assert!(lines.contains("company competitor"));
    assert!(lines.contains("cargo 2"));
}

#[test]
fn session_replay_and_reset_are_byte_identical() {
    let mut first = session();
    first.step_ticks(25);
    let digest = first.state_digest();

    let mut second = session();
    second.step_ticks(25);
    assert_eq!(second.state_line(), first.state_line());
    assert_eq!(second.state_digest(), digest);
    assert_eq!(digest, sha256(first.state_line().as_bytes()));

    second.reset();
    assert_eq!(second.tick, 0);
    assert_eq!(second.player.trips, 0);
    second.step_ticks(25);
    assert_eq!(second.state_digest(), digest);
}

#[test]
fn competitor_waits_for_its_policy_tick() {
    let mut session = session();
    session.step_ticks(9);
    assert_eq!(session.competitor.trips, 0);
    assert!(session.competitor_train.is_none());
    session.step_ticks(1);
    assert!(session.competitor_train.is_some() || session.competitor.trips > 0);
}

#[test]
fn rejects_invalid_session_rules() {
    let path = path();
    let schedule = schedule(&path);
    for bad in [
        SessionRules {
            ticks_per_month: 0,
            ..rules()
        },
        SessionRules {
            months: 0,
            ..rules()
        },
        SessionRules {
            policy: CompetitorPolicy {
                start_tick: 10,
                interval_ticks: 0,
            },
            ..rules()
        },
        SessionRules {
            company: CompanyRules {
                fare_per_car_trip: -1.0,
                ..CompanyRules::default()
            },
            ..rules()
        },
    ] {
        assert!(Session::new(world(), path.clone(), schedule.clone(), consist(), bad).is_none());
    }
}

#[test]
fn session_digest_is_stable() {
    let mut session = session();
    session.step_ticks(50);
    assert_eq!(
        hex(&session.state_digest()),
        "097702ed1c0bc6808298563aa5003697d3b69662516f64de82e1177e1245947f"
    );
}
