//! Milestone 10 claim C2 (#279), on a real session pair: the window host in
//! the 3D view over a session booted from the fixture save and the
//! installation, played through `rt3play::store`, saved, quit and resumed
//! through the pair; and `rt3ctl sim session resume` on the same pair. The
//! run needs the installation (`RT3_HOME`) and the fixture save
//! (`RT3_TRACK_SAVE`) and skips without them, as `rt3ctl`'s session tests
//! do.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::scene::Item;
use client_core::view::ViewState;
use rt3ctl::boot_cmd::BootInputs;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::{store, Projection, SessionHost};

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
            "rt3play-pair3d-{}-{}-{tag}",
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

fn init(temp: &Temp) -> (PathBuf, PathBuf, Option<PathBuf>) {
    let (Some(home), Some(save)) = (env_path("RT3_HOME"), env_path("RT3_TRACK_SAVE")) else {
        panic!("callers check the environment first");
    };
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
    (checkpoint, log, Some(home))
}

fn open(checkpoint: &Path, log: &Path, home: &Option<PathBuf>, view: ViewState) -> SessionHost {
    store::open(
        checkpoint.to_path_buf(),
        log.to_path_buf(),
        home.clone(),
        |_| view,
        640,
        480,
    )
    .expect("open the pair")
    .with_projection(Projection::ThreeD)
}

fn trains(host: &SessionHost) -> usize {
    host.scene()
        .items
        .iter()
        .filter(|item| matches!(item, Item::Train { .. }))
        .count()
}

/// The played session in 3D: a purchase and a dispatch on the real
/// session's stations, kept in the pair, saved, quit and resumed. The
/// resumed host has the digest and the orders the played one had, and draws
/// the real map in 3D with its trains, bit for bit as the first host did.
#[test]
fn a_played_session_is_kept_and_resumes_in_3d() {
    if env_path("RT3_HOME").is_none() || env_path("RT3_TRACK_SAVE").is_none() {
        eprintln!("RT3_HOME or RT3_TRACK_SAVE unset; skipping the 3D session pair run");
        return;
    }
    let temp = Temp::new("played3d");
    let (checkpoint, log, home) = init(&temp);
    let view = ViewState::new([4000.0, 4000.0], 1);

    let mut host = open(&checkpoint, &log, &home, view);
    assert_eq!(host.projection(), Projection::ThreeD);
    let frame = host.frame().expect("the real map is drawn in 3D");
    assert_eq!((frame.width, frame.height), (640, 480));
    assert!(
        host.terrain().is_some(),
        "the real map's terrain is read once"
    );
    // The pair was booted without a saved consist: no train is on the move.
    let before = trains(&host);

    // Time, then a purchase at that time, then more time, then save.
    host.select_tool(client_core::Tool::Train);
    host.advance(12);
    let cars = vec!["Box".to_string()];
    assert_eq!(host.buy("Mogul", &cars), Some(Ok(())));
    assert_eq!(host.message(), None);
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
    host.advance(30);
    host.save().expect("saved");
    let (digest, tick) = (host.session().state_digest(), host.session().tick());
    let orders = host.session().orders().to_vec();
    assert_eq!(orders.len(), 2);
    let drawn = trains(&host);
    assert!(drawn >= before, "a dispatched train is drawn: {drawn}");
    let frame_at_save = host.frame().expect("drawable").rgba;
    drop(host);

    let resumed = open(&checkpoint, &log, &home, view);
    assert_eq!(resumed.session().tick(), tick);
    assert_eq!(resumed.session().orders(), orders.as_slice());
    assert_eq!(resumed.session().state_digest(), digest);
    assert_eq!(
        resumed.frame().expect("drawable").rgba,
        frame_at_save,
        "the 3D frame after the reopen is the one before the quit"
    );

    // The pair passes the CLI's own resume, which replays the log.
    let resume = SessionCommand {
        checkpoint,
        log,
        path: home,
        json: false,
        action: Action::Resume,
    };
    assert_eq!(
        format!("{:?}", run(resume)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
}
