//! Milestone 10 claim C4 (#281), through the client: a pair made by
//! `rt3ctl sim session init --map` opens in the window host, draws the map
//! in 3D and in 2D with no track, station or train, takes its first order
//! at tick 0, is saved, reopened and resumed. The run needs the installation
//! (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::scene::Item;
use client_core::view::ViewState;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::{store, Projection, SessionHost};

fn home() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("RT3_HOME")?);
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
            "rt3play-mapstart-{}-{}-{tag}",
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

fn command(temp: &Temp, home: &Path, action: Action) -> SessionCommand {
    SessionCommand {
        checkpoint: temp.0.join("session.json"),
        log: temp.0.join("orders.jsonl"),
        path: Some(home.to_path_buf()),
        json: false,
        action,
    }
}

fn succeeded(command: SessionCommand) {
    assert_eq!(
        format!("{:?}", run(command)),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
}

fn open(temp: &Temp, home: &Path, view: ViewState, projection: Projection) -> SessionHost {
    store::open(
        temp.0.join("session.json"),
        temp.0.join("orders.jsonl"),
        Some(home.to_path_buf()),
        |_| view,
        640,
        480,
    )
    .expect("open the pair")
    .with_projection(projection)
}

fn trains(host: &SessionHost) -> usize {
    host.scene()
        .items
        .iter()
        .filter(|item| matches!(item, Item::Train { .. }))
        .count()
}

#[test]
fn a_map_pair_opens_draws_takes_an_order_and_resumes_in_both_views() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the map start client run");
        return;
    };
    let temp = Temp::new("played");
    succeeded(command(
        &temp,
        &home,
        Action::InitMap {
            map: "Go West!".to_string(),
            months: 24,
            seed: 7,
        },
    ));
    let view = ViewState::new([4000.0, 4000.0], 1);

    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(host.session().tick(), 0);
    assert_eq!(trains(&host), 0, "no train is drawn at the start");
    let frame_3d = host.frame().expect("the map is drawn in 3D");
    assert_eq!((frame_3d.width, frame_3d.height), (640, 480));
    assert!(host.terrain().is_some(), "the map's terrain is read");
    assert_eq!(host.toggle_view(), Projection::Planar);
    let frame_2d = host.frame().expect("the map is drawn in 2D");
    assert_ne!(frame_2d.rgba, frame_3d.rgba);
    assert_eq!(host.toggle_view(), Projection::ThreeD);

    // The first order at tick 0: a purchase. It has no route, so nothing
    // runs, and it is kept in the pair.
    host.select_tool(client_core::Tool::Train);
    let cars = vec!["Boxcar".to_string()];
    assert_eq!(host.buy("Planet Loco", &cars), Some(Ok(())));
    assert_eq!(host.session().orders().len(), 1);
    assert_eq!(host.session().orders()[0].at_tick, 0);
    host.advance(40);
    assert_eq!(trains(&host), 0, "a train without a route is not drawn");
    host.save().expect("saved");
    let (digest, tick) = (host.session().state_digest(), host.session().tick());
    let frame_at_save = host.frame().expect("drawable").rgba;
    drop(host);

    let resumed = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(resumed.session().tick(), tick);
    assert_eq!(resumed.session().state_digest(), digest);
    assert_eq!(resumed.session().orders().len(), 1);
    assert_eq!(resumed.frame().expect("drawable").rgba, frame_at_save);
    drop(resumed);

    succeeded(command(&temp, &home, Action::Resume));
}
