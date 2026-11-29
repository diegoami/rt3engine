//! Live session checks for milestone 7 claims C2 and C3.

use std::fs;
use std::path::PathBuf;

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Session, SessionRules};
use engine::world::{self, World};
use rt3_kit::rail::{self, TrackGraph, TrackPiece};
use rt3_kit::save::sha256;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::typed::{scan_family, CarType, CargoType, Locomotive};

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
    session.step_ticks(49);
    assert_eq!(session.tick, 49);
    assert_eq!(
        session.month(),
        0,
        "month 1 must not start before the declared boundary tick"
    );
    session.step_ticks(1);
    assert_eq!(session.tick, 50);
    assert_eq!(
        session.month(),
        1,
        "month 1 starts on the declared boundary tick"
    );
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

fn fixture() -> Option<(PathBuf, PathBuf)> {
    let home = PathBuf::from(std::env::var_os("RT3_HOME")?);
    let track = PathBuf::from(std::env::var_os("RT3_TRACK_SAVE")?);
    let track = if track.is_absolute() {
        track
    } else {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let candidate = repo.join(&track);
        if candidate.exists() {
            candidate
        } else {
            track
        }
    };
    Some((home, track))
}

fn catalogue_consist(home: &std::path::Path) -> Consist {
    let data = home.join("Data/EngineTypes");
    let locomotives = scan_family(&data, "lco", Locomotive::parse);
    let cars = scan_family(&data, "car", CarType::parse);
    let (_, planet) = locomotives
        .records
        .iter()
        .find(|(_, record)| record.name.starts_with("Planet"))
        .expect("Planet locomotive");
    let typed_cars: Vec<CarType> = cars
        .records
        .iter()
        .take(4)
        .map(|(_, record)| record.clone())
        .collect();
    Consist::new(planet, &typed_cars)
}

#[test]
fn private_fixture_acceptance_run_matches_the_golden() {
    let Some((home, track_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping fixture session check");
        return;
    };
    let map_path = home.join("maps/British Isles.gmp");
    let world = world::load(&map_path, &home).expect("world");
    let bytes = fs::read(&track_path).expect("save");
    let track = rail::track(&bytes).expect("track");
    let graph = TrackGraph::from_collection(&track).expect("graph");
    let path = Path::from_graph(&graph).expect("path");
    let stations = rail::stations(&bytes).expect("stations");
    let from = Station::from_record(&stations, 0, "Bath").expect("origin");
    let to = Station::from_record(&stations, 1, "Gloucester").expect("destination");
    let schedule = Schedule::new(
        vec![
            Stop {
                station: from,
                distance: 0.0,
                dwell_ticks: 5,
            },
            Stop {
                station: to,
                distance: path.length(),
                dwell_ticks: 0,
            },
        ],
        path.length(),
    )
    .expect("schedule");
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 24,
        seed: 0,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let mut session =
        Session::new(world, path, schedule, catalogue_consist(&home), rules).expect("session");
    session.step_ticks(29);
    assert_eq!(session.tick, 29);
    assert_eq!(
        session.month(),
        0,
        "month 1 must not start before the declared boundary tick"
    );
    session.step_ticks(1);
    assert_eq!(session.tick, 30);
    assert_eq!(
        session.month(),
        1,
        "month 1 starts on the declared boundary tick"
    );
    session.step_ticks(690);
    assert_eq!(session.tick, 720);
    assert_eq!(session.month(), 24);
    assert_eq!(
        hex(&session.state_digest()),
        "8c97f524dd83d1900c0191a8283ba4c656421ae895dec1969e62d831573e9d58"
    );
    assert_eq!(session.player.cash, 2_397.783_629_596_517_6);
    assert_eq!(session.player.trips, 3);
    assert_eq!(session.competitor.cash, 799.261_209_865_505_7);
    assert_eq!(session.competitor.trips, 1);

    let digest = session.state_digest();
    session.reset();
    session.step_ticks(720);
    assert_eq!(
        session.state_digest(),
        digest,
        "the fixture run must replay"
    );
}
