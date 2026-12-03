//! Live session checks for milestone 7 claims C2 and C3.

use std::fs;
use std::path::PathBuf;

use engine::company::{CompanyRules, CompetitorPolicy};
use engine::movement::Path;
use engine::schedule::{Consist, Schedule, Station, Stop};
use engine::session::{Refusal, ReplayError, Session, SessionOrder, SessionRules, TimedOrder};
use engine::world::{self, World};
use rt3_kit::cities::CityCollection;
use rt3_kit::fixed::FixedBlobCollection;
use rt3_kit::rail::{self, TrackGraph, TrackPiece};
use rt3_kit::save::{self, sha256, SaveGame};
use rt3_kit::sparse::SparseBlobCollection;
use rt3_kit::terrain::HeightGrid;
use rt3_kit::tiles::TileSections;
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
        "371143630b0b768f883f3809d50c3cc5da97918013a135fe7183666034ad9029"
    );
}

#[test]
fn session_digest_covers_the_ai_schedule() {
    // Two sessions equal in every other field must differ when only the
    // next-start counters differ (M9 claim C3).
    let base = session();
    let mut player = session();
    player.player_next_start += 1;
    let mut competitor = session();
    competitor.competitor_next_start += 1;
    assert_ne!(base.state_digest(), player.state_digest());
    assert_ne!(base.state_digest(), competitor.state_digest());
    assert_ne!(player.state_digest(), competitor.state_digest());
}

fn horizon(months: Option<u32>) -> SessionOrder {
    SessionOrder::SetHorizon { months }
}

fn timed(at_tick: u64, months: Option<u32>) -> TimedOrder {
    TimedOrder {
        at_tick,
        order: horizon(months),
    }
}

#[test]
fn one_horizon_bounds_the_clock_and_the_economy() {
    // The boot horizon is one month of 50 ticks: the clock and the economy
    // stop together.
    let mut session = session();
    session.step_ticks(80);
    assert_eq!((session.tick, session.month()), (50, 1));
    assert!(session.finished());
    assert_eq!(session.horizon_ticks(), Some(50));

    // Raising it moves both bounds: the economy steps past the old bound.
    session.apply(horizon(Some(3))).expect("raise the horizon");
    assert!(!session.finished());
    session.step_ticks(75);
    assert_eq!((session.tick, session.month()), (125, 2));
    session.step_ticks(1_000);
    assert_eq!((session.tick, session.month()), (150, 3));
    assert!(session.finished());

    // No horizon: both are unbounded.
    session.apply(horizon(None)).expect("remove the horizon");
    assert_eq!(session.horizon_ticks(), None);
    session.step_ticks(400);
    assert_eq!((session.tick, session.month()), (550, 11));
    assert!(!session.finished());
    assert_eq!(session.orders(), [timed(50, Some(3)), timed(150, None)]);
}

#[test]
fn a_horizon_that_is_not_raised_is_refused_and_changes_nothing() {
    let mut session = session();
    session.step_ticks(20);
    let before = session.state_line();
    for months in [Some(0), Some(1)] {
        assert_eq!(
            session.apply(horizon(months)),
            Err(Refusal::HorizonNotRaised {
                current: Some(1),
                requested: months,
            })
        );
    }
    assert_eq!(session.state_line(), before);

    // At the ceiling, removing the bound would raise nothing.
    let mut ceiling = session.clone();
    ceiling
        .apply(horizon(Some(u32::MAX)))
        .expect("raise to the ceiling");
    assert_eq!(
        ceiling.apply(horizon(None)),
        Err(Refusal::HorizonNotRaised {
            current: Some(u32::MAX),
            requested: None,
        })
    );
    assert_eq!(ceiling.orders().len(), 1);

    session.apply(horizon(None)).expect("remove the horizon");
    let unbounded = session.state_line();
    for months in [None, Some(40)] {
        assert_eq!(
            session.apply(horizon(months)),
            Err(Refusal::HorizonNotRaised {
                current: None,
                requested: months,
            })
        );
    }
    assert_eq!(session.state_line(), unbounded);
}

/// The live run: orders at ticks 50 and 80, stopped at tick 150.
fn live_run() -> Session {
    let mut live = session();
    live.step_ticks(50);
    live.apply(horizon(Some(2))).expect("first raise");
    live.step_ticks(30);
    live.apply(horizon(Some(4))).expect("second raise");
    live.step_ticks(70);
    assert_eq!(live.tick, 150);
    live
}

