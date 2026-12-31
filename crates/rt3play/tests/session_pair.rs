//! The window host over a real session pair (#197): a session booted from
//! the fixture save and the installation, played through `rt3play::store`,
//! and resumed. The runs need the installation (`RT3_HOME`) and the fixture
//! save (`RT3_TRACK_SAVE`) and skip without them, as `rt3ctl`'s session
//! tests do.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::view::ViewState;
use engine::session::SessionOrder;
use rt3ctl::boot_cmd::BootInputs;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::host::ActionError;
use rt3play::store;

fn env_path(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    if path.is_absolute() {
        return Some(path);
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = repo.join(&path);
    Some(if candidate.exists() { candidate } else { path })
}

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3play-pair-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A session the window plays (a purchase and a dispatch on the real
/// session's stations), orders kept in the pair, saved, quit and resumed: the resumed host has the digest and the orders the played one
/// had, and the frame shows the real map.
#[test]
fn a_played_session_is_kept_and_resumes() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the session pair run");
        return;
    };
    let temp = Temp::new("played");
    let checkpoint = temp.0.join("session.json");
    let log = temp.0.join("orders.jsonl");
    let init = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.clone()),
        json: false,
        action: Action::Init {
            save,
            inputs: BootInputs {
                months: 4,
                seed: 7,
                stations: Vec::new(),
                saved_consist: false,
                saved_position: false,
                angles: Default::default(),
                saved_route: false,
            },
        },
    };
    assert_eq!(
        format!("{:?}", run(init)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );

    let view = ViewState::new([4000.0, 4000.0], 1);
    let mut host = store::open(
        checkpoint.clone(),
        log.clone(),
        Some(home.clone()),
        |_| view,
        640,
        480,
    )
    .expect("open the pair");
    let frame = host.frame().expect("the real map is drawn");
    assert_eq!((frame.width, frame.height), (640, 480));

    // Time, then a purchase at that time, then more time, then save.
    host.select_tool(client_core::Tool::Train);
    host.advance(12);
    let cars = vec!["Box".to_string()];
    assert_eq!(host.buy("Mogul", &cars), Some(Ok(())));
    assert_eq!(host.message(), None);

    // The saved stations are on the session's chain: the Train tool offers
    // them, and the bought train is dispatched between the first two.
    let offered: Vec<usize> = host.offered_stops();
    assert!(
        offered.len() >= 2,
        "the save's stations are offered: {offered:?}"
    );
    host.add_stop(offered[0]);
    host.add_stop(offered[1]);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
    assert_eq!(host.message(), None);
    host.advance(5);
    host.save().expect("saved");
    let digest = host.session().state_digest();
    let orders = host.session().orders().to_vec();
    assert_eq!(orders.len(), 2);
    assert_eq!(orders[0].at_tick, 12);
    assert_eq!(orders[1].at_tick, 12);
    assert_eq!(
        orders[1].order,
        SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![offered[0], offered[1]],
            dwell_ticks: 5,
        }
    );
    assert_eq!(
        orders[0].order,
        SessionOrder::BuyTrain {
            locomotive: "Mogul".to_string(),
            cars,
        }
    );

    // The pair is locked while the window has it.
    assert!(store::open(
        checkpoint.clone(),
        log.clone(),
        Some(home.clone()),
        |_| view,
        640,
        480
    )
    .is_err());
    drop(host);

    let resumed = store::open(checkpoint, log, Some(home), |_| view, 640, 480).expect("resume");
    assert_eq!(resumed.session().tick(), 17);
    assert_eq!(resumed.session().orders(), orders.as_slice());
    assert_eq!(resumed.session().state_digest(), digest);
}

/// A session reopened in place, as the window's Reopen does (#314): the
/// pair is opened again from its files, and the reopened host has the
/// tick, the orders and the digest the saved one had, and holds the pair's
/// locks. A pair that cannot be opened is reported, and the session in
/// the window stays.
#[test]
fn a_session_is_reopened_in_place_from_its_pair() {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the reopen run");
        return;
    };
    let temp = Temp::new("reopen");
    let checkpoint = temp.0.join("session.json");
    let log = temp.0.join("orders.jsonl");
    let init = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.clone()),
        json: false,
        action: Action::Init {
            save,
            inputs: BootInputs {
                months: 4,
                seed: 7,
                stations: Vec::new(),
                saved_consist: false,
                saved_position: false,
                angles: Default::default(),
                saved_route: false,
            },
        },
    };
    assert_eq!(
        format!("{:?}", run(init)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );

    let view = ViewState::new([4000.0, 4000.0], 1);
    let mut host = store::open(
        checkpoint.clone(),
        log.clone(),
        Some(home.clone()),
        |_| view,
        640,
        480,
    )
    .expect("open the pair");
    host.select_tool(client_core::Tool::Train);
    host.advance(12);
    assert_eq!(host.buy("Mogul", &["Box".to_string()]), Some(Ok(())));
    let offered: Vec<usize> = host.offered_stops();
    assert!(offered.len() >= 2, "the save's stations: {offered:?}");
    host.add_stop(offered[0]);
    host.add_stop(offered[1]);
    host.set_dwell(5);
    assert_eq!(host.dispatch(), Some(Ok(())));
    host.advance(5);
    host.save().expect("saved");
    let digest = host.session().state_digest();
    let orders = host.session().orders().to_vec();
    // Time the save does not have.
    host.advance(10);
    assert_eq!(host.session().tick(), 27);

    host.reopen().expect("reopened");
    assert_eq!(host.session().tick(), 17);
    assert_eq!(host.session().orders(), orders.as_slice());
    assert_eq!(host.session().state_digest(), digest);
    // The reopened host holds the pair: a second open is refused.
    assert!(store::open(
        checkpoint.clone(),
        log.clone(),
        Some(home.clone()),
        |_| view,
        640,
        480
    )
    .is_err());
    // And it keeps what follows.
    host.advance(1);
    host.save().expect("saved again");
    assert_eq!(host.session().tick(), 18);

    // A pair that cannot be opened: the session in the window stays, and
    // the window holds the pair again.
    let kept = fs::read(&log).expect("the log");
    fs::write(&log, "not a log line\n").expect("tamper with the log");
    let error = host.reopen().expect_err("the pair is refused");
    assert!(
        matches!(&error, ActionError::NotReopened(reason) if reason.contains("log")),
        "{error:?}"
    );
    assert_eq!(host.session().tick(), 18);
    fs::write(&log, &kept).expect("put the log back");
    assert!(store::open(checkpoint, log, Some(home), |_| view, 640, 480).is_err());
}

