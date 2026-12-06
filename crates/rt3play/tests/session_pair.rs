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
    let offered: Vec<usize> = host.offered_stops().iter().map(|p| p.station).collect();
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