#[test]
fn replay_of_timed_orders_matches_the_live_run() {
    let live = live_run();
    let replayed = Session::replay(session(), live.orders(), 150).expect("replay");
    assert_eq!(replayed.state_line(), live.state_line());

    // Resume from a checkpoint between the orders: replay the orders applied
    // by then up to the checkpoint's tick, then continue as the live run
    // did. The resumed run reaches the uninterrupted run's digest.
    let mut resumed = Session::replay(session(), &live.orders()[..1], 60).expect("checkpoint");
    resumed.step_ticks(20);
    resumed.apply(horizon(Some(4))).expect("second raise");
    resumed.step_ticks(70);
    assert_eq!(resumed.state_digest(), live.state_digest());
}

#[test]
fn replay_refuses_with_named_reasons() {
    assert_eq!(
        Session::replay(session(), &[timed(60, Some(2))], 60).unwrap_err(),
        ReplayError::HorizonReached {
            index: Some(0),
            at_tick: 60,
            tick: 50,
        }
    );
    assert_eq!(
        Session::replay(session(), &[timed(50, Some(2)), timed(40, Some(3))], 60).unwrap_err(),
        ReplayError::Backwards {
            index: Some(1),
            at_tick: 40,
            tick: 50,
        }
    );
    assert_eq!(
        Session::replay(session(), &[timed(10, Some(1))], 20).unwrap_err(),
        ReplayError::Refused {
            index: 0,
            refusal: Refusal::HorizonNotRaised {
                current: Some(1),
                requested: Some(1),
            },
        }
    );
    assert_eq!(
        Session::replay(session(), &[], 51).unwrap_err(),
        ReplayError::HorizonReached {
            index: None,
            at_tick: 51,
            tick: 50,
        }
    );
    assert_eq!(
        Session::replay(session(), &[timed(30, None)], 20).unwrap_err(),
        ReplayError::Backwards {
            index: None,
            at_tick: 20,
            tick: 30,
        }
    );
}

#[test]
fn session_digest_covers_the_applied_orders() {
    // Equal sessions that differ only in an accepted order, or in the tick
    // it was applied at, have different digests; a replay whose log drops
    // or alters the order does not reproduce the live digest.
    let live = live_run();
    let digest = live.state_digest();
    assert_eq!(
        Session::replay(session(), &live.orders()[..1], 150).unwrap_err(),
        ReplayError::HorizonReached {
            index: None,
            at_tick: 150,
            tick: 100,
        }
    );
    assert_eq!(
        Session::replay(session(), &live.orders()[1..], 150).unwrap_err(),
        ReplayError::HorizonReached {
            index: Some(0),
            at_tick: 80,
            tick: 50,
        }
    );
    for altered in [
        vec![timed(50, Some(2)), timed(80, Some(5))],
        vec![timed(50, Some(2)), timed(81, Some(4))],
        vec![timed(49, Some(2)), timed(80, Some(4))],
    ] {
        let replayed = Session::replay(session(), &altered, 150).expect("altered replay");
        assert_eq!(replayed.tick, 150);
        assert_ne!(replayed.state_digest(), digest, "{altered:?}");
    }

    // Before any later step: one accepted order alone changes the digest.
    let mut bounded = session();
    bounded.step_ticks(10);
    let mut raised = bounded.clone();
    raised.apply(horizon(Some(2))).expect("raise");
    assert_ne!(raised.state_digest(), bounded.state_digest());
    let mut unbounded = bounded.clone();
    unbounded.apply(horizon(None)).expect("remove");
    assert_ne!(unbounded.state_digest(), raised.state_digest());
}

fn tick_line(session: &Session) -> String {
    session
        .state_line()
        .lines()
        .find(|line| line.starts_with("tick "))
        .expect("tick line")
        .to_string()
}

