//! Milestone 10 claim C4 (#281), through the client: a pair made by
//! `rt3ctl sim session init --map` opens in the window host, draws the map
//! in 3D and in 2D with no track, station or train, takes its first order
//! at tick 0, is saved, reopened and resumed. The run needs the installation
//! (`RT3_HOME`) and skips without it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::input::{Button, InputEvent};
use client_core::scene::{fixed_point, Item};
use client_core::view::ViewState;
use client_core::Tool;
use engine::track::distance;
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::{store, Ground, HostKey, PointerState, Poll, Projection, SessionHost};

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

fn assert_objective_label(frame: &raster2d::Frame, x: u32, y: u32, name: &str) {
    let ink = [255, 222, 130];
    assert_eq!(frame.pixel(x, y), ink, "missing marker for {name}");
    // Both names begin with B. Check its first stroke above the marker.
    let width = name.len() as u32 * 12 + 6;
    assert_eq!(
        frame.pixel(x - width / 2 + 4, y - 25),
        ink,
        "missing label for {name}"
    );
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
    let view = ViewState::at([17_710.0, 11_822.0], 1).expect("overview zoom");

    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(host.session().tick(), 0);
    assert_eq!(trains(&host), 0, "no train is drawn at the start");
    let frame_3d = host.frame().expect("the map is drawn in 3D");
    assert_eq!((frame_3d.width, frame_3d.height), (640, 480));
    assert!(host.terrain().is_some(), "the map's terrain is read");
    for (name, at) in [
        ("Boston", [31_312.63, 9_111.49]),
        ("Buffalo", [582.31, 13_696.86]),
    ] {
        let height = raster3d::ground_at(host.terrain().unwrap(), at[0], at[1]).unwrap();
        let [x, z] = fixed_point(at);
        let (x, y) = host
            .camera()
            .unwrap()
            .pixel([x, (height * 16.0).round() as i64, z]);
        assert_objective_label(&frame_3d, x.round() as u32, y.round() as u32, name);
    }
    assert_eq!(host.toggle_view(), Projection::Planar);
    let frame_2d = host.frame().expect("the map is drawn in 2D");
    assert_ne!(frame_2d.rgba, frame_3d.rgba);
    assert_objective_label(&frame_2d, 468, 269, "Boston");
    assert_objective_label(&frame_2d, 134, 220, "Buffalo");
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

/// Click a legal pixel near the city marker used by the on-screen label.
fn build_for_city(host: &mut SessionHost, city: &str, t_ms: u64) {
    let at = host
        .session()
        .places()
        .iter()
        .find(|place| place.name == city)
        .unwrap_or_else(|| panic!("missing city marker for {city}"))
        .at;
    let centre = host.view().centre();
    host.input(InputEvent::Pan {
        dx_world: centre[0] - at[0],
        dz_world: centre[1] - at[1],
    });
    let terrain = host.terrain().expect("Go West! terrain");
    let camera = host.camera().expect("3D camera");
    let ground = host.ground().expect("3D picking surface");
    let height = raster3d::ground_at(terrain, at[0], at[1]).expect("city on the map");
    let [x, z] = fixed_point(at);
    let (screen_x, screen_y) = camera.pixel([x, (height * 16.0).round() as i64, z]);
    let pixel = (-4_i32..=4)
        .flat_map(|dx| (-4_i32..=4).map(move |dy| (dx, dy)))
        .filter_map(|(dx, dy)| {
            let x = screen_x.round() + f64::from(dx) * 4.0;
            let y = screen_y.round() + f64::from(dy) * 4.0;
            let point = ground.world(x, y)?;
            host.session().check_station(point, 0.0).ok()?;
            Some((distance(point, at), (x as f32, y as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_else(|| panic!("no legal station pixel near {city}"))
        .1;

    for (primary, t_ms) in [(true, t_ms), (false, t_ms + 40)] {
        host.poll(&Poll {
            pointer: PointerState {
                position: Some(pixel),
                primary,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        });
    }
    let station = host
        .session()
        .built_stations()
        .last()
        .expect("built station");
    assert_eq!(station.serves, [city], "{}", host.status());
}

#[test]
fn go_west_3d_playthrough_builds_dispatches_and_resumes() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping the Go West! 3D client playthrough");
        return;
    };
    let temp = Temp::new("go-west-3d");
    succeeded(command(
        &temp,
        &home,
        Action::InitMap {
            map: "Go West!".to_string(),
            months: 324,
            seed: 7,
        },
    ));
    let view = ViewState::new([0.0, 0.0], 1);
    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert!(host.status().starts_with("January 1840 | 3D view"));
    assert!(host.status().contains("outcome: pending"));
    assert!(host.orders().is_empty());

    let route = |host: &mut SessionHost, t_ms| {
        host.poll(&Poll {
            keys: vec![HostKey::RouteObjective],
            t_ms,
            ..Poll::default()
        })
    };
    host.select_tool(Tool::Track);
    route(&mut host, 0);
    assert!(host
        .status()
        .contains("Build a station serving Boston first"));
    assert!(host.orders().is_empty());

    host.select_tool(Tool::Station);
    build_for_city(&mut host, "Boston", 100);
    build_for_city(&mut host, "Buffalo", 1_100);
    assert_eq!(host.orders().len(), 2);
    let station_digest = host.session().state_digest();
    host.save().expect("save both stations");
    let view = *host.view();
    drop(host);

    let mut host = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(host.session().state_digest(), station_digest);
    host.select_tool(Tool::Track);
    let world = host.session().track_site().stations[0].at;
    host.input(InputEvent::PointerDown {
        id: 0,
        world,
        button: Button::Primary,
        t_ms: 100,
    });
    host.input(InputEvent::PointerUp {
        id: 0,
        world,
        t_ms: 140,
    });
    let draft = host
        .core()
        .track()
        .draft()
        .cloned()
        .expect("manual track draft");
    route(&mut host, 200);
    assert!(host.status().contains("Finish or cancel the track draft"));
    assert_eq!(host.core().track().draft(), Some(&draft));
    assert_eq!(host.session().state_digest(), station_digest);
    host.input(InputEvent::Cancel);
    route(&mut host, 300);
    assert!(host.status().contains("Route laid"), "{}", host.status());
    assert_eq!(host.orders().len(), 3);
    assert!(matches!(
        host.orders()[2].order,
        engine::session::SessionOrder::BuildTrackPath(_)
    ));
    let route_digest = host.session().state_digest();
    route(&mut host, 400);
    assert!(
        host.status().contains("already has track"),
        "{}",
        host.status()
    );
    assert_eq!(host.session().state_digest(), route_digest);
    assert!(host.status().contains("outcome: pending"));
    host.select_tool(Tool::Train);
    assert_eq!(host.buy_like_player(), Some(Ok(())));
    let stops = host.offered_stops();
    assert_eq!(stops.len(), 2);
    for stop in stops {
        host.add_stop(stop.station);
    }
    assert_eq!(host.dispatch(), Some(Ok(())), "{}", host.status());
    assert_eq!(host.orders().len(), 5);
    assert!(host.status().contains("outcome: gold in January 1840"));
    assert_eq!(trains(&host), 1);
    let train_position = |host: &SessionHost| {
        host.scene()
            .items
            .into_iter()
            .find_map(|item| match item {
                Item::Train { head, .. } => Some(head),
                _ => None,
            })
            .expect("train in the 3D scene")
    };
    let train_at_dispatch = train_position(&host);
    host.advance(40);
    assert_ne!(train_position(&host), train_at_dispatch, "the train moved");
    host.save().expect("save the running train");
    let digest = host.session().state_digest();
    let frame = host.frame().expect("3D frame before closing").rgba;
    drop(host);

    succeeded(command(&temp, &home, Action::Resume));
    let resumed = open(&temp, &home, view, Projection::ThreeD);
    assert_eq!(resumed.session().state_digest(), digest);
    assert!(resumed.status().starts_with("February 1840 | 3D view"));
    assert!(resumed.status().contains("outcome: gold in January 1840"));
    assert_eq!(resumed.frame().expect("resumed 3D frame").rgba, frame);
}