/// The booted session carries the save's buildings as declared footprints
/// (#206): a path through one is refused as `CrossesFootprint` with the
/// `declared` provenance. The scene and validator share station footprints.
#[test]
fn the_booted_session_keeps_track_out_of_the_saves_buildings() {
    use engine::track::{validate_prefix, Provenance, Refusal};

    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the footprint run");
        return;
    };
    let temp = Temp::new("footprints");
    let checkpoint = temp.0.join("session.json");
    let log = temp.0.join("orders.jsonl");
    let init = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.clone()),
        json: false,
        action: Action::Init {
            save,
            inputs: BootInputs {
                months: 4,
                seed: 7,
                stations: Vec::new(),
                saved_consist: false,
                saved_position: false,
                angles: Default::default(),
                saved_route: false,
            },
        },
    };
    assert_eq!(
        format!("{:?}", run(init)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
    let host = store::open(
        checkpoint,
        log,
        Some(home),
        |_| ViewState::new([4000.0, 4000.0], 1),
        640,
        480,
    )
    .expect("open the pair");
    let session = host.session();
    let site = session.track_site();
    assert!(
        site.footprints.len() > 100,
        "the save's buildings: {}",
        site.footprints.len()
    );
    assert!(site
        .footprints
        .iter()
        .all(|f| f.provenance == Provenance::Declared));

    // The scene draws them, declared in both labels.
    let drawn = host
        .scene()
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                client_core::scene::Item::Footprint {
                    orientation: client_core::scene::Orientation::Declared,
                    extent: client_core::scene::Extent::Declared,
                    ..
                }
            )
        })
        .count();
    // The same declared station rectangles appear in the renderer and site.
    let stations = host
        .scene()
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                client_core::scene::Item::Footprint {
                    kind: client_core::scene::BuildingKind::Station,
                    ..
                }
            )
        })
        .count();
    assert!(stations > 0, "the track fixture's stations are drawn");
    assert_eq!(
        stations,
        site.footprints
            .iter()
            .filter(|f| engine::site::is_station(&f.building_type))
            .count()
    );
    assert_eq!(drawn, site.footprints.len());

    let world = session.track_world();
    let centre = |polygon: &[[f64; 2]]| {
        [
            polygon.iter().map(|p| p[0]).sum::<f64>() / polygon.len() as f64,
            polygon.iter().map(|p| p[1]).sum::<f64>() / polygon.len() as f64,
        ]
    };
    // A building a path through is refused for and a path beside it is not.
    let found = site.footprints.iter().find(|f| {
        let [x, z] = centre(&f.polygon);
        let reach = 160.0;
        let through = [[x - reach, z], [x + reach, z]];
        let beside = [[x - reach, z + 3.0 * reach], [x + reach, z + 3.0 * reach]];
        matches!(
            validate_prefix(&through, &world),
            Err(Refusal::CrossesFootprint { slot, .. }) if slot == f.slot
        ) && validate_prefix(&beside, &world).is_ok()
    });
    let building = found.expect("a building with a refused path through it and a free one beside");
    let [x, z] = centre(&building.polygon);
    match validate_prefix(&[[x - 160.0, z], [x + 160.0, z]], &world) {
        Err(Refusal::CrossesFootprint {
            slot,
            building_type,
            provenance,
            segment,
        }) => {
            assert_eq!(slot, building.slot);
            assert_eq!(building_type, building.building_type);
            assert_eq!(provenance, Provenance::Declared);
            assert_eq!(segment, 0);
        }
        other => panic!("expected CrossesFootprint, got {other:?}"),
    }

    // The saved chain already serves the trackside buildings. Its pieces
    // still lie clear of all the other footprints.
    for (piece, at) in world.chain {
        for f in site
            .footprints
            .iter()
            .filter(|f| !engine::site::is_trackside(&f.building_type))
        {
            assert!(
                !engine::track::segment_crosses_polygon(*at, *at, &f.polygon),
                "saved piece {piece} lies inside {} (slot {})",
                f.building_type,
                f.slot
            );
        }
    }
}