#[test]
fn the_tick_line_carries_the_horizon_in_force() {
    let mut session = session();
    session.step_ticks(10);
    assert_eq!(tick_line(&session), "tick 10 0 1");
    session.apply(horizon(Some(3))).expect("raise");
    assert_eq!(tick_line(&session), "tick 10 0 3");
    session.apply(horizon(None)).expect("remove");
    assert_eq!(tick_line(&session), "tick 10 0 none");
    let orders: Vec<_> = session
        .state_line()
        .lines()
        .skip_while(|line| !line.starts_with("orders "))
        .map(str::to_string)
        .collect();
    assert_eq!(
        orders,
        [
            "orders 2",
            "order 10 set-horizon 3",
            "order 10 set-horizon none"
        ]
    );
}

#[test]
fn the_digest_tells_apart_histories_that_end_alike() {
    // Same order ticks, same final tick, month and horizon; only the first
    // order's payload differs, so only the order lines tell them apart.
    let run = |first: u32| {
        let mut session = session();
        session.step_ticks(50);
        session.apply(horizon(Some(first))).expect("first raise");
        session.step_ticks(30);
        session.apply(horizon(Some(4))).expect("second raise");
        session.step_ticks(70);
        session
    };
    let (two, three) = (run(2), run(3));
    assert_eq!(tick_line(&two), tick_line(&three));
    assert_eq!(two.month(), three.month());
    assert_ne!(two.state_digest(), three.state_digest());
}

#[test]
fn reset_restores_the_boot_horizon_and_clears_the_orders() {
    let fresh = session();
    let mut session = session();
    session.step_ticks(50);
    session.apply(horizon(Some(2))).expect("raise");
    session.step_ticks(60);
    session.apply(horizon(None)).expect("remove");
    session.step_ticks(10);
    session.reset();
    assert_eq!(session.state_line(), fresh.state_line());
    assert_eq!(session.horizon_months(), Some(1));
    assert!(session.orders().is_empty());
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
        "baa28ce45dd4847cf65077c58a84015a7e9ad0094583ade30ba3be62cfc2297f"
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

#[test]
fn save_start_reads_the_fixture_state() {
    let Some((home, track_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping fixture save-start check");
        return;
    };
    let bytes = fs::read(&track_path).expect("save");
    let save = save::from_bytes(&bytes).expect("save container");
    let cargo = world::load_cargo(&home).expect("cargo");
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 24,
        seed: 0,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let (mut session, start) = Session::from_save(
        &save,
        cargo,
        catalogue_consist(&home),
        [(0, "Bath"), (1, "Gloucester")],
        rules,
    )
    .expect("save session");

    assert_eq!(start.source_map, "British Isles.gmp");
    assert_eq!((start.terrain_rows, start.terrain_cols), (513, 321));
    assert_eq!(start.cities, 68);
    assert_eq!(start.buildings, 515);
    assert_eq!(start.companies, 3);
    assert_eq!(start.players, 3);
    assert_eq!(start.stations, 3);
    assert_eq!(start.cars, 4);
    assert_eq!(start.trains, 1);
    assert_eq!(start.track_pieces, 61);
    assert_eq!(start.track_edges, 60);
    assert_eq!(start.declared.station_slots, [0, 1]);
    assert_eq!(start.declared.station_labels, ["Bath", "Gloucester"]);
    assert_eq!(start.declared.months, 24);
    assert_eq!(start.declared.initial_cash, 0.0);

    // The world's counts are the save's own, not the map's: the British Isles
    // map carries no placed buildings, the save carries 515.
    assert_eq!(session.world.building_records, 515);
    assert_eq!(session.world.city_records, 68);
    assert_eq!(
        (session.world.terrain.rows, session.world.terrain.cols),
        (513, 321)
    );

    assert!(engine::session::save_matches_consist(
        &save,
        &catalogue_consist(&home)
    ));

    assert_eq!(
        hex(&session.state_digest()),
        "5e754cc86d2c327ae478d5124ba6cdb4845d28b3ad96617e9468f79d1ea89413"
    );
    session.step_ticks(720);
    assert_eq!(session.tick, 720);
    assert_eq!(session.month(), 24);
    assert_eq!(
        hex(&session.state_digest()),
        "5486c24b273b3f649abf920ba626a2b04fc525599eb083f518296d20eff49842"
    );
}

#[test]
fn resolved_saved_consist_earns_fares_for_ordinary_cars() {
    let Some((home, track_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping resolved consist check");
        return;
    };
    let bytes = fs::read(&track_path).expect("save");
    let save = save::from_bytes(&bytes).expect("save container");
    let cargo = world::load_cargo(&home).expect("cargo");
    let rules = SessionRules {
        ticks_per_month: 30,
        months: 24,
        seed: 0,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    // These are the already resolved inputs for the fixture's locomotive,
    // tender and two ordinary cars.
    let consist = Consist {
        locomotive: "PlanetL".to_string(),
        cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
    };
    let (mut session, start) = Session::from_save_with_resolved_consist(
        &save,
        cargo,
        consist,
        true,
        [(0, "Bath"), (1, "Gloucester")],
        rules,
    )
    .expect("resolved save session");
    assert_eq!(start.cars, 4);
    assert_eq!(session.consist.car_count(), 2);
    session.step_ticks(720);
    assert!(session.finished());
    assert_eq!(session.player.trips, 3);
    assert_eq!(session.player.revenue, 1500.0);
    assert_eq!(session.competitor.trips, 1);
    assert_eq!(session.competitor.revenue, 500.0);
}

fn empty_blobs() -> SparseBlobCollection {
    SparseBlobCollection {
        section_offset: 0,
        capacity: 0,
        records: Vec::new(),
        end_offset: 0,
        trailer: Vec::new(),
    }
}

fn empty_fixed() -> FixedBlobCollection {
    FixedBlobCollection {
        section_offset: 0,
        capacity: 0,
        records: Vec::new(),
        end_offset: 0,
        trailer: Vec::new(),
    }
}

#[test]
fn save_world_takes_its_counts_from_the_save() {
    // A synthetic save built here, not parsed: no cities, no buildings and a
    // 4x5 terrain, so any map-derived count would show.
    let save = SaveGame {
        file_bytes: 0,
        sha256: [0; 32],
        source_map: "British Isles.gmp".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: 4,
            cols: 5,
            heights: vec![0.0; 20],
            nan_cells: 0,
            zero_cells: 20,
        },
        tiles: TileSections {
            section_offset: 0,
            cell_data_offset: 0,
            cell_arrays: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            records_offset: 0,
            records: Vec::new(),
            end_offset: 0,
        },
        cities: CityCollection {
            section_offset: 0,
            capacity: 0,
            records: Vec::new(),
            end_offset: 0,
        },
        buildings: empty_blobs(),
        companies: empty_fixed(),
        players: empty_fixed(),
        events: empty_blobs(),
        stations: empty_fixed(),
        cars: empty_blobs(),
        trains: empty_fixed(),
        track: empty_blobs(),
        track_lines: empty_fixed(),
    };
    let cargo = vec![cargo("Grain", 10.0, 0)];
    let w = world::from_save(&save, cargo);
    assert_eq!(w.map_name, "British Isles");
    assert_eq!(w.city_records, 0);
    assert_eq!(w.building_records, 0);
    assert_eq!((w.terrain.rows, w.terrain.cols), (4, 5));
    assert_eq!(w.cargo.len(), 1);
    assert!(
        Session::from_save(&save, Vec::new(), consist(), [(0, "A"), (1, "B")], rules()).is_none()
    );
}

#[test]
fn save_start_refuses_a_consist_the_save_does_not_carry() {
    let Some((home, track_path)) = fixture() else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping fixture consist check");
        return;
    };
    let bytes = fs::read(&track_path).expect("save");
    let save = save::from_bytes(&bytes).expect("save container");
    let consist = catalogue_consist(&home);
    assert!(engine::session::save_matches_consist(&save, &consist));

    // A save whose car records do not match the declared consist is refused,
    // not reinterpreted.
    let mut fewer_cars = save::from_bytes(&bytes).expect("save container again");
    fewer_cars.cars.records.pop();
    assert!(!engine::session::save_matches_consist(
        &fewer_cars,
        &consist
    ));
    assert!(Session::from_save(
        &fewer_cars,
        world::load_cargo(&home).expect("cargo"),
        consist.clone(),
        [(0, "Bath"), (1, "Gloucester")],
        rules()
    )
    .is_none());

    let mut no_train = save::from_bytes(&bytes).expect("save container again");
    no_train.trains.records.clear();
    assert!(!engine::session::save_matches_consist(&no_train, &consist));
    assert!(Session::from_save(
        &no_train,
        world::load_cargo(&home).expect("cargo"),
        consist,
        [(0, "Bath"), (1, "Gloucester")],
        rules()
    )
    .is_none());
}
